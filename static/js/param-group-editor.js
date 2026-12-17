import { CaravanIcon } from "./caravan-icons.js";
// One group, named by the operator: this dialog adds a group or renames one. The list and its order live on the page.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class ParamGroupEditor {
  constructor({ doc, write, reload, admin }) { Object.assign(this, { doc, write, reload, admin }); this.dialog = null; this.busy = false; }

  // A group reads its literal label, or the seed's translated key until someone renames it.
  static label(group) { return group?.label || (group?.labelKey ? t(group.labelKey) : group?.id || ""); }
  static id() { return "g-" + globalThis.crypto.randomUUID(); }

  open(group = null, after = null) {
    if (!this.admin() || this.dialog?.open) return;
    this.group = group; this.after = after;
    const dialog = this.doc.createElement("dialog"); this.dialog = dialog;
    dialog.className = "launch-editor param-group-editor";
    dialog.setAttribute("data-t", "param-group-editor");
    dialog.innerHTML = `<form><header><h2>${escapeHtml(t(group ? "paramsGroupEdit" : "paramsGroupAdd"))}</h2><button type="button" data-group-cancel aria-label="${escapeHtml(t("close"))}">${CaravanIcon.html("close")}</button></header>`
      + `<label>${escapeHtml(t("paramsGroupName"))}<input name="label" value="${escapeHtml(group ? ParamGroupEditor.label(group) : "")}" maxlength="80" required data-t="param-group-name"></label>`
      + `<p class="launch-error" role="alert"></p><footer><button type="button" data-group-cancel>${escapeHtml(t("cancel"))}</button><button type="submit" data-t="param-group-save">${escapeHtml(t("save"))}</button></footer></form>`;
    this.doc.body.appendChild(dialog);
    dialog.addEventListener("submit", (event) => { event.preventDefault(); this.save(); });
    dialog.addEventListener("click", (event) => { if (event.target.closest("[data-group-cancel]") && !this.busy) this.destroy(); });
    dialog.addEventListener("cancel", (event) => { if (this.busy) event.preventDefault(); else this.destroy(); });
    dialog.showModal(); dialog.querySelector("input").focus();
  }

  async save() {
    if (this.busy) return;
    this.busy = true; this.dialog.querySelector('[type="submit"]').disabled = true;
    try {
      const label = this.dialog.querySelector('[name="label"]').value.trim();
      const id = this.group ? this.group.id : ParamGroupEditor.id();
      await this.write("/api/param-groups/put", { id, label });
      this.destroy(); await this.reload(); this.after?.(id);
    } catch (error) { if (this.dialog) this.dialog.querySelector(".launch-error").textContent = error.message; }
    finally { this.busy = false; const submit = this.dialog?.querySelector('[type="submit"]'); if (submit) submit.disabled = false; }
  }

  destroy() { this.dialog?.close(); this.dialog?.remove(); this.dialog = null; }
}
