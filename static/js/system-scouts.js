// The row «Scouts» of /system (#768): the machines as the controller hears them, and the one token it knows its scouts by. A scout is Caravan's program on every machine: a
// machine that stopped answering is seen here first, with what it takes away — its assemblies.
import { BOARD_CLOCK } from "./board-clock.js";
import { Dating } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { ScoutRelease } from "./scout-release.js";
import { SystemAges } from "./system-ages.js";
import { SystemParts, SystemRow } from "./system-row.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class SystemScouts extends SystemRow {
  constructor(page) {
    super(page);
    this.token = "";   // the scouts' token while a person has it shown: it is asked for by a press, and gone with the next one
  }

  get id() { return "scouts"; }
  get name() { return t("sysRowScouts"); }
  get readings() { return [this.page.topology]; }

  /** The token is shown by a press for it, and not by the row being opened again. */
  opened() { this.token = ""; }

  /** The machines with a scout, as the board's picture has them. */
  get machines() { return (this.page.topology.value?.nodes || []).filter((one) => one.role === "host"); }

  /** What a machine is to the controller now: it answers, it has been silent, or nothing was heard since the controller started. */
  static standing(machine) { return machine.waiting ? "waiting" : machine.online ? "online" : "silent"; }

  /** Whether the machine's scout is older than the one the controller carries. A scout that names no version is of before 2.0. What the release says is read apart, and a
   *  release that was not read makes no scout old. */
  old(machine) {
    if (SystemScouts.standing(machine) !== "online") return false;
    if (!String(machine.scoutVersion || "").trim()) return true;
    const said = this.page.releases.known ? this.page.releases.value[machine.id] : null;
    return !!said && ScoutRelease.offer(said).kind === "new";
  }

  in(standing) { return this.machines.filter((one) => SystemScouts.standing(one) === standing); }

  facts() {
    const said = super.facts();
    if (said.unread) return said;
    return { ...said, settingsUnread: !this.machines.length && !!this.page.unreadSettings.machines, machines: this.machines.length, silent: this.in("silent").length, waiting: this.in("waiting").length, old: this.machines.filter((one) => this.old(one)).length };
  }

  static names(machines) { return machines.map((one) => one.name || one.id); }

  line(state) {
    if (state === "settings-unread") return `<span>${escapeHtml(this.page.unreadSettings.machines)}</span>`;
    if (state === "no-machines") return `<span>${escapeHtml(t("sysScoutsNone"))}</span>`;
    if (state === "silent") return this.silence();
    const online = this.in("online"), versions = [...new Set(online.map((one) => String(one.scoutVersion || "").trim()).filter(Boolean))];
    const parts = [escapeHtml(t("sysScoutsConnected", { online: online.length, n: this.machines.length }))];
    if (state === "old") parts.push(`<span class="is-todo">${IsolatedWords.html("sysScoutsOld", { hosts: SystemScouts.names(this.machines.filter((one) => this.old(one))) })}</span>`);
    else if (state === "waiting") parts.push(IsolatedWords.html("sysScoutsWaiting", { hosts: SystemScouts.names(this.in("waiting")) }));
    else if (versions.length) parts.push(IsolatedWords.html("sysScoutsVersions", { versions: versions.length > 1 ? versions : versions[0] }, { n: versions.length }));
    return `<span>${parts.join(" · ")}</span>`;
  }

  /** The machines that stopped answering: one by its name and for how long, several by their names. */
  silence() {
    const silent = this.in("silent"), [first] = silent;
    const span = SystemAges.span(BOARD_CLOCK.since(first.lastSeen));
    const words = silent.length > 1 ? IsolatedWords.html("sysScoutsSilentMany", { hosts: SystemScouts.names(silent) })
      : span ? IsolatedWords.html("sysScoutsSilentFor", { host: first.name || first.id, span }) : IsolatedWords.html("sysScoutsSilent", { host: first.name || first.id });
    return `<span><b class="is-bad">${words}</b>, ${escapeHtml(t("sysScoutsSilentSo"))}</span>`;
  }

  body(state) {
    const rows = this.machines.map((one) => this.machine(one)).join(""), why = state === "settings-unread" ? `<p>${escapeHtml(this.page.unreadSettings.main)}</p>` : "";
    return `${why}${rows ? `<ul class="sys-list" data-t="system-machines">${rows}</ul>` : ""}${this.tokenPart()}`;
  }

  machine(machine) {
    const standing = SystemScouts.standing(machine), old = this.old(machine), version = String(machine.scoutVersion || "").trim();
    const dot = { silent: "bad", waiting: "none", online: old ? "todo" : "good" }[standing];
    const said = [escapeHtml(SystemScouts.platform(machine.platform)),
                  version ? IsolatedWords.html("sysScoutVersion", { version }) : standing === "waiting" ? "" : escapeHtml(t("sysScoutNoVersion")),
                  this.heard(machine, standing)].filter(Boolean).join(" · ");
    return `<li data-t="system-machine" data-t-id="${escapeHtml(machine.id)}" data-t-state="${dot}" data-in-place="machine:${escapeHtml(machine.id)}">${SystemParts.dot(dot)}<b class="sys-who"><bdi>${escapeHtml(machine.name || machine.id)}</bdi></b>`
      + `<span class="sys-soft">${said}</span>${old ? `<p class="sys-under">${escapeHtml(t("sysScoutOldHow", { item: t("machineMenuScoutUpdate") }))}</p>` : ""}</li>`;
  }

  /** The system of a machine by its everyday name; a word this page has no name for is said as the scout said it. */
  static PLATFORMS = { linux: "Linux", darwin: "macOS" };
  static platform(word) { return SystemScouts.PLATFORMS[word] || String(word || ""); }

  heard(machine, standing) {
    if (standing === "online") return escapeHtml(t("sysScoutOnline"));
    if (standing === "waiting") return escapeHtml(t("sysScoutWaits"));
    const at = Number(machine.lastSeen) > 0 ? Dating.of(lang).short(machine.lastSeen) : "";
    return at ? IsolatedWords.html("sysScoutLast", { at }) : escapeHtml(t("sysScoutNever"));
  }

  /** The token, for who may change things: shown by a press, put out of sight by the next. */
  tokenPart() {
    if (!this.page.admin()) return "";
    const shown = this.token ? `<code class="sys-secret" data-t="system-scout-token">${escapeHtml(this.token)}</code>` : "";
    const buttons = [new Button({ text: this.token ? t("sysScoutTokenHide") : t("sysScoutTokenShow"), attrs: 'data-sys-act="token" data-t="system-scout-token-show"' }),
                     new Button({ text: t("sysScoutTokenSwap"), attrs: 'data-sys-act="token-swap" data-t="system-scout-token-swap"' })];
    return `<div class="sys-part"><h3>${escapeHtml(t("sysScoutToken"))}</h3>${SystemParts.soft(t("sysScoutTokenAbout"))}${shown}<div class="sys-buttons">${buttons.map((one) => one.html()).join("")}</div></div>`;
  }

  pressed(act) {
    if (act === "token" && this.token) { this.token = ""; this.page.paint(); } else if (act === "token") void this.fetchToken({});
    else if (act === "token-swap") void this.swap();
  }

  async fetchToken(body) {
    try {
      this.token = (await this.page.call("/api/auth/fleet-token", { method: "POST", body })).fleetToken || "";
      this.page.paint();
      return true;
    } catch (error) { this.refuse(error); return false; }
  }

  async swap() {
    const options = { title: t("sysScoutTokenSwapTitle"), confirmLabel: t("sysScoutTokenSwapDo") };
    const n = this.machines.length;
    if (!(await this.page.ask(n ? t("sysScoutTokenSwapText", { n }) : t("sysScoutTokenSwapNone"), options))) return;
    if (await this.fetchToken({ regenerate: true })) this.page.say(t("sysScoutTokenSwapped"));
  }
}
