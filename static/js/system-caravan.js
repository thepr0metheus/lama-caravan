// The row «Caravan» of /system (#768): the controller itself, the agents' proxy and the folder everything is written to. Two of the page's old tabs are here: «Controller»,
// but for its disk (system-disk.js), and «Diagnostics», whose checks became the dot and the lines under it. The old single-server mode is said only while it is on.
import { Dating } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { SystemParts, SystemRow } from "./system-row.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class SystemCaravan extends SystemRow {
  get id() { return "caravan"; }
  get name() { return t("sysRowCaravan"); }

  /** What the controller says of its two programs, and what it says of its own checks. The board's picture gives the routes alone: without it the row is read all the same. */
  get readings() { return [this.page.controller, this.page.state]; }

  get info() { return this.page.controller.value; }
  get diagnostics() { return this.page.state.value.diagnostics || {}; }

  /** A program of the controller as it says it: the first is the controller, the second is the proxy, its child. */
  program(at) { return (this.info.services || [])[at] || null; }

  /** The controller's word on a check of its container; null where it makes none (a controller that is no container checks other things). */
  check(title) { return (this.diagnostics.checks || []).find((one) => one.title === title) || null; }

  facts() {
    const said = super.facts();
    if (said.unread) return said;
    return { ...said, proxyDown: this.program(1)?.active !== "active", dataShut: this.check("data dir writable")?.kind === "bad", settingsUnread: !!this.page.unreadSettings.words };
  }

  /** «Fri 2026-12-25 07:55:00», the controller's own wall clock, as the page writes a moment; "" for words that hold none. */
  static moment(said) {
    const at = /(\d{4})-(\d\d)-(\d\d) (\d\d):(\d\d)/.exec(String(said || ""));
    if (!at) return "";
    const [year, month, day, hour, minute] = at.slice(1).map(Number);
    return Dating.of(lang).short(new Date(year, month - 1, day, hour, minute));
  }

  /** How many times the proxy was started again since the controller started; null where the check does not say it. */
  static respawns(check) {
    const said = /\brespawns (\d+)/.exec(String(check?.detail || ""));
    return said ? Number(said[1]) : null;
  }

  /** What starts the controller's container anew, by the name the caravan's compose files give it (docker-compose.yml, deploy/nas/compose.yaml). */
  static RESTART = "docker restart lama-caravan";

  line(state) {
    const version = this.info.appVersion || "—", since = SystemCaravan.moment(this.program(0)?.since);
    if (state === "proxy-down") return SystemCaravan.broken("sysCaravanProxyDown", "sysCaravanProxyDownSo");
    if (state === "data-shut") return SystemCaravan.broken("sysCaravanDataClosed", "sysCaravanDataClosedSo");
    if (state === "settings-unread") return `<span>${escapeHtml(this.page.unreadSettings.words)}</span>`;
    return `<span>${since ? IsolatedWords.html("sysCaravanWorks", { since, version }) : IsolatedWords.html("sysCaravanVersionOnly", { version })}</span>`;
  }

  static broken(what, so) { return `<span><b class="is-bad">${escapeHtml(t(what))}</b>, ${escapeHtml(t(so))}</span>`; }

  body(state) {
    return SystemParts.facts([
      [t("sysCaravanVersion"), this.version(), "version"],
      [t("sysCaravanController"), SystemCaravan.running(this.program(0)), "controller"],
      [t("sysCaravanProxy"), this.proxy(state), "proxy"],
      [t("sysCaravanData"), this.folder(), "data"],
    ]) + this.legacy();
  }

  /** The version and what it was built from: an image's commit, or a checkout's branch with what is not committed in it. */
  version() {
    const git = this.info.projectGit || {}, version = escapeHtml(this.info.appVersion || "—");
    if (git.baked) return git.head ? SystemParts.filled("sysCaravanBuild", { version, commit: SystemParts.code(git.head) }) : version;
    if (!git.branch) return version;
    const dirty = Number(git.dirtyCount) > 0 ? ` <span class="is-todo">${escapeHtml(t("sysCaravanDirty", { n: Number(git.dirtyCount) }))}</span>` : "";
    return SystemParts.filled("sysCaravanBranch", { version, branch: SystemParts.code(git.branch), commit: SystemParts.code(git.head || "—") }) + dirty;
  }

  static running(program) {
    const since = SystemCaravan.moment(program?.since);
    return since ? IsolatedWords.html("sysCaravanSince", { since }) : escapeHtml(t("sysCaravanRuns"));
  }

  proxy(state) {
    if (state === "proxy-down") return `<b class="is-bad">${escapeHtml(t("sysDotBad"))}</b><p>${SystemParts.filled("sysCaravanProxyFix", { command: SystemParts.code(SystemCaravan.RESTART) })}</p>`;
    const routes = this.page.topology.known ? this.page.topology.value.proxies : null, again = SystemCaravan.respawns(this.check("proxy child"));
    const words = [SystemCaravan.running(this.program(1)), Array.isArray(routes) ? escapeHtml(t("sysCaravanRoutes", { n: routes.length })) : ""].filter(Boolean).join(", ");
    return words + (again === null ? "" : `<p class="sys-soft">${escapeHtml(again ? t("sysCaravanRespawns", { n: again }) : t("sysCaravanNoRespawns"))}</p>`);
  }

  folder() {
    const check = this.check("data dir writable");
    if (!check) return "";
    const path = SystemParts.code(/^data dir (.+)$/.exec(this.check("container mode")?.detail || "")?.[1] || "—");
    if (check.kind !== "bad") return SystemParts.filled("sysCaravanDataOpen", { path });
    return `<b class="is-bad">${SystemParts.filled("sysCaravanDataShut", { path })}</b><p>${escapeHtml(t("sysCaravanDataFix"))}</p>`;
  }

  /** The mode of before, one server with no scout: while it is on, its checks as the controller words them, and the button that repairs it. */
  legacy() {
    if (!this.diagnostics.legacyActive) return "";
    const service = this.page.state.value.paths?.service || "llamacpp-current.service";
    const checks = (this.diagnostics.checks || []).map((one) => `<li><b>${escapeHtml(one.title || "")}</b><span class="${one.kind === "bad" ? "is-bad" : "sys-soft"}">${escapeHtml(one.detail || "")}</span></li>`).join("");
    const repair = this.page.admin() ? `<div class="sys-buttons">${new Button({ text: t("repairUserService"), title: t("repairUserServiceHelp"), attrs: 'data-sys-act="repair" data-t="system-repair-service"' }).html()}</div>` : "";
    return `<div class="sys-part" data-t="system-legacy"><h3>${escapeHtml(t("sysCaravanLegacy"))}</h3><p>${SystemParts.filled("sysCaravanLegacyOn", { service: SystemParts.code(service) })}</p><ul class="sys-list is-plain">${checks}</ul>${repair}</div>`;
  }

  pressed(act) { if (act === "repair") void this.repair(); }

  async repair() {
    if (!(await this.page.ask(t("repairUserServiceText"), { title: t("repairUserServiceTitle"), confirmLabel: t("repairUserService") }))) return;
    try {
      await this.page.call("/api/repair/user-service", { method: "POST", body: {} });
      this.page.say(t("repairComplete"));
    } catch (error) { this.refuse(error); }
    await this.page.state.again();
    this.page.paint();
  }
}
