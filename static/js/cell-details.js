import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";
import { CellNote } from "./cell-note.js";
import { SettingsBar } from "./settings-bar.js";

/** What the machine page's launch block says of a saved assembly (issue #104, the owner's form 2 «Путь сбоку»): what is to be known of it now
 *  (`overview`: its figures, what went wrong, its warnings, who has its slots — launch-cell-stage.js puts each in its place), the two panels of its
 *  Power node — its log and its chat with the ways to talk —, the table of its settings with their foot, and the ⋯ at the
 *  foot of its path with what is done to it now and then. The board's builder (topology-nodes.js) makes one per cell from the
 *  facts the cell's card has, so the block and the card never say two things; the stage (launch-cell-stage.js) draws a panel a node. Until
 *  issue #104 these panels were the tabs of a window under the block, with a strip of their own; there is no window and no strip now — the
 *  path is the one navigation. */
export class CellDetails {
  /** The panels the Power node's card has by turns, by id. */
  static PANELS = ["talk", "log"];
  static HOOKS = {
    panel: "cell-details-panel", more: "cell-details-more", menu: "cell-details-menu", item: "cell-details-item", button: "cell-details-button",
  };

  /** `settings()` and `foot()`: the Settings node's room and the bar under it (cell-settings.js), made at every drawing of that node. A machine has a hundred
   *  assemblies, and one is looked at; and the live patch draws that one again with the details of the last whole drawing, while a person changes it. */
  constructor({ key, name, address = "", via = "", runner = "", menu = {}, overview = {}, settings = () => "", log = [], logTail = "", talk = "",
                chat = "", foot = () => "", footSlot = false, running = false } = {}) {
    Object.assign(this, { key: String(key || ""), name: String(name || ""), address, via, runner: String(runner || ""), menu, overview,
      settings, log, logTail, talk, chat, foot, footSlot, running });
  }

  /** What the assembly is called: the board's name for the cell, or its id when the board gives none — never a port, which a
   *  cell has only while it runs. */
  get title() {
    return this.name || this.key;
  }

  /** Whether there is a way to talk to it: a chat, or a runner that talks by voice, live or on a page of its own. The Talk tab says so in
   *  words when there is none, never as an empty panel. */
  get talkable() {
    return !!(this.talk || this.chat);
  }

  /** The name the block of assembly `key` carries in `doc` (its path's title), "" when the block does not show it: what a question about the
   *  assembly asked outside the block names it by (cell-settings.js), as the block does. */
  static titleIn(doc, key) {
    const k = globalThis.CSS?.escape ? globalThis.CSS.escape(String(key)) : String(key).replace(/["\\]/g, "\\$&");
    const name = doc?.querySelector?.(`[data-t="machine-build"][data-t-state="cell"][data-t-id="${k}"] .cell-details-name`);
    return String(name?.textContent || "").trim();
  }

  /** The ⋯ at the foot of the path and its menu: what is done to an assembly now and then — its autostart, its address, its command, its
   *  note, its removal. An item that may not be pressed now stays, shut, with the reason as its tip: a menu whose items come and go is learnt
   *  twice. No item moves it to another port: it has one only while it runs, the one its scout leased for that run. The command and the details
   *  are the Settings node's, which the item shows (`data-build-step`, machine-build.js) with both unfolded (cell-settings.js). */
  moreHtml() {
    const k = escapeHtml(this.key);
    const item = (id, attrs, words, { cls = "", tip = "", extra = "", role = 'role="menuitem"' } = {}) =>
      `<button type="button" ${role} class="cwm-item${cls}" ${attrs || "disabled"} data-t="${CellDetails.HOOKS.item}" data-t-id="${k}:${id}"`
        + `${tip ? ` title="${escapeHtml(tip)}"` : ""}>${id === "note" ? CaravanIcon.html("edit") + " " : ""}${escapeHtml(words)}${extra}</button>`;
    const boot = this.menu.boot || {};
    const on = !!(boot.supported && boot.on);
    const knob = `<span class="cwm-switch${on ? " on" : ""}" aria-hidden="true"><span></span></span>`;
    const items = [
      item("boot", String(boot.attrs || ""), t("cwAutostart"),
        { cls: " cwm-check", tip: boot.title || "", extra: knob, role: `role="menuitemcheckbox" aria-checked="${on}"` }),
      this.address ? item("copy", `data-cell-window-copy="${escapeHtml(this.address)}"`, t("cwCopyAddress")) : "",
      item("detail", 'data-build-step="params" data-cell-details-command', t("cwDetails")),
      item("note", CellNote.attrs(this.key, this.title), t("pathNoteMenu")),
      `<div class="cwm-sep" role="separator"></div>`,
      item("delete", String(this.menu.del || ""), t("cwDelete"), { cls: " cwm-danger", tip: this.menu.delTitle || "" }),
    ];
    return `<button type="button" class="launch-path-tool" data-cell-window-more="${k}" data-machine-own aria-haspopup="menu" aria-expanded="false"`
      + ` data-t="${CellDetails.HOOKS.more}" data-t-id="${k}" aria-label="${escapeHtml(t("cwMore"))}" title="${escapeHtml(t("cwMore"))}">${CaravanIcon.html("more")}</button>`
      + `<div class="cwh-menu" role="menu" aria-label="${escapeHtml(t("cwMore"))}" hidden data-machine-own data-t="${CellDetails.HOOKS.menu}"`
      + ` data-t-id="${k}">${items.join("")}</div>`;
  }

  /** One panel of the Power node's card under its hook: the log or the talk. A panel nobody named is none. */
  panel(id) {
    const draw = { log: () => this.logHtml(), talk: () => this.talkHtml() }[id];
    if (!draw) return "";
    return `<div class="cw-panel cw-panel-${id}" data-cell-window-panel="${id}" data-t="${CellDetails.HOOKS.panel}"`
      + ` data-t-id="${escapeHtml(this.key)}:${id}">${draw()}</div>`;
  }

  /** A button of a panel that carries one of the card's actions; none when the action may not be pressed now. */
  button(id, attrs, words, cls = "") {
    return attrs ? `<button type="button" class="cw-btn${cls}" ${attrs} data-t="${CellDetails.HOOKS.button}"`
      + ` data-t-id="${escapeHtml(this.key)}:${id}">${escapeHtml(words)}</button>` : "";
  }

  /** What is not applied of the settings edited in the Settings node. Its slot stands while the settings may be edited there (the board
   *  patches it as the fields change), empty while nothing is pending; it takes the keyboard of a button that is gone from it (held-control.js). */
  footHtml() {
    if (!this.footSlot) return "";
    return SettingsBar.placeHtml(`data-cell-window-foot="${escapeHtml(this.key)}" data-running="${this.running ? "1" : ""}"`, this.foot());
  }

  /** The Log tab: what the cell reported going wrong, then the server's own log under it (the builder's, from cell-log.js). */
  logHtml() {
    const events = !this.log.length ? `<p class="cw-empty">${escapeHtml(t("cwLogEmpty"))}</p>`
      : `<div class="cw-log">${this.log.map((e) => `<div class="cw-ev ${e.tone === "bad" ? "bad" : "info"}">`
        + `<strong class="cw-ev-title">${escapeHtml(e.title)}</strong>${e.detail ? `<span class="cw-ev-detail">${escapeHtml(e.detail)}</span>` : ""}`
        + `${e.hint ? `<span class="cw-ev-detail">${escapeHtml(e.hint)}</span>` : ""}`
        + `${e.raw ? `<pre class="cw-ev-raw">${escapeHtml(e.raw)}</pre>` : ""}</div>`).join("")}</div>`;
    return `${events}${this.logTail}`;
  }

  /** The text chat first, when the cell has one; then the ways to talk by voice, live or on its own page, when the runner has them. */
  talkHtml() {
    const ways = this.talk ? `<p class="cw-lead">${escapeHtml(t("cwTalkLead"))}</p><div class="cw-buttons cw-talk">${this.talk}</div>` : "";
    return `${this.chat}${this.chat && ways ? `<div class="cw-talk-ways">${ways}</div>` : ways}`;
  }
}
