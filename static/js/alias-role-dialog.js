// The window «Pass the role on» (#649): a system role belongs to one alias at a time, and it moves only by this window — it shows what the
// move touches (how many assemblies and launch sets hold a value of the alias), and the person chooses to carry the values over or only the
// role. The same window gives a free role its first alias, and clears a role (to nobody). The window asks the controller before it moves
// (POST /api/aliases/role/preview) and writes after (POST /api/aliases/role); it decides no rule of the role itself.
import { AliasCatalog } from "./alias-catalog.js";
import { AliasRefusal, ReadingRefusal } from "./alias-refusal.js";
import { Button } from "./ui-parts.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class AliasRoleDialog {
  /** `win`: an AliasWindow, `write(path, body)`: the page's POST, `done(id)`: after the move (the page reads again and shows alias `id`). */
  constructor({ win, write, done }) { Object.assign(this, { win, write, done }); this.reset(); }

  reset() { this.role = ""; this.catalog = null; this.to = ""; this.preview = null; this.refusal = ""; this.busy = false; }

  /** Open for `role` (an id of the 34). `to` pre-chooses the alias that takes it ("" none chosen yet, "-" nobody). */
  open({ role, catalog, to = "" }) {
    this.reset(); this.role = role; this.catalog = catalog; this.to = to;
    this.win.open({ title: t("paramsRoleWindowTitle", { role: AliasCatalog.roleName(role) }), hook: "alias-role-window", closeHook: "alias-role-window-close", cls: "alias-role-window",
      body: this.bodyHtml(), foot: this.footHtml(),
      click: (target) => this.clicked(target), change: (target) => this.changed(target), closed: () => this.reset() });
    if (this.to) this.ask();
  }

  /** The numbers of an answer of the controller, which lists the names (`["c22001 (Qwen Coder)"]`) of the assemblies and launch sets. */
  static counts(p) {
    const n = (list) => (Array.isArray(list) ? list.length : 0);
    return { valuedAssemblies: n(p.valuedAssemblies), valuedLaunchSets: n(p.valuedLaunchSets), conflictAssemblies: n(p.conflictAssemblies), conflictLaunchSets: n(p.conflictLaunchSets) };
  }

  get holder() { return this.catalog.holder(this.role); }

  bodyHtml() {
    const holder = this.holder;
    const who = holder ? t("paramsRoleHeldBy", { name: holder.name }) : t("paramsRoleHeldByNone");
    const others = this.catalog.aliases.filter((alias) => alias.id !== holder?.id)
      .map((alias) => `<option value="${escapeHtml(alias.id)}"${alias.id === this.to ? " selected" : ""}>${escapeHtml(alias.name)}${alias.role ? ` · ${escapeHtml(AliasCatalog.roleName(alias.role))}` : ""}</option>`).join("");
    const nobody = holder ? `<option value="-"${this.to === "-" ? " selected" : ""}>${escapeHtml(t("paramsRoleToNobody"))}</option>` : "";
    return `<p data-t="alias-role-now">${escapeHtml(who)}</p><p class="alias-hint">${escapeHtml(AliasCatalog.roleDoes(this.role))}</p>`
      + `<label><span>${escapeHtml(t("paramsRoleTo"))}</span><select data-alias-role-to="" data-t="alias-role-to"><option value=""${this.to ? "" : " selected"}>${escapeHtml(t("paramsRoleToPick"))}</option>${nobody}${others}</select></label>`
      + `<div data-alias-role-preview="" data-t="alias-role-preview">${this.previewHtml()}</div>`;
  }

  /** What the move touches, in the controller's numbers; or why it cannot be. */
  previewHtml() {
    const p = this.preview;
    if (this.refusal) return this.refusal;
    if (!this.to) return "";
    if (!p) return `<p class="alias-hint">${escapeHtml(t("paramsRoleAsking"))}</p>`;
    const n = AliasRoleDialog.counts(p);
    const lines = [t("paramsRoleCounts", { assemblies: n.valuedAssemblies, sets: n.valuedLaunchSets })];
    if (n.conflictAssemblies || n.conflictLaunchSets) {
      lines.push(t("paramsRoleConflicts", { assemblies: n.conflictAssemblies, sets: n.conflictLaunchSets }));
      lines.push(t("paramsRoleConflictWhere", { where: [...p.conflictAssemblies, ...p.conflictLaunchSets].join(", ") }));
    }
    if (!p.templateOk) lines.push(t("paramsRoleTemplateNo"));
    return `<ul class="alias-notes" data-t="alias-role-counts">${lines.map((line) => `<li>${escapeHtml(line)}</li>`).join("")}</ul>`;
  }

  /** The foot: «Move the values» (only when the controller says they fit), «Only the role», «Cancel». */
  footHtml() {
    // «Only the role» waits for the controller's word that the alias fits the role; a clash of values stops only «Move the values»
    // (the controller looks at the values only when they move).
    const p = this.preview, ready = !!this.to && !this.busy && (this.to === "-" || (p && p.templateOk));
    const n = p ? AliasRoleDialog.counts(p) : null;
    const carry = !!(this.to && this.to !== "-" && this.holder && n && n.valuedAssemblies + n.valuedLaunchSets > 0);
    const values = new Button({ kind: "main", text: t("paramsRoleMoveValues"), disabled: !(ready && carry && p.error == null), attrs: 'data-alias-role-go="values" data-t="alias-role-go-values"' }).html();
    const only = new Button({ kind: carry ? "plain" : "main", text: t("paramsRoleOnly"), disabled: !ready, attrs: 'data-alias-role-go="role" data-t="alias-role-go-role"' }).html();
    return `${new Button({ kind: "quiet", text: t("cancel"), attrs: "data-win-close" }).html()}${only}${this.to === "-" ? "" : values}`;
  }

  repaint() { this.win.paint({ body: this.bodyHtml(), foot: this.footHtml() }); }

  changed(target) {
    if (!target.matches("[data-alias-role-to]")) return;
    this.to = target.value; this.preview = null; this.refusal = "";
    this.repaint();
    if (this.to && this.to !== "-") this.ask();
  }

  async ask() {
    const asked = this.to;
    try {
      const answer = await this.write("/api/aliases/role/preview", { role: this.role, to: asked === "-" ? null : asked });
      if (this.to !== asked) return;
      this.preview = answer;
    } catch (error) { if (this.to !== asked) return; this.refusal = new ReadingRefusal(error).html(); }
    this.repaint();
  }

  clicked(target) {
    const go = target.closest("[data-alias-role-go]");
    if (go && !go.disabled) return this.move(go.dataset.aliasRoleGo === "values");
    return null;
  }

  async move(moveValues) {
    this.busy = true; this.repaint();
    const to = this.to === "-" ? null : this.to;
    try {
      await this.write("/api/aliases/role", { role: this.role, to, moveValues });
      this.win.close();
      await this.done(to);
    } catch (error) { this.busy = false; this.refusal = new AliasRefusal(error).html(); this.repaint(); }
  }
}
