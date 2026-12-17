import { CaravanIcon } from "./caravan-icons.js";
// The window behind «＋» of the engine tabs (#649): which engine ID the alias gets a command for, and from which command to start it —
// an empty one, or the same words as another tab of the alias (one command usually fits a few engines). The window only chooses; the
// editor puts the new tab in the draft. An engine ID the alias already has is not offered twice.
import { AliasCommandText } from "./alias-command-text.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { Button } from "./ui-parts.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class AliasEngineWindow {
  /** `win`: an AliasWindow, `pick(number, from)`: what the editor does with the choice (`from` "" for an empty command). */
  constructor({ win, pick }) { Object.assign(this, { win, pick }); this.number = ""; this.from = ""; }

  /** `editor`: the AliasEditor whose draft gets the tab. */
  open(editor) {
    this.editor = editor; this.number = ""; this.from = "";
    this.win.open({ title: t("paramsTabWindowTitle", { name: editor.draft.name.trim() || t("paramsNewAliasName") }), hook: "alias-engine-window", closeHook: "alias-engine-window-close", cls: "alias-engine-window",
      body: this.bodyHtml(), foot: this.footHtml(),
      click: (target) => this.clicked(target), change: (target) => this.changed(target) });
  }

  get free() { return this.editor.catalog.engineIds.filter((row) => !this.editor.draft.tabs.includes(row.number)); }

  bodyHtml() {
    const free = this.free, all = this.editor.catalog.engineIds;
    if (!free.length) return `<p data-t="alias-engine-none">${escapeHtml(t("paramsTabNoFree"))} <a href="/engines#engine-ids">${CaravanIcon.html("external")} ${escapeHtml(t("paramsReassignLink"))}</a></p>`;
    const slots = all.map((row) => {   // the IDs the alias has a tab for are listed too, off, so the list is the block of the engine IDs
      const words = this.editor.engineWords(row), added = !free.includes(row);
      return `<button type="button" class="alias-slot" aria-pressed="${row.number === this.number}"${added ? ` disabled data-t-state="added"` : ` data-alias-slot="${escapeHtml(row.number)}"`} data-t="alias-slot">`
        + `<span class="rn">${new EngineIdLabel(row).html()}</span><span>${escapeHtml(words.name)} ${escapeHtml(words.version)}</span>${added ? `<small>${escapeHtml(t("paramsTabAdded"))}</small>` : "<span></span>"}</button>`;
    }).join("");
    const d = this.editor.draft;
    const from = this.editor.tabs.filter((number) => AliasCommandText.store(d.type, d.typed[number] || {})).map((number) => {
      const row = this.editor.catalog.engineId(number), words = row ? this.editor.engineWords(row) : { name: "", version: "" };
      const line = d.type === "boolean" ? AliasCommandText.join(AliasCommandText.split(d.typed[number].on || "")) : d.typed[number].line || "";
      return `<option value="${escapeHtml(number)}"${number === this.from ? " selected" : ""}>${escapeHtml(t("paramsTabFrom", { id: row ? new EngineIdLabel(row).text : number, engine: words.name, version: words.version, line }))}</option>`;
    }).join("");
    return `<div class="alias-slots" data-t="alias-slots">${slots}</div>`
      + `<label><span>${escapeHtml(t("paramsTabStart"))}</span><select data-alias-from="" data-t="alias-engine-from"><option value=""${this.from ? "" : " selected"}>${escapeHtml(t("paramsTabEmpty"))}</option>${from}</select></label>`;
  }

  footHtml() {
    const row = this.editor.catalog.engineId(this.number);
    const add = new Button({ kind: "main", text: row ? t("paramsTabAddThis", { id: new EngineIdLabel(row).text }) : t("paramsTabAddPick"), disabled: !row, attrs: 'data-alias-slot-add="" data-t="alias-engine-add"' }).html();
    return `${new Button({ kind: "quiet", text: t("cancel"), attrs: "data-win-close" }).html()}${add}`;
  }

  repaint() { this.win.paint({ body: this.bodyHtml(), foot: this.footHtml() }); }

  clicked(target) {
    const slot = target.closest("[data-alias-slot]");
    if (slot) { this.number = slot.dataset.aliasSlot; return this.repaint(); }
    if (target.closest("[data-alias-slot-add]") && this.number) {
      const { number, from } = this;
      this.win.close();
      return this.pick(number, from);
    }
    return null;
  }

  changed(target) {
    if (target.matches("[data-alias-from]")) { this.from = target.value; this.repaint(); }
  }
}
