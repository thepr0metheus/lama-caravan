import { CaravanIcon } from "./caravan-icons.js";
// /params — the aliases of engine launch parameters (#649, the owner's mockup a5 of 2026-12-12; the data is the controller's of #648).
// The page shows three things and nothing else: the aliases, the engine IDs they are written for, and the groups. The list stands at the
// left (ParamsList), the editor of the alias chosen at the right (AliasEditor, over an AliasDraft). The right pane is two thirds of the
// width, the list one third. Everything the page shows comes from `GET /api/aliases` (AliasCatalog), who is asking (`GET /api/auth/me`)
// and the engines' names and icons (`GET /api/engine-catalog`). Every write goes through `/api/aliases/*` and `/api/param-groups/*`.
// The address names the alias chosen — /params?alias=<id> — and the engine the list is narrowed to — ?engine=<id>, the link of an engine's
// row on /engines and of the machine's page (#760). The sets are the machine page's, not this page's (#505).
import { AliasCatalog } from "./alias-catalog.js";
import { AliasCommandText } from "./alias-command-text.js";
import { AliasDraft } from "./alias-draft.js";
import { AliasEditor } from "./alias-editor.js";
import { AliasEngineWindow } from "./alias-engine-window.js";
import { AliasRefusal } from "./alias-refusal.js";
import { AliasRoleDialog } from "./alias-role-dialog.js";
import { AliasWindow } from "./alias-window.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineMark } from "./engine-mark.js";
import { ParamGroupEditor } from "./param-group-editor.js";
import { ParamsList } from "./params-list.js";
import { Button } from "./ui-parts.js";
import { appConfirm, settleAppConfirm } from "./dialogs.js";
import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { applyLanguage, applyTheme, initLanguage, onLangChange, setupLangSelect, t } from "./i18n.js";
import { ui } from "./state.js";
import { $, api, copyText, escapeHtml, markPageState, fillVersionChipFromHealth, toast } from "./utils.js";

export class ParamsPage {
  /** The page's parts, by the ids the first drawing gives them. */
  static PARTS = { strip: "paramsStrip", notice: "paramsNotice", head: "paramsListHead", rows: "paramsRows", card: "paramsCard" };

  constructor(doc, get = api) {
    this.doc = doc; this.get = get; this.state = "asking"; this.error = ""; this.role = "";
    this.catalog = null; this.engines = [];
    this.list = new ParamsList();
    const asked = new URLSearchParams(doc.defaultView?.location?.search || "");
    this.alias = asked.get("alias") || ""; this.list.engine = asked.get("engine") || "";
    this.editor = new AliasEditor({ catalog: null, engines: [], admin: false });
    const write = (path, body) => this.get(path, { method: "POST", body });
    this.write = write;
    this.win = new AliasWindow(doc);
    this.roleDialog = new AliasRoleDialog({ win: this.win, write, done: (to) => this.load(this.editor.draft && !this.editor.draft.isNew ? this.editor.draft.id : to || "") });
    this.engineWindow = new AliasEngineWindow({ win: this.win, pick: (number, from) => this.addTab(number, from) });
    this.groupEditor = new ParamGroupEditor({ doc, write, admin: () => this.admin, reload: () => this.load() });
  }

  get admin() { return this.role === "admin"; }

  // ── reading ──────────────────────────────────────────────────────────────────────────────────────────

  /** Read everything the page shows. `chosen`: an alias to show after the reading (the one a save just wrote). */
  async load(chosen = "") {
    try {
      const [data, me, catalog] = await Promise.all([this.get("/api/aliases"), this.get("/api/auth/me"), this.get("/api/engine-catalog")]);
      if (!Array.isArray(catalog?.engines)) throw new Error(t("paramsUnread"));
      this.catalog = new AliasCatalog(data);
      this.engines = catalog.engines.filter((row) => EngineGroups.engine(row));
      if (!this.engines.some((row) => row.id === this.list.engine)) this.list.engine = "";    // no such engine: the whole list, as with none named
      this.role = !me.enabled ? "admin" : me.authenticated ? me.role : "";
      this.state = "read";
      Object.assign(this.editor, { catalog: this.catalog, engines: this.engines, admin: this.admin });
      this.refreshDraft(chosen);
      const chip = this.doc.getElementById?.("userChip"), name = this.doc.getElementById?.("userChipName");
      if (chip && name) { chip.hidden = !me.authenticated; name.textContent = `${me.user || ""}${this.role === "viewer" ? t("userViewerSuffix") : ""}`; }
    } catch (error) { this.state = "failed"; this.error = error.message; }
    this.paint();
  }

  /** After a reading: the alias to show is the one asked for, else the one shown (its draft read again, unless the person is typing in it). */
  refreshDraft(chosen) {
    const d = this.editor.draft;
    if (chosen && this.catalog.alias(chosen)) { this.alias = chosen; this.editor.open(AliasDraft.of(this.catalog.alias(chosen))); return; }
    if (d && !d.isNew) {
      if (!this.catalog.alias(d.id)) { this.alias = ""; this.editor.close(); return; }
      if (!d.dirty) this.editor.open(AliasDraft.of(this.catalog.alias(d.id)));
      return;
    }
    if (!d && this.alias && this.catalog.alias(this.alias)) this.editor.open(AliasDraft.of(this.catalog.alias(this.alias)));
    else if (!d) this.alias = "";
  }

  // ── drawing ──────────────────────────────────────────────────────────────────────────────────────────

  part(name) { return this.doc.getElementById?.(ParamsPage.PARTS[name]) || null; }

  paint() {
    const root = this.doc.getElementById("paramsRoot"); if (!root) return;
    if (this.state !== "read") {
      root.innerHTML = `<p class="params-page-note" data-t="params-page-note" data-t-state="${this.state}">${escapeHtml(this.state === "failed" ? this.error : t("paramsReading"))}</p>`;
      return;
    }
    if (!this.part("head")) {
      root.innerHTML = `<div class="params-strip" id="${ParamsPage.PARTS.strip}" data-t="params-strip"></div><div id="${ParamsPage.PARTS.notice}"></div>`
        + `<div class="params-layout"><aside class="params-list" data-t="params-list"><div class="params-list-head" id="${ParamsPage.PARTS.head}"></div>`
        + `<div class="params-list-rows" id="${ParamsPage.PARTS.rows}"></div></aside><section class="params-card" id="${ParamsPage.PARTS.card}" aria-live="polite"></section></div>`;
    }
    this.paintStrip(); this.paintNotice(); this.paintHead(); this.paintRows(); this.paintCard(); this.address();
  }

  paintStrip() { const strip = this.part("strip"); if (strip) strip.innerHTML = this.stripHtml(); }
  /** What the controller could not read, said by its number over the list: the list is not all there is, and an empty one is not «no aliases». */
  paintNotice() {
    const notice = this.part("notice");
    if (notice) notice.innerHTML = this.catalog.unread ? `<p class="params-unread" role="status" data-t="params-unread">${escapeHtml(t("paramsUnreadRows", { count: this.catalog.unread }))}</p>` : "";
  }

  paintHead() { const head = this.part("head"); if (head) head.innerHTML = this.list.headHtml({ catalog: this.catalog, engines: this.engines, admin: this.admin }); }

  paintRows() {
    const rows = this.part("rows");
    if (rows && this.state === "read") rows.innerHTML = this.list.rowsHtml({ catalog: this.catalog, engines: this.engines, admin: this.admin, selected: this.editor.draft?.id ?? "" });
  }

  paintCard() {
    const card = this.part("card");
    if (!card || this.state !== "read") return;
    card.innerHTML = this.editor.draft || !this.catalog.empty ? this.editor.html() : this.emptyHtml();
  }

  /** The engine IDs in a strip over the page: «E2 · probe», how many aliases are written for it, which engine and version it takes. */
  stripHtml() {
    const chips = this.catalog.engineIds.map((row) => {
      const words = this.editor.engineWords(row);
      const count = this.catalog.aliases.filter((alias) => alias.commands?.[row.number]).length;
      const mark = EngineMark.of(this.engines, row.engine || "", "", { unnamed: row.number });
      return `<span class="params-eid" data-t="params-eid" title="${escapeHtml(`${words.name} ${words.version}`)}"><span aria-hidden="true">${mark.html()}</span> ${new EngineIdLabel(row).html()}`
        + `<small>${escapeHtml(t("paramsStripCount", { count }))} · ${escapeHtml(words.name)} ${escapeHtml(words.version)}</small></span>`;
    }).join("");
    return `<span class="params-strip-title">${escapeHtml(t("paramsStripTitle"))}</span>${chips || `<small data-t="params-eid-none">${escapeHtml(t("paramsStripNone"))}</small>`}`
      + `<a class="params-strip-link" href="/engines#engine-ids" data-t="params-eid-link">${CaravanIcon.html("external")} ${escapeHtml(t("paramsReassignIds"))}</a>`;
  }

  /** The new caravan: no alias at all. One button takes the ready set; the person's own alias is the other way. */
  emptyHtml() {
    const acts = this.admin
      ? `<p>${new Button({ kind: "main", text: t("paramsTakeReady"), attrs: 'data-alias-ready="" data-t="alias-ready"' }).html()} ${new Button({ kind: "plain", icon: "plus", text: t("paramsNewAlias"), attrs: 'data-alias-new="" data-t="alias-new-empty"' }).html()}</p>`
        + `<p class="alias-hint">${escapeHtml(t("paramsReadyOnlyEmpty"))}</p>` : "";
    const items = ["paramsReadyItemGroups", "paramsReadyItemCommands", "paramsReadyItemRoles", "paramsReadyItemNames"].map((key) => `<li>${escapeHtml(t(key))}</li>`).join("");
    return `${this.editor.messageHtml()}<div class="params-card-empty" data-t="alias-empty"><h2>${escapeHtml(t("paramsEmptyTitle"))}</h2><p>${escapeHtml(t("paramsEmptyBody"))}</p>`
      + `<p>${escapeHtml(t("paramsReadyIntro"))}</p><ul class="params-ready-list" data-t="alias-ready-list">${items}</ul>${acts}</div>`;
  }

  /** The address names the alias chosen and the engine the list is narrowed to, so it can be given as a link. */
  address() {
    const view = this.doc.defaultView;
    if (!view?.history?.replaceState || !view.location) return;
    const id = this.editor.draft && !this.editor.draft.isNew ? this.editor.draft.id : "";
    const said = new URLSearchParams({ ...(this.list.engine && { engine: this.list.engine }), ...(id && { alias: id }) }).toString();
    const next = `${view.location.pathname}${said && `?${said}`}`;
    if (next !== `${view.location.pathname}${view.location.search}`) view.history.replaceState(null, "", next);
  }

  /** The pieces of the editor that follow what is typed — the foot, the tabs' marks, the notes, the line of the example — drawn again without the fields. */
  paintLive() {
    const card = this.part("card"); if (!card) return;
    const swap = (selector, html) => { const node = card.querySelector(selector); if (node) node.innerHTML = html; };
    const foot = card.querySelector(".alias-foot");
    const result = this.part("card")?.querySelector("[data-part-result]");
    if (result) {
      result.textContent = this.editor.result();
      if (!result.textContent) for (const example of this.part("card").querySelectorAll("[data-part-example]")) example.textContent = "";
    }
    if (foot) foot.outerHTML = this.editor.footHtml();
    const root = card.querySelector(".alias-editor");
    if (root) root.dataset.tState = !this.admin ? "viewer" : this.editor.draft.isNew ? "new" : this.editor.draft.dirty ? "dirty" : "clean";
    swap("[data-alias-tabs]", this.editor.tabsHtml());
    swap("[data-alias-bounds]", this.editor.boundsHtml());
    swap("[data-alias-notes-problem]", this.editor.problemHtml());
    if (this.editor.tab) {
      swap("[data-alias-notes]", this.editor.notesHtml(this.editor.tab));
      const line = card.querySelector('[data-t="alias-example-line"]');
      if (line && this.doc.activeElement?.matches?.("[data-alias-sample]")) line.textContent = this.editor.exampleLine(this.editor.tab);
      else swap("[data-alias-example]", this.editor.exampleHtml(this.editor.tab));
    }
    this.paintRows();
  }

  // ── choosing ─────────────────────────────────────────────────────────────────────────────────────────

  /** Whether the pane may change under the person: typed words are left only when they agree to lose them. */
  async leaveForm() {
    if (!this.editor.draft?.dirty) return true;
    return appConfirm(t("launchDiscardDraft"));
  }

  async choose(id) {
    if (id === this.editor.draft?.id) return;
    if (!(await this.leaveForm())) return;
    this.alias = id;
    this.editor.open(AliasDraft.of(this.catalog.alias(id)));
    this.paintRows(); this.paintCard(); this.address();
  }

  /** A new alias in the pane, no popup: the controller gives its ID at «Save». `group` "" the first group; `role` a free role to claim. */
  async newAlias(group = "", role = "") {
    if (!this.admin || !(await this.leaveForm())) return;
    const draft = AliasDraft.blank(group || this.catalog.groups[0]?.id || "");
    if (role) draft.claimRole(role, this.catalog.roleTemplate(role));
    this.alias = ""; this.editor.open(draft);
    this.paintRows(); this.paintCard(); this.address();
  }

  // ── writes ───────────────────────────────────────────────────────────────────────────────────────────

  /** What a refusal says, in the pane: the reason in the screen's language. */
  refuse(error) { this.editor.message = new AliasRefusal(error); this.paintCard(); }

  async save() {
    const d = this.editor.draft;
    if (!this.admin || !d || !d.dirty || d.missing.length || this.editor.boundsWrong || this.editor.notesWrong || this.editor.busy) return;
    this.editor.busy = true; this.editor.message = ""; this.paintLive();
    try {
      const answer = await this.write("/api/aliases/put", d.payload());
      this.editor.busy = false;
      const warnings = (answer.warnings || []).map((w) => `<li>${escapeHtml(t("paramsWarnDuplicate", { id: w.engineId, flag: w.flag, name: w.aliasName }))}</li>`).join("");
      await this.load(answer.id);
      if (warnings) { this.editor.message = `<ul class="alias-notes" data-t="alias-warnings">${warnings}</ul>`; this.paintCard(); }
    } catch (error) { this.editor.busy = false; this.refuse(error); }
  }

  undo() {
    const d = this.editor.draft; if (!d?.dirty) return;
    if (d.isNew) { this.editor.close(); this.paintRows(); this.paintCard(); return; }
    this.editor.open(AliasDraft.of(this.catalog.alias(d.id)));
    this.paintCard(); this.paintRows();
  }

  async remove() {
    const d = this.editor.draft; if (!this.admin || !d || d.isNew) return;
    if (!(await appConfirm(t("paramsDeleteAsk", { name: d.name }), { danger: true, confirmLabel: t("deleteAction") }))) return;
    try { await this.write("/api/aliases/remove", { id: d.id }); this.editor.close(); await this.load(); }
    catch (error) { this.refuse(error); }
  }

  /** A system alias is not deleted: the window says what to do, and offers the one step that is the person's. */
  async systemDelete() {
    const d = this.editor.draft; if (!d?.heldRole) return;
    const role = AliasCatalog.roleName(d.heldRole);
    if (await appConfirm(t("paramsSystemWhy", { role }), { confirmLabel: t("paramsRoleMove") })) await this.openRole(d.heldRole);
  }

  async openRole(role, to = "") {
    if (!this.admin || !(await this.leaveForm())) return;
    this.roleDialog.open({ role, catalog: this.catalog, to });
  }

  async takeReady() {
    if (!this.admin) return;
    this.editor.message = "";
    try { const answer = await this.write("/api/aliases/ready", {}); await this.load(); toast(t("paramsReadyDone", { count: answer.added })); }
    catch (error) { this.editor.message = new AliasRefusal(error); this.paintCard(); }
  }

  async copyId(id) { toast(t((await copyText(id)) ? "paramsIdCopied" : "paramsIdCopyFailed")); }

  addTab(number, from) {
    const d = this.editor.draft; if (!d) return;
    d.addTab(number, from || null); this.editor.tab = number; this.paintCard(); this.paintRows();
  }

  async write2(path, body) { // a write of the groups: the page reads again after it, and a refusal shows in the pane
    this.editor.message = "";
    try { await this.write(path, body); await this.load(); } catch (error) { this.refuse(error); }
  }

  async removeGroup(id) {
    const group = this.catalog.group(id);
    if (!this.admin || !group) return;
    if (!(await appConfirm(t("paramsGroupDelete", { name: this.catalog.groupName(id) }), { danger: true, confirmLabel: t("deleteAction") }))) return;
    await this.write2("/api/param-groups/remove", { id });
  }

  // ── dragging ─────────────────────────────────────────────────────────────────────────────────────────

  dragStart(event) {
    if (!this.admin) return;
    const handle = event.target.closest?.("[data-alias-drag], [data-params-drag-group]");
    if (!handle) return;
    const group = handle.dataset.paramsDragGroup;
    this.dragged = { id: group || handle.dataset.aliasDrag, group: !!group };
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", this.dragged.id);
  }

  /** Where a drop would land: an alias row (before it), a group head (the end of that group), or a group's rows (the end of it). */
  dropTarget(event) {
    if (!this.dragged) return null;
    const el = event.target.closest?.(this.dragged.group ? "[data-alias-drop-group]" : "[data-alias-drop], [data-alias-drop-group], [data-alias-drop-end]");
    return el || null;
  }

  dragOver(event) {
    const target = this.dropTarget(event);
    if (!target) return;
    event.preventDefault(); event.dataTransfer.dropEffect = "move";
    this.markDrop(target);
  }

  markDrop(target = null) {
    if (this.markedDrop === target) return;
    this.markedDrop?.classList.remove("params-drop");
    this.markedDrop = target; target?.classList.add("params-drop");
  }

  drop(event) {
    const target = this.dropTarget(event);
    if (!target) return;
    event.preventDefault();
    const { id, group } = this.dragged;
    this.endDrag();
    if (group) return this.moveGroup(id, target.dataset.aliasDropGroup);
    if (target.dataset.aliasDrop) {
      const before = target.dataset.aliasDrop, row = this.catalog.alias(before);
      return before === id || !row ? null : this.moveAlias(id, row.group, before);
    }
    return this.moveAlias(id, target.dataset.aliasDropGroup || target.dataset.aliasDropEnd, null);
  }

  endDrag() { this.dragged = null; this.markDrop(); }

  moveAlias(id, group, before) { return this.admin ? this.write2("/api/aliases/move", { id, group, before }) : null; }

  moveGroup(id, onto) {
    if (!this.admin || id === onto) return null;
    const order = this.catalog.groups.map((g) => g.id);
    order.splice(order.indexOf(onto), 0, order.splice(order.indexOf(id), 1)[0]);
    return this.write2("/api/param-groups/order", { order });
  }

  // ── what the person types ────────────────────────────────────────────────────────────────────────────

  /** A field of the pane read into the draft. */
  field(el) {
    const d = this.editor.draft; if (!d || !this.admin) return;
    this.editor.probe = null;
    if (this.editor.notice instanceof AliasRefusal) {
      this.editor.message = "";
      this.part("card")?.querySelector("[data-t=alias-message]")?.remove();
    }
    const key = el.dataset.aliasField;
    if (el.dataset.aliasNotesField) return this.editor.notesInput(el);
    if (el.dataset.aliasPlace) return d.placeLine(this.editor.tab, el.dataset.aliasPlace, el.value);
    if (key === "part-model") { this.editor.modelPath = el.value; return; }
    if (key === "is-part") return d.selectPart(el.checked);
    if (key === "part-masks") { d.part.masks = el.value.split(/\r?\n/).filter((line) => line.trim()); return; }
    if (key === "part-unit") { if (el.value) d.part.unit = el.value; else delete d.part.unit; return; }
    if (key === "number-integer") d.number.integer = el.checked;
    else if (key?.startsWith("number-")) d.number[key.slice(7)] = el.value;
    else if (key === "role") { d.claimRole(el.value, this.catalog.roleTemplate(el.value)); this.sampleReset(); }
    else if (key) d[key] = el.value;
    const command = el.dataset.aliasCommand;
    if (command && this.editor.tab) {
      const typed = (d.typed[this.editor.tab] ||= {});
      typed[command] = command === "choices" ? el.value.split(/[,\n]/).map((s) => s.trim()).filter(Boolean) : el.value;
    }
  }

  async modelChoices() {
    const list = this.doc.getElementById("part-models");
    if (!this.admin || !list || list.children.length) return;
    try {
      const answer = await this.get("/api/models/rows");
      const paths = (answer.models || []).map((row) => row.path).filter((path) => path && !/-(?!00001)\d{5}-of-\d{5}\.gguf$/i.test(path));
      list.innerHTML = paths.map((path) => `<option value="${escapeHtml(path)}"></option>`).join("");
    } catch (error) { this.refuse(error); }
  }

  async checkPart() {
    const editor = this.editor, draft = editor.draft;
    if (!this.admin || !draft?.part) return;
    const probe = { key: draft.fingerprint(), path: editor.modelPath, pending: true };
    editor.probe = probe;
    this.paintLive();
    try {
      probe.answer = await draft.previewPart(this.write, probe.path);
    } catch (error) { probe.error = error; }
    probe.pending = false;
    if (editor.probe === probe && draft === editor.draft && editor.result()) this.paintCard();
  }

  insertValue() {
    const input = this.part("card")?.querySelector('[data-alias-command="line"]');
    if (!input || !this.admin) return;
    const made = AliasCommandText.insertValue(input.value, input.selectionStart);
    input.value = made.line; input.focus(); input.setSelectionRange?.(made.caret, made.caret);
    this.field(input); this.paintLive();
  }

  // ── presses ──────────────────────────────────────────────────────────────────────────────────────────

  clicked(target) {
    const by = (key) => target.closest(`[data-${key}]`)?.getAttribute(`data-${key}`) ?? null;
    const card = this.part("card");
    if (by("check-part") !== null) return this.checkPart();
    if (by("alias-pick") !== null) return this.choose(by("alias-pick"));
    if (by("alias-copy") !== null) return this.copyId(by("alias-copy"));
    if (by("alias-fold") !== null) { const id = by("alias-fold"); if (this.list.folded.has(id)) this.list.folded.delete(id); else this.list.folded.add(id); return this.paintRows(); }
    if (by("alias-filter") !== null) { this.list.filter = by("alias-filter"); this.paintHead(); return this.paintRows(); }
    if (target.closest("[data-alias-engine-all]")) { this.list.engine = ""; this.paintHead(); this.paintRows(); return this.address(); }
    if (by("alias-new") !== null) return this.newAlias(by("alias-new"));
    if (by("alias-new-role") !== null) return this.newAlias("", by("alias-new-role"));
    if (by("alias-role-assign") !== null) return this.openRole(by("alias-role-assign"));
    if (target.closest("[data-alias-ready]")) return this.takeReady();
    if (target.closest("[data-params-group-add]")) return this.groupEditor.open();
    if (by("params-group-edit") !== null) return this.groupEditor.open(this.catalog.group(by("params-group-edit")));
    if (by("params-group-delete") !== null) return this.removeGroup(by("params-group-delete"));
    if (!card?.contains(target)) return null;
    if (by("alias-type") !== null) return this.setType(by("alias-type"));
    if (by("alias-tab") !== null) { this.editor.tab = by("alias-tab"); return this.paintCard(); }
    if (target.closest("[data-alias-tab-add]")) return this.engineWindow.open(this.editor);
    if (by("alias-tab-remove") !== null) return this.removeTab(by("alias-tab-remove"));
    if (target.closest("[data-alias-insert-v]")) return this.insertValue();
    if (target.closest("[data-alias-notes-act]")) return this.pressNotes(target.closest("[data-alias-notes-act]"));
    if (by("alias-copy-to") !== null) { this.editor.draft.copyCommand(this.editor.tab, by("alias-copy-to")); this.editor.tab = by("alias-copy-to"); return this.paintCard(); }
    if (target.closest("[data-alias-save]")) return this.save();
    if (target.closest("[data-alias-undo]")) return this.undo();
    if (target.closest("[data-alias-delete-system]")) return this.systemDelete();
    if (target.closest("[data-alias-delete]")) return this.remove();
    if (target.closest("[data-alias-role-move]")) return this.openRole(this.editor.draft.heldRole);
    return null;
  }

  setType(type) {
    const d = this.editor.draft; if (!this.admin || !d || this.editor.locked) return;
    d.setType(type); this.sampleReset(); this.paintCard(); this.paintRows();
  }

  /** «+» or the remove of a row of the notes of values: the rows are drawn again, and a new row takes the caret. */
  pressNotes(button) {
    if (!this.admin || !this.editor.draft || !this.editor.notesPress(button)) return;
    this.paintCard();
    const add = button.dataset.aliasNotesAct.endsWith("-add");
    const boxes = this.part("card")?.querySelectorAll?.(`[data-alias-notes-field="${button.dataset.aliasNotesAct.startsWith("choice") ? "choice" : "hint"}"]`);
    if (add && boxes?.length) boxes[boxes.length - 1].focus?.();
  }

  sampleReset() { this.editor.sample = ""; }

  removeTab(number) {
    const d = this.editor.draft; if (!d) return;
    d.removeTab(number); this.editor.tab = this.editor.tabs[0] || ""; this.paintCard(); this.paintRows();
  }

  bind() {
    this.doc.addEventListener("dragstart", (event) => this.dragStart(event));
    this.doc.addEventListener("dragover", (event) => this.dragOver(event));
    this.doc.addEventListener("drop", (event) => this.drop(event));
    this.doc.addEventListener("dragend", () => this.endDrag());
    this.doc.addEventListener("click", (event) => {
      const target = event.target;
      const menu = this.doc.getElementById("userMenu");
      if (target.closest("#userChipBtn") && menu) menu.hidden = !menu.hidden;
      else if (!target.closest("#userChip") && menu) menu.hidden = true;
      if (target.closest("#userMenuLogout")) this.get("/api/auth/logout", { method: "POST", body: {} }).then(() => { this.doc.defaultView.location.href = "/login"; });
      // A window and the group form handle their own presses.
      if (target.closest("dialog")) return;
      this.clicked(target);
    });
    // The search narrows the rows as it is typed; the field is not drawn again, so it keeps the caret.
    this.doc.addEventListener("focusin", (event) => {
      if (event.target.matches?.('[data-alias-field="part-model"]')) this.modelChoices();
    });
    this.doc.addEventListener("input", (event) => {
      const el = event.target;
      if (el.matches?.("[data-alias-query]")) { this.list.query = el.value; this.paintRows(); return; }
      if (el.matches?.("[data-alias-sample]")) { this.editor.sample = el.value; this.paintLive(); return; }
      if (el.matches?.("[data-alias-field], [data-alias-command], [data-alias-place], [data-alias-notes-field]") && !el.closest("dialog")) { this.field(el); this.paintLive(); }
    });
    this.doc.addEventListener("change", (event) => {
      const el = event.target;
      if (el.closest?.("dialog") || !el.matches?.("[data-alias-field], [data-alias-command], [data-alias-place], [data-alias-notes-field]")) return;
      this.field(el);
      if (el.matches("select, [type=checkbox]")) this.paintCard(); else this.paintLive();
    });
    this.doc.defaultView?.addEventListener?.("beforeunload", (event) => { if (this.editor.draft?.dirty) event.preventDefault(); });
  }
}

// Entry point only; all page state belongs to ParamsPage, so a second page/test has its own.
document.addEventListener("DOMContentLoaded", async () => {
  await initLanguage(); applyTheme(); applyLanguage(); setupLangSelect(); fillVersionChipFromHealth();
  const page = new ParamsPage(document); page.bind(); onLangChange(() => page.paint());
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  $("confirmCancel").addEventListener("click", () => settleAppConfirm(false));
  $("confirmDelete").addEventListener("click", () => { if (ui.pendingConfirm) ui.pendingConfirm(); });
  $("confirmOverlay").addEventListener("click", (e) => { if (e.target.id === "confirmOverlay") settleAppConfirm(false); });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !$("confirmOverlay").hidden) settleAppConfirm(false); });
  await page.load(); markPageState(page.state === "read" ? "ready" : "error", page.error || "");
});
