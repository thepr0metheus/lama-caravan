import { CaravanIcon } from "./caravan-icons.js";
// Shared catalog editing has one owner; changing the order never changes a runner or a per-model group.
// On /engines in variant А (issue #227, the owner's choice of 2026-11-21) it owns three things of the page: which engine the card shows
// (the selection), the operator's shared order — one order for every page that lists engines, moved by a row's arrows or its drag
// within its group of the list — and the editor of an engine's name and notes (the card's Description tab), with the ＋ of a new
// group. The list around the rows (engine-list.js) and the card (engine-card.js) draw what it owns; it draws a row and the editor.
import { EngineGroups } from "./engine-groups.js";
import { EngineIconField } from "./engine-icon-field.js";
import { EngineMark } from "./engine-mark.js";
import { EngineNote } from "./engine-note.js";
import { appConfirm } from "./dialogs.js";
import { Button, Row } from "./ui-parts.js";
import { errorWords, lang, t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class EngineCatalogPage {
  constructor({ doc, rows, write, reload, paint, admin, parameters }) {
    Object.assign(this, { doc, rows, write, reload, paint, admin, parameters });
    this.icon = new EngineIconField();
    this.selected = ""; this.adding = false; this.draft = null; this.busy = false; this.dragged = ""; this.draggedShelf = ""; this.message = "";
  }

  /** Engine `id` shown in the card, and named in the page's address (#499): the page opens on `?engine=` (EnginesPage), and a reload or
   *  a link sent on came back to the first engine of the list while the address did not follow the choice. The address is replaced, not
   *  pushed: a choice in the list is not a page of the history. */
  select(id) {
    this.icon = new EngineIconField();
    this.adding = false; this.selected = id; this.draft = null; this.message = "";
    this.doc.defaultView?.history?.replaceState?.(this.doc.defaultView.history.state ?? null, "", EngineGroups.href("engines", id));
    this.paint();
  }

  focusEditor() { this.doc.querySelector?.("[data-engine-form]")?.scrollIntoView?.({ block: "nearest" }); }

  current() { return this.rows().find(row => row.id === this.selected) || this.rows()[0] || null; }
  status(row) { return EngineGroups.status(row); }

  /** One row of the list (the Row part): the engine's mark, its name over `facts`, `value` at its right, and for an admin the arrows that
   *  move it past its neighbours in its group — `prev` and `next` are their ids, "" at an end — and the grip it is dragged by within its
   *  `shelf`. Its hover says the name and the notes, by the one rule of every place an engine is shown (EngineNote). */
  rowHtml(engine, { shelf = "", prev = "", next = "", facts = "", factsTip = "", dots, noteIcon, comments, value = "", valueTitle = "", note = "", noteTone = "" } = {}) {
    const label = EngineGroups.label(engine), admin = this.admin(), editable = admin && !this.busy;
    const on = !this.adding && engine.id === this.current()?.id;
    const id = escapeHtml(engine.id);
    const move = (way, to) => new Button({ kind: "icon", icon: way < 0 ? "move-up" : "move-down", label: t(way < 0 ? "launchMoveUp" : "launchMoveDown", { name: label }),
      attrs: `data-engine-move="${id}" data-engine-way="${way}" data-engine-to="${escapeHtml(to)}" data-engines-focus="${way < 0 ? "up" : "down"}:${id}"`,
      disabled: !editable || !to }).html();
    const arrows = admin ? `<span class="engine-catalog-arrows" role="group" aria-label="${escapeHtml(t("engineCatalogOrder"))}">${move(-1, prev)}${move(1, next)}</span>` : "";
    const grip = admin ? `<span class="engine-catalog-grip" aria-hidden="true">${CaravanIcon.html("grip")}</span>` : "";
    const mark = `<span class="engine-catalog-mark" aria-hidden="true">${EngineMark.from(engine).html()}</span>`;
    return new Row({
      state: grip + mark, title: label, facts, factsTip, dots, noteIcon, comments, value, valueTitle, note, noteTone, tail: arrows,
      label: [label, facts, note].filter(Boolean).join(" · "),
      open: `data-engine-select="${id}" data-engines-focus="row:${id}"${on ? ' aria-current="true"' : ""}`,
      attrs: `data-engine-row="${id}" data-engine-shelf="${escapeHtml(shelf)}" draggable="${editable}" data-t="engine-catalog-row" data-t-id="${id}"`
        + `${on ? ' data-t-state="selected"' : ""} title="${escapeHtml(EngineNote.join(label, EngineNote.of(engine, t)))}"`,
    }).html();
  }

  /** The ＋ of a new catalog group: an admin's, held while a write is on its way. */
  addHtml() {
    return this.admin() ? new Button({ kind: "quiet", icon: "plus", text: t("engineCatalogAdd"), attrs: 'data-engine-add data-engines-focus="add" data-t="engine-catalog-add"', disabled: this.busy }).html() : "";
  }

  /** What the last write said: the order saved, or the refusal in its own words. */
  messageHtml() { return `<p class="engine-catalog-message" role="status">${escapeHtml(this.message)}</p>`; }

  editor(row) {
    if (!row && !this.adding) return "";
    const name = this.draft?.name ?? (this.adding ? "" : EngineGroups.label(row));
    const id = this.draft?.id ?? (this.adding ? "" : row.id);
    const note = this.draft?.note ?? (this.adding ? "" : row.note || "");
    // An engine with a description of its own shows it in the empty field, as what the pages say until the owner writes his (issue #143).
    const hint = (!this.adding && EngineNote.ownWords(row, t, lang)) || t("engineGroupNotePlaceholder");
    const editable = this.admin() && !this.busy;
    const label = (key, input) => `<label>${escapeHtml(t(key))}${input}</label>`;
    const field = (key, value, extra = "") => `<input name="${key}" data-engine-field="${key}" value="${escapeHtml(value)}"${extra}${editable ? "" : " disabled"} required>`;
    const status = this.adding ? this.status({ registered: false }) : this.status(row);
    // The engine's name heads its card; the form says only its standing. A new group's form is the card itself, and says what it adds.
    const head = this.adding ? `<header><h3>${escapeHtml(t("engineCatalogAdd"))}</h3>${status}</header>` : `<header>${status}</header>`;
    return `<form class="engine-catalog-editor" data-engine-form data-t="engine-catalog-editor">${head}`
      + label("engineGroupName", field("name", name, ' maxlength="80"'))
      + label("engineGroupId", field("id", id, this.adding ? ' maxlength="80" pattern="[a-z0-9][a-z0-9\\-]*" placeholder="my-engine"' : " readonly"))
      + `<p class="engine-catalog-hint">${escapeHtml(t("engineGroupIdHint"))}</p>`
      + label("engineGroupNote", `<textarea name="note" data-engine-field="note" data-t="engine-catalog-note" rows="3" maxlength="1000" placeholder="${escapeHtml(hint)}"${editable ? "" : " disabled"}>${escapeHtml(note)}</textarea>`)
      // The engine's editor is the one place an icon is set by address (#723); «Add by link» never asks for it.
      + (this.admin() ? this.icon.html(row, { disabled: !editable, address: true }) : "")
      + (this.adding ? `<p>${escapeHtml(t("engineGroupNoLaunch"))}</p>` : this.statusHtml(row) ? `<div class="engine-catalog-editor-actions">${this.statusHtml(row)}</div>` : "")
      + (this.admin() ? `<footer><button type="submit"${editable ? "" : " disabled"} data-t="engine-catalog-save">${escapeHtml(t("save"))}</button>${this.adding ? `<button type="button" data-engine-cancel>${escapeHtml(t("cancel"))}</button>` : ""}</footer>` : "") + `</form>`;
  }

  /** What stands beside the fields while the row is what it is: that a runner registered in the registry is protected. Its own method,
   *  because the form's own acts row holds this and nothing dangerous (issue #298): the way out moved below the fields, into the card's
   *  danger zone, which calls `deleteHtml` — the words and the hook of a removal stay here, with the page that answers them. */
  statusHtml(row) {
    return !this.adding && row && row.registered ? `<span class="engine-catalog-protected">${CaravanIcon.html("done")} ${escapeHtml(t("engineGroupProtected"))}</span>` : "";
  }

  /** The removal of a group the caravan itself made, in the words and with the hook of this page; "" for what no hand may take away: a
   *  group being added has nothing to remove, a package added by link leaves the caravan by the card's own act, and a registered runner
   *  is not the caravan's to delete. */
  deleteHtml(row) {
    if (this.adding || !row || row.package === "link" || row.registered || !this.admin()) return "";
    return `<button type="button" class="danger" data-engine-delete="${escapeHtml(row.id)}" data-t="engine-catalog-delete"${this.busy ? " disabled" : ""}>`
      + `${escapeHtml(t("deleteAction"))}</button>`;
  }

  input(input) {
    if (this.icon.input(input) || !input?.dataset?.engineField) return;
    const form = input.closest("[data-engine-form]");
    this.draft = { name: form.querySelector('[name="name"]').value, id: form.querySelector('[name="id"]').value, note: form.querySelector('[name="note"]').value };
    if (this.adding && input.dataset.engineField === "name" && !this.idEdited) {
      const id = input.value.toLowerCase().normalize("NFKD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 80);
      this.draft.id = id; form.querySelector('[name="id"]').value = id;
    }
    if (input.dataset.engineField === "id") this.idEdited = true;
  }

  async save(form) {
    if (!this.admin() || this.busy || !form.reportValidity()) return;
    const name = form.querySelector('[name="name"]').value.trim(), id = form.querySelector('[name="id"]').value.trim();
    const note = form.querySelector('[name="note"]').value;
    const existing = this.adding ? this.rows().find(row => row.id === id || EngineGroups.label(row).toLocaleLowerCase() === name.toLocaleLowerCase()) : null;
    if (existing) { this.select(existing.id); this.message = t("engineGroupExists"); this.paint(); return; }
    this.busy = true; this.paint();
    try {
      await this.write("/api/engine-catalog/put", { id, name, note, ...await this.icon.payload() });
      this.icon = new EngineIconField();
      this.selected = id; this.adding = false; this.draft = null; await this.reload();
    } catch (error) { this.message = errorWords(error); }
    finally { this.busy = false; this.paint(); }
  }

  async remove(id) {
    const row = this.rows().find(row => row.id === id);
    if (!this.admin() || this.busy || !row || row.registered || row.package === "link") return;
    // Asked by the name alone (#651 step 5.4c): the commands of the aliases live on engine IDs, and the removal does not touch them.
    if (!(await appConfirm(t("engineGroupDeleteConfirm", { name: EngineGroups.label(row) }), { danger: true, confirmLabel: t("deleteAction") }))) return;
    this.busy = true; this.paint();
    try {
      await this.write("/api/engine-catalog/remove", { id });
      if (this.selected === id) { this.selected = ""; this.draft = null; }
      await this.reload();
    } catch (error) { this.message = error.message; }
    finally { this.busy = false; this.paint(); }
  }

  async move(id, to) {
    if (!this.admin() || this.busy) return;
    const ids = this.rows().map(row => row.id), at = ids.indexOf(id);
    if (at < 0 || to < 0 || to >= ids.length || at === to) return;
    ids.splice(to, 0, ids.splice(at, 1)[0]);
    this.busy = true; this.paint();
    try {
      await this.write("/api/engine-catalog/order", { order: ids });
      await this.reload(); this.message = t("engineCatalogSaved");
    } catch (error) { this.message = error.message; }
    finally { this.busy = false; this.paint(); }
  }

  // A row's arrow names the neighbour it moves past (`data-engine-to`): the engine takes that neighbour's place in the shared order, the
  // rows of the other groups and the ones a search hides between them staying where they are.
  clicked(target) {
    const by = selector => target?.closest?.(selector);
    if (by("[data-engine-select]")) { this.select(by("[data-engine-select]").dataset.engineSelect); return true; }
    if (by("[data-engine-add]") && this.admin() && !this.busy) { this.icon = new EngineIconField(); this.adding = true; this.idEdited = false; this.draft = { id: "", name: "", note: "" }; this.paint(); this.focusEditor(); return true; }
    if (by("[data-engine-cancel]")) { this.icon = new EngineIconField(); this.adding = false; this.draft = null; this.paint(); return true; }
    const remove = by("[data-engine-delete]"), params = by("[data-engine-parameters]"), move = by("[data-engine-move]");
    if (remove) { this.remove(remove.dataset.engineDelete); return true; }
    if (params) { this.parameters(params.dataset.engineParameters); return true; }
    if (move) { this.move(move.dataset.engineMove, this.rows().findIndex(row => row.id === move.dataset.engineTo)); return true; }
    return false;
  }

  // A row is dragged within its group: dropped on a row of another group it would move in the shared order and stay where it is drawn.
  bind() {
    this.doc.addEventListener("submit", event => { if (event.target?.matches?.("[data-engine-form]")) { event.preventDefault(); this.save(event.target); } });
    this.doc.addEventListener("input", event => { if (event.target?.closest?.("[data-engine-form]")) this.input(event.target); });
    this.doc.addEventListener("change", event => { if (event.target?.closest?.("[data-engine-form]")) this.icon.input(event.target); });
    this.doc.addEventListener("dragstart", event => {
      const row = event.target?.closest?.("[data-engine-row]");
      if (row && this.admin() && !this.busy) {
        this.dragged = row.dataset.engineRow; this.draggedShelf = row.dataset.engineShelf || "";
        event.dataTransfer?.setData("text/plain", this.dragged);
      }
    });
    const target = event => {
      const row = event.target?.closest?.("[data-engine-row]");
      return row && this.dragged && (row.dataset.engineShelf || "") === this.draggedShelf ? row : null;
    };
    this.doc.addEventListener("dragover", event => { if (target(event)) event.preventDefault(); });
    this.doc.addEventListener("drop", event => {
      const row = target(event);
      if (!row) return;
      event.preventDefault(); const id = this.dragged; this.dragged = "";
      this.move(id, this.rows().findIndex(engine => engine.id === row.dataset.engineRow));
    });
    this.doc.addEventListener("dragend", () => { this.dragged = ""; this.draggedShelf = ""; });
  }
}
