// The modal window «Launch E34 (…)» for editing an engine ID's launch command, health path, and versioned adapter files (#719 Variant A).
import { AliasRefusal } from "./alias-refusal.js";
import { AliasWindow } from "./alias-window.js";
import { CaravanIcon } from "./caravan-icons.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { IsolatedWords } from "./isolated-words.js";
import { Badge, Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";
import { WeightEndingsView } from "./weight-endings-view.js";

export class EngineIdLaunchWindow {
  /** Parse space- or comma-separated weight format words from the input text (#719 step 4). */
  static parseFormats(text) {
    return String(text || "").split(/[\s,]+/).map((s) => s.trim()).filter((s) => s.length > 0);
  }

  /** Format stored weight format words as `.strata, .ninfer` for the input field. */
  static formatText(list) {
    if (!Array.isArray(list) || !list.length) return "";
    return list.map((w) => {
      const clean = String(w || "").trim();
      return clean.startsWith(".") ? clean : `.${clean}`;
    }).join(", ");
  }

  /** `doc`: document; `ids`: EngineIds. */
  constructor({ doc, ids }) {
    Object.assign(this, { doc, ids });
    this.win = new AliasWindow(doc);
    this.number = ""; this.hasLaunch = false; this.command = ""; this.health = "/health"; this.weightFormatsText = ""; this.mode = "none";
    this.hadAdapter = false; this.adapterRev = null; this.revisionFiles = []; this.rowId = ""; this.files = []; this.selected = -1; this.filesDirty = false;
    this.loadingFile = false; this.error = null; this.weightWarnings = [];
  }

  get isOpen() { return this.win.isOpen; }
  close() { this.win.close(); }

  open(number) {
    const row = this.ids.row(number);
    if (!row) return;
    const launch = row.launch || { command: "", health: "/health", adapter: null };
    const adapter = launch.adapter || null;
    this.number = row.number;
    this.hasLaunch = !!row.launch;
    this.command = launch.command || "";
    this.health = launch.health || "/health";
    this.weightFormatsText = EngineIdLaunchWindow.formatText(row.weightFormats);
    this.hadAdapter = !!adapter;
    this.rowId = row.rowId || "";
    this.pinRevision(adapter);
    this.mode = adapter ? "files" : "none";
    this.files = (adapter?.files || []).map((f) => ({ name: f.name, size: f.size, executable: !!f.executable, content: null, loaded: false }));
    this.selected = -1; this.filesDirty = false; this.loadingFile = false; this.error = null; this.weightWarnings = [];
    this.win.open({
      title: t("engineIdsLaunchWinTitle", { id: new EngineIdLabel(row).text }),
      hook: "engine-id-launch", closeHook: "engine-id-launch-close", cls: "engine-id-window is-launch",
      body: this.bodyHtml(), foot: this.footHtml(),
      click: (target) => this.clicked(target),
      change: (target) => this.changed(target),
      input: (target) => this.typed(target),
    });
  }

  row() { return this.ids.row(this.number); }

  /** The revision the window shows, and its files with their sums: the review mark names exactly them (#714), so a revision that moved
   *  under the window is refused by the controller rather than marked unread. */
  pinRevision(adapter) {
    this.adapterRev = Number.isInteger(adapter?.current) && adapter.current >= 1 ? adapter.current : null;
    this.revisionFiles = (adapter?.files || []).map((file) => ({ name: file.name, sha256: file.sha256 }));
  }

  whenText(epoch) {
    return typeof epoch === "number" ? Dating.of(lang).dateTime(epoch) : "—";
  }

  repaint() {
    const at = this.doc.activeElement, field = at?.dataset?.eidLaunchField || "";
    const caret = typeof at?.selectionStart === "number" ? [at.selectionStart, at.selectionEnd] : null;
    this.win.paint({ body: this.bodyHtml(), foot: this.footHtml() });
    if (!field) return;
    const same = this.win.find(`[data-eid-launch-field="${field}"]`);
    same?.focus?.();
    if (same && caret && typeof same.setSelectionRange === "function") same.setSelectionRange(...caret);
  }

  bodyHtml() {
    const row = this.row(), adapter = row?.launch?.adapter || null;
    const err = this.error ? new AliasRefusal(this.error).html('data-t="engine-id-launch-error"') : "";
    const slots = ["{home}", "{adapter}", "{model}", "{host}", "{port}", "{name}", "{extra}", "{commands}"]
      .map((s) => `<code>${s}</code>`).join(", ");
    const label = (key) => `<label dir="auto">${escapeHtml(t(key))}</label>`;
    const radio = (val, key) => `<label class="eid-radio${this.mode === val ? " is-on" : ""}"><input type="radio" name="eid-adapter-mode" value="${val}"`
      + ` data-eid-launch-field="mode" data-t="engine-id-launch-mode" data-t-id="${val}"${this.mode === val ? " checked" : ""}><span dir="auto">${escapeHtml(t(key))}</span></label>`;
    return `${err}`
      + `<div class="eid-field">${label("engineIdsLaunchCommand")}`
      + `<textarea class="eid-textarea" data-eid-launch-field="command" data-t="engine-id-launch-command">${escapeHtml(this.command)}</textarea>`
      + `<p class="eid-hint" dir="auto">${escapeHtml(t("engineIdsLaunchSlotsHint"))} ${slots}</p></div>`
      + `<div class="eid-field">${label("engineIdsLaunchHealth")}`
      + `<input class="eid-input" type="text" data-eid-launch-field="health" data-t="engine-id-launch-health" value="${escapeHtml(this.health)}"></div>`
      + `<div class="eid-field">${label("engineIdsWeightFormats")}`
      + `<input class="eid-input" type="text" data-eid-launch-field="weightFormats" data-t="engine-id-launch-weight-formats" value="${escapeHtml(this.weightFormatsText)}" placeholder=".wts">`
      + `<p class="eid-hint" dir="auto">${IsolatedWords.html("engineIdsWeightFormatsHint", { ending: ".wts" })}</p>${this.weightWarningsHtml()}</div>`
      + `<div class="eid-field">${label("engineIdsAdapterSection")}`
      + `<div class="eid-radio-row">${radio("none", "engineIdsAdapterModeNone")}${radio("files", "engineIdsAdapterModeFiles")}</div>`
      + (this.mode === "files" ? this.filesSectionHtml(adapter) : "") + `</div>`
      + (adapter ? this.revisionsHtml(adapter) : "");
  }

  /** Render weight-format warnings returned by `put` using the shared `WeightEndingsView.WARN` keys with fallback to `says` (#719, #722). */
  weightWarningsHtml() {
    if (!this.weightWarnings.length) return "";
    const line = (warn) => {
      const word = String(warn?.word || "");
      const code = String(warn?.code || "");
      const key = WeightEndingsView.WARN[code];
      const text = !key && warn?.says ? escapeHtml(String(warn.says)) : IsolatedWords.html(key || "weightEndingsWarnOther", { ending: `.${word}` });
      return `<li data-t="engine-id-launch-weight-warn" data-t-state="${escapeHtml(code || "other")}">${text}</li>`;
    };
    return `<div class="weight-ends-warn" data-t="engine-id-launch-weight-warns">`
      + `<ul dir="auto">${this.weightWarnings.map(line).join("")}</ul>`
      + `<p class="weight-ends-warn-undo" dir="auto">${escapeHtml(t("weightEndingsWarnUndo"))}</p></div>`;
  }

  filesSectionHtml(adapter) {
    const chips = this.files.map((f, idx) =>
      `<span class="eid-file-chip${idx === this.selected ? " is-on" : ""}">`
      + `<button type="button" class="eid-file-pick" data-eid-launch-act="pick-file" data-eid-file-idx="${idx}" data-t="engine-id-launch-file-pick">${escapeHtml(f.name || t("engineIdsAdapterNewFile"))}</button>`
      + `<button type="button" class="eid-file-del" data-eid-launch-act="del-file" data-eid-file-idx="${idx}" aria-label="${escapeHtml(t("engineIdsDelete"))}">${CaravanIcon.html("close")}</button></span>`
    ).join("");
    const addBtn = new Button({ kind: "plain", text: t("engineIdsAdapterAddFile"), attrs: 'dir="auto" data-eid-launch-act="add-file" data-t="engine-id-launch-file-add"' }).html();
    const revObj = this.adapterRev ? (adapter?.revisions || []).find((r) => r.rev === this.adapterRev) : null;
    const reviewBtn = adapter && this.adapterRev && (revObj ? !revObj.reviewed : !adapter.ready) && !this.filesDirty
      ? new Button({ kind: "main", text: t("engineIdsAdapterMarkReviewed"), attrs: `dir="auto" data-eid-launch-act="review" data-eid-rev="${this.adapterRev}" data-t="engine-id-launch-review"`, disabled: !!this.ids.busy }).html()
      : "";
    return `<div class="eid-files">${chips}${addBtn}${reviewBtn}</div>${this.fileEditorHtml()}`;
  }

  fileEditorHtml() {
    const file = this.files[this.selected];
    if (!file) return "";
    if (this.loadingFile) return `<p class="eid-hint" dir="auto">${escapeHtml(t("loading"))}</p>`;
    return `<div class="eid-file-editor" data-t="engine-id-launch-file-editor">`
      + `<div class="eid-file-editor-row"><input class="eid-input" type="text" data-eid-launch-field="file-name" data-t="engine-id-launch-file-name" value="${escapeHtml(file.name)}" placeholder="run_engine.sh">`
      + `<label class="eid-check"><input type="checkbox" data-eid-launch-field="file-exec" data-t="engine-id-launch-file-exec"${file.executable ? " checked" : ""}><span dir="auto">${escapeHtml(t("engineIdsAdapterExec"))}</span></label></div>`
      + `<textarea class="eid-textarea eid-file-body" data-eid-launch-field="file-content" data-t="engine-id-launch-file-content">${escapeHtml(file.content ?? "")}</textarea></div>`;
  }

  revisionsHtml(adapter) {
    const rows = [...(adapter.revisions || [])].sort((a, b) => b.rev - a.rev).map((rev) => {
      const current = rev.rev === adapter.current;
      const said = [this.whenText(rev.createdAt), t(rev.reviewed ? "engineIdsAdapterRevReviewed" : "engineIdsAdapterAwaiting"), t("modelDiskEngineDataFiles", { n: (rev.files || []).length })];
      const meta = [`<b>v${rev.rev}</b>`, ...said.map((words) => `<bdi>${escapeHtml(words)}</bdi>`)].join(" · ");
      const right = current
        ? new Badge({ tone: rev.reviewed ? "good" : "busy", text: t("engineIdsAdapterCurrent") }).html()
        : new Button({ kind: "plain", text: t("engineIdsAdapterRevertThis"), attrs: `dir="auto" data-eid-launch-act="revert" data-eid-rev="${rev.rev}" data-t="engine-id-launch-revert"`, disabled: !!this.ids.busy }).html();
      return `<div class="eid-rev-item"><span>${meta}</span>${right}</div>`;
    }).join("");
    return `<div class="eid-field"><label dir="auto">${escapeHtml(t("engineIdsAdapterPrevRevs"))}</label><div class="eid-rev-list">${rows}</div></div>`;
  }

  footHtml() {
    const canSave = this.hasLaunch ? !!this.command.trim() : true;
    const save = new Button({ kind: "main", text: t("engineIdsSaveLaunch"), disabled: !canSave || !!this.ids.busy,
      attrs: 'dir="auto" data-eid-launch-act="save" data-t="engine-id-launch-save"' }).html();
    return new Button({ kind: "quiet", text: t("cancel"), attrs: 'dir="auto" data-win-close' }).html() + save;
  }

  clicked(target) {
    const btn = target.closest("[data-eid-launch-act]");
    if (!btn) return;
    const act = btn.dataset.eidLaunchAct;
    if (act === "save") void this.save();
    else if (act === "add-file") this.addFile();
    else if (act === "pick-file") void this.pickFile(Number(btn.dataset.eidFileIdx));
    else if (act === "del-file") this.delFile(Number(btn.dataset.eidFileIdx));
    else if (act === "review") void this.review();
    else if (act === "revert") void this.revert(Number(btn.dataset.eidRev));
  }

  changed(target) {
    const field = target.dataset?.eidLaunchField;
    if (field === "mode") { this.mode = target.value === "files" ? "files" : "none"; this.error = null; this.repaint(); }
    else if (field === "file-exec" && this.files[this.selected]) {
      this.files[this.selected].executable = !!target.checked; this.filesDirty = true;
    }
  }

  typed(target) {
    const field = target.dataset?.eidLaunchField;
    if (field === "command") { this.command = String(target.value ?? ""); this.win.paint({ foot: this.footHtml() }); }
    else if (field === "health") this.health = String(target.value ?? "");
    else if (field === "weightFormats") this.weightFormatsText = String(target.value ?? "");
    else if (field === "file-name" && this.files[this.selected]) { this.files[this.selected].name = String(target.value ?? ""); this.filesDirty = true; }
    else if (field === "file-content" && this.files[this.selected]) { this.files[this.selected].content = String(target.value ?? ""); this.files[this.selected].loaded = true; this.filesDirty = true; }
  }

  addFile() {
    this.files.push({ name: "", size: 0, executable: true, content: "#!/usr/bin/env bash\nset -euo pipefail\n", loaded: true });
    this.selected = this.files.length - 1; this.filesDirty = true; this.error = null; this.repaint();
  }

  delFile(idx) {
    if (idx < 0 || idx >= this.files.length) return;
    this.files.splice(idx, 1);
    this.selected = this.files.length ? Math.min(idx, this.files.length - 1) : -1;
    this.filesDirty = true; this.error = null; this.repaint();
  }

  async pickFile(idx) {
    const file = this.files[idx];
    if (!file) return;
    this.selected = idx; this.error = null;
    if (file.loaded) { this.repaint(); return; }
    this.loadingFile = true; this.repaint();
    try {
      const answer = await this.ids.adapterFile(this.number, file.name, this.adapterRev);
      file.content = String(answer.content ?? ""); file.executable = !!answer.executable; file.loaded = true;
    } catch (error) {
      this.error = error;
    }
    this.loadingFile = false; this.repaint();
  }

  async ensureAllLoaded() {
    for (const file of this.files) {
      if (file.loaded) continue;
      const answer = await this.ids.adapterFile(this.number, file.name, this.adapterRev);
      file.content = String(answer.content ?? ""); file.executable = !!answer.executable; file.loaded = true;
    }
  }

  async save() {
    this.error = null;
    this.weightWarnings = [];
    const weightFormats = EngineIdLaunchWindow.parseFormats(this.weightFormatsText);
    const body = { number: this.number, weightFormats };
    const cmd = this.command.trim();
    if (this.hasLaunch || cmd) {
      const launch = { command: cmd, health: this.health.trim() || "/health" };
      if (this.mode === "none" && this.hadAdapter) launch.adapter = null;
      body.launch = launch;
    }
    const put = await this.ids.write("put", body);
    if (!put.done) { this.error = put.error; this.repaint(); return; }
    const warnings = Array.isArray(put.answer?.warnings) ? put.answer.warnings : [];
    this.weightWarnings = warnings;
    if (put.answer?.engineId) {
      this.weightFormatsText = EngineIdLaunchWindow.formatText(put.answer.engineId.weightFormats);
    }
    if (body.launch) {
      this.hasLaunch = true;
      if (this.mode === "none") {
        this.hadAdapter = false;
        this.pinRevision(null);
      }
    }
    if (body.launch && this.mode === "files" && (this.filesDirty || !this.hadAdapter)) {
      try {
        await this.ensureAllLoaded();
      } catch (error) {
        this.error = error; this.repaint(); return;
      }
      const files = this.files.map((f) => ({ name: f.name.trim(), content: f.content ?? "", executable: !!f.executable }));
      const saved = await this.ids.write("adapter/save", { number: this.number, files });
      if (!saved.done) { this.error = saved.error; this.repaint(); return; }
      const adapter = saved.answer?.engineId?.launch?.adapter || this.row()?.launch?.adapter || null;
      this.hadAdapter = !!adapter;
      this.pinRevision(adapter);
      this.filesDirty = false;
    }
    if (warnings.length) { this.repaint(); return; }
    this.win.close();
  }

  async review() {
    if (!Number.isInteger(this.adapterRev) || this.adapterRev < 1) return;
    const res = await this.ids.write("adapter/review", { number: this.number, rowId: this.rowId, rev: this.adapterRev, files: this.revisionFiles });
    if (!res.done) { this.error = res.error; this.repaint(); return; }
    this.open(this.number);
  }

  async revert(rev) {
    const res = await this.ids.write("adapter/revert", { number: this.number, rev });
    if (!res.done) { this.error = res.error; this.repaint(); return; }
    this.open(this.number);
  }
}
