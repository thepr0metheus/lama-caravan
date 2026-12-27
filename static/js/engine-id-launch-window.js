// The modal window «Launch E34 (…)» for editing an engine ID's launch command, health path, and versioned adapter files (#719 Variant A).
// What a person typed in it is theirs until it is written (#772): a press beside «Save» writes its own and leaves it, and one opening of the window is one object, so
// an answer that comes after the window was shut finds no other window's fields.
import { EngineIdRefusal, ReadingRefusal } from "./alias-refusal.js";
import { AliasWindow } from "./alias-window.js";
import { CaravanIcon } from "./caravan-icons.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { IsolatedWords } from "./isolated-words.js";
import { Badge, Button } from "./ui-parts.js";
import { escapeHtml, toast } from "./utils.js";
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

  /** `doc`: document; `ids`: EngineIds; `row`: the engine ID's row, as the table holds it. */
  constructor({ doc, ids, row }) {
    Object.assign(this, { doc, ids });
    this.win = new AliasWindow(doc);
    this.number = row.number;
    this.title = t("engineIdsLaunchWinTitle", { id: new EngineIdLabel(row).text });
    this.hasLaunch = !!row.launch;
    this.command = row.launch?.command || "";
    this.health = row.launch?.health || "/health";
    this.weightFormatsText = EngineIdLaunchWindow.formatText(row.weightFormats);
    this.mode = row.launch?.adapter ? "files" : "none";
    // A file's words are read when it is picked: `rev` is the revision it was listed in.
    this.files = []; this.selected = -1; this.filesDirty = false;
    this.writing = false; this.refusal = null; this.weightWarnings = [];
    this.adapterRev = null;
    this.hold(row);
  }

  get isOpen() { return this.win.isOpen; }
  close() { this.win.close(); }

  open() {
    this.win.open({
      title: this.title,
      hook: "engine-id-launch", closeHook: "engine-id-launch-close", cls: "engine-id-window is-launch",
      body: this.bodyHtml(), foot: this.footHtml(),
      click: (target) => this.clicked(target),
      change: (target) => this.changed(target),
      input: (target) => this.typed(target),
    });
  }

  row() { return this.ids.row(this.number); }

  /** The adapter as `row` holds it: the revision in force and its files. Files a person changed stay — they are the next revision —, and so do those of a revision that
   *  is in force still. */
  hold(row) {
    const adapter = row.launch?.adapter || null, before = this.adapterRev;
    this.hadAdapter = !!adapter;
    this.rowId = row.rowId || "";
    this.pinRevision(adapter);
    if (this.filesDirty || (before !== null && before === this.adapterRev)) return;
    this.files = (adapter?.files || []).map((f) => ({ name: f.name, rev: this.adapterRev, executable: !!f.executable, content: null, loaded: false }));
    this.selected = -1;
  }

  /** The revision the window shows, and its files with their sums: the review mark names exactly them (#714), so a revision that moved
   *  under the window is refused by the controller rather than marked unread. */
  pinRevision(adapter) {
    this.adapterRev = Number.isInteger(adapter?.current) && adapter.current >= 1 ? adapter.current : null;
    this.revisionFiles = (adapter?.files || []).map((file) => ({ name: file.name, sha256: file.sha256 }));
  }

  /** Whether press `act` can be asked now: no write is on its way, and what «Save» writes is whole. */
  may(act) { return !this.writing && !this.ids.busy && (act !== "save" || !this.hasLaunch || !!this.command.trim()); }

  /** The page was drawn anew, so a write may have begun or ended: the buttons that ask for one are shut or open by it, and stand where they stood. */
  follow() {
    for (const button of this.win.dialog?.querySelectorAll("[data-eid-launch-writes]") ?? []) button.disabled = !this.may(button.dataset.eidLaunchAct);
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
    const err = this.refusal ? this.refusal.html('data-t="engine-id-launch-error"') : "";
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
      ? new Button({ kind: "main", text: t("engineIdsAdapterMarkReviewed"), attrs: `dir="auto" data-eid-launch-act="review" data-eid-launch-writes="" data-eid-rev="${this.adapterRev}" data-t="engine-id-launch-review"`, disabled: !this.may("review") }).html()
      : "";
    return `<div class="eid-files">${chips}${addBtn}${reviewBtn}</div>${this.fileEditorHtml()}`;
  }

  fileEditorHtml() {
    const file = this.files[this.selected];
    if (!file) return "";
    if (file.reading) return `<p class="eid-hint" dir="auto">${escapeHtml(t("loading"))}</p>`;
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
        : new Button({ kind: "plain", text: t("engineIdsAdapterRevertThis"), attrs: `dir="auto" data-eid-launch-act="revert" data-eid-launch-writes="" data-eid-rev="${rev.rev}" data-t="engine-id-launch-revert"`, disabled: !this.may("revert") }).html();
      return `<div class="eid-rev-item"><span>${meta}</span>${right}</div>`;
    }).join("");
    return `<div class="eid-field"><label dir="auto">${escapeHtml(t("engineIdsAdapterPrevRevs"))}</label><div class="eid-rev-list">${rows}</div></div>`;
  }

  footHtml() {
    const save = new Button({ kind: "main", text: t("engineIdsSaveLaunch"), disabled: !this.may("save"),
      attrs: 'dir="auto" data-eid-launch-act="save" data-eid-launch-writes="" data-t="engine-id-launch-save"' }).html();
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
    if (field === "mode") { this.mode = target.value === "files" ? "files" : "none"; this.refusal = null; this.repaint(); }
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
    this.selected = this.files.length - 1; this.filesDirty = true; this.refusal = null; this.repaint();
  }

  delFile(idx) {
    if (idx < 0 || idx >= this.files.length) return;
    this.files.splice(idx, 1);
    this.selected = this.files.length ? Math.min(idx, this.files.length - 1) : -1;
    this.filesDirty = true; this.refusal = null; this.repaint();
  }

  async pickFile(idx) {
    const file = this.files[idx];
    if (!file) return;
    this.selected = idx; this.refusal = null;
    if (file.loaded) { this.repaint(); return; }
    file.reading = true; this.repaint();
    const refusal = await this.read(file);
    file.reading = false;
    // Another file is shown by now: the words of this one are read, and why they were not is said when it is picked again.
    if (this.files[this.selected] !== file) return;
    this.refusal = refusal; this.repaint();
  }

  /** The words of `file`, as the revision it was listed in has them; why they were not read, or null. */
  async read(file) {
    try {
      const answer = await this.ids.adapterFile(this.number, file.name, file.rev);
      file.content = String(answer.content ?? ""); file.executable = !!answer.executable; file.loaded = true;
      return null;
    } catch (error) { return new ReadingRefusal(error); }
  }

  /** «Save»: the launch line and the weight formats, then the adapter's files. Written, the window goes, unless the caravan warned of a format. Shut meanwhile, it
   *  writes all the same, and the page says what it was refused. */
  async save() {
    this.writing = true; this.refusal = null; this.weightWarnings = [];
    const refusal = await this.put() || await this.putFiles();
    this.writing = false;
    if (refusal) this.refuse(refusal);
    else if (this.weightWarnings.length) this.repaint();
    else this.win.close();
  }

  /** Why the caravan did not do what was asked: the window says it, or the page once a person shut the window. */
  refuse(refusal) {
    this.refusal = refusal;
    if (this.isOpen) this.repaint(); else toast(refusal.words);
  }

  /** The launch line, the health path and the weight formats written: why they were not, or null. */
  async put() {
    const body = { number: this.number, weightFormats: EngineIdLaunchWindow.parseFormats(this.weightFormatsText) };
    const cmd = this.command.trim();
    if (this.hasLaunch || cmd) {
      const launch = { command: cmd, health: this.health.trim() || "/health" };
      if (this.mode === "none" && this.hadAdapter) launch.adapter = null;
      body.launch = launch;
    }
    const { done, error, answer } = await this.ids.write("put", body);
    if (!done) return new EngineIdRefusal(error);
    this.weightWarnings = Array.isArray(answer?.warnings) ? answer.warnings : [];
    if (answer?.engineId) this.weightFormatsText = EngineIdLaunchWindow.formatText(answer.engineId.weightFormats);
    if (body.launch) {
      this.hasLaunch = true;
      if (this.mode === "none") {
        this.hadAdapter = false;
        this.pinRevision(null);
      }
    }
    return null;
  }

  /** The files as the adapter's next revision, where a person changed them or the adapter is new: why they were not written, or null. Whatever is written meanwhile
   *  from the table, they are not lost: they wait their turn. */
  async putFiles() {
    if (!this.hasLaunch || this.mode !== "files" || !(this.filesDirty || !this.hadAdapter)) return null;
    for (const file of this.files) {
      const unread = file.loaded ? null : await this.read(file);
      if (unread) return unread;
    }
    const files = this.files.map((f) => ({ name: f.name.trim(), content: f.content ?? "", executable: !!f.executable }));
    const { done, error, answer } = await this.ids.inTurn("adapter/save", () => ({ number: this.number, files }));
    if (!done) return new EngineIdRefusal(error);
    const adapter = answer?.engineId?.launch?.adapter || this.row()?.launch?.adapter || null;
    this.hadAdapter = !!adapter;
    this.pinRevision(adapter);
    this.filesDirty = false;
    return null;
  }

  review() {
    if (this.adapterRev === null) return undefined;
    return this.adapt("adapter/review", { number: this.number, rowId: this.rowId, rev: this.adapterRev, files: this.revisionFiles });
  }

  revert(rev) { return this.adapt("adapter/revert", { number: this.number, rev }); }

  /** A press that writes the adapter alone: the window shows the revision in force after it, and what a person typed stays typed. */
  async adapt(path, body) {
    const { done, error } = await this.ids.write(path, body);
    if (!done) { this.refuse(new EngineIdRefusal(error)); return; }
    const row = this.row();
    if (row) this.hold(row);
    this.refusal = null; this.repaint();
  }
}
