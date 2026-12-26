// The window of an agent's token on /system (#768): for how long it is given, and the token itself, once. The page of before offered a day from now in a field of date and time,
// and wrote the token into the page, where it stood until somebody closed it. Here it is a year unless said otherwise, and one button copies it and takes it off the screen.
import { AliasWindow } from "./alias-window.js";
import { BOARD_CLOCK } from "./board-clock.js";
import { t } from "./i18n.js";
import { InPlace } from "./in-place.js";
import { IsolatedWords } from "./isolated-words.js";
import { Reading } from "./system-reading.js";
import { Button, Pill } from "./ui-parts.js";
import { copyText, escapeHtml } from "./utils.js";

export class AgentTokenWindow {
  static DAY = 86400;

  /** For how long a token is given: days, or a date of one's own. */
  static TERMS = [["30", "sysAgentsMonth"], ["365", "sysAgentsYear"], ["own", "sysAgentsOwnDate"]];

  /** `issue(account, expiresAt)`: a token for an account as the window shows it, a promise of its text that throws when the controller refuses; `current(account)`: that account as it
   *  is now, undefined for one that is no more; `now()`: the controller's moment, seconds, for it is the controller that ends a token. */
  constructor(doc, { issue, current, now = () => BOARD_CLOCK.now() }) { Object.assign(this, { issue, current, now, win: new AliasWindow(doc), account: null, term: "365", date: "", token: "", said: "", busy: false }); }

  /** One token at a time: while one is asked for, its window is the next to stand. */
  open(account) {
    if (this.busy) return;
    Object.assign(this, { account, term: "365", date: this.day(this.now() + 365 * AgentTokenWindow.DAY), token: "", said: "" });
    this.stand();
  }

  stand() {
    this.win.open({ title: this.title(), body: this.body(), foot: this.foot(), cls: "sys-window", hook: "system-token", closeHook: "system-token-close", click: AliasWindow.single((target) => void this.pressed(target.closest?.("[data-token]"))),
                    change: (target) => { if (target.getAttribute?.("data-token-date") !== null) this.date = target.value; }, closed: () => { this.token = ""; } });
  }

  get replaces() { return this.account.tokenState === "active"; }

  title() { return IsolatedWords.text(this.token ? "sysAgentsTokenFor" : this.replaces ? "sysAgentsReplaceFor" : "sysAgentsIssueFor", { name: this.account.name }); }

  /** A day as a field of date holds it, by the clock of who looks. */
  day(seconds) {
    const at = new Date(seconds * 1000), two = (figure) => String(figure).padStart(2, "0");
    return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
  }

  /** Until when: the chosen number of days from now, or the end of the day of one's own; null for no day. */
  get until() {
    if (this.term !== "own") return Math.floor(this.now()) + Number(this.term) * AgentTokenWindow.DAY;
    const [year, month, day] = this.date.split("-").map(Number), at = new Date(year, month - 1, day, 23, 59, 59).getTime() / 1000;
    return Number.isFinite(at) ? at : null;
  }

  body() {
    const said = this.said ? `<p class="is-bad" role="alert" data-t="system-token-said">${escapeHtml(this.said)}</p>` : "";
    if (this.token) return `<div class="sys-field"><p>${escapeHtml(t("sysAgentsCopyNow"))}</p><code class="sys-secret" data-t="system-token-text">${escapeHtml(this.token)}</code>${said}</div>`;
    const terms = AgentTokenWindow.TERMS.map(([id, words]) => new Pill({ text: t(words), on: this.term === id, attrs: `data-token="term" data-token-id="${id}" data-t="system-token-term" data-t-id="${id}"` }).html()).join("");
    const own = this.term === "own" ? `<input type="date" data-token-date="" value="${this.date}" min="${this.day(this.now())}" aria-label="${escapeHtml(t("sysAgentsUntilWhen"))}" data-t="system-token-date">` : "";
    return `<div class="sys-field">${this.replaces ? `<p>${escapeHtml(t("sysAgentsOldStops"))}</p>` : ""}<p class="sys-soft">${escapeHtml(t("sysAgentsHowLong"))}</p><div class="sys-chips" role="group" aria-label="${escapeHtml(t("sysAgentsHowLong"))}">${terms}${own}</div>${said}</div>`;
  }

  foot() {
    const button = (act, words, kind, hook) => new Button({ kind, text: t(words), disabled: this.busy, attrs: `data-token="${act}" data-t="${hook}"` }).html();
    if (this.token) return `<div class="sys-buttons">${button("copy", "sysAgentsCopyClose", "main", "system-token-copy")}</div>`;
    return `<div class="sys-buttons">${button("issue", this.replaces ? "sysAgentsReplace" : "sysAgentsIssue", "main", "system-token-do")}${button("shut", "cancel", "plain", "system-token-shut")}</div>`;
  }

  paint() {
    if (!this.win.isOpen) return;
    this.win.find("h2").textContent = this.title();
    InPlace.write(this.win.find("[data-win-body]").firstElementChild, this.body());
    InPlace.write(this.win.find("[data-win-foot]").firstElementChild, this.foot());
  }

  async pressed(control) {
    const act = control?.getAttribute("data-token");
    if (act === "shut") this.win.close();
    else if (act === "term") { Object.assign(this, { term: control.getAttribute("data-token-id"), said: "" }); this.paint(); }
    else if (act === "issue") await this.go();
    else if (act === "copy") await this.copy();
  }

  async go() {
    const { until } = this;
    if (until === null || until <= this.now()) { this.said = t("sysAgentsLaterDay"); this.paint(); return; }
    Object.assign(this, { busy: true, said: "" });
    this.paint();
    // After a refusal the window is about the account as it is by then: another window may have given a token meanwhile, and this one would stop it.
    try { this.token = await this.issue(this.account, until); } catch (error) { Object.assign(this, { said: Reading.why(error), account: this.current(this.account) || this.account }); }
    this.busy = false;
    // The token is shown once, and the one before it has stopped: a window shut meanwhile comes back with it.
    if (this.win.isOpen) this.paint(); else this.stand();
    // The buttons were barred while it was asked for, and the browser took the keyboard off them.
    this.win.find(`[data-token="${this.token ? "copy" : "issue"}"]`)?.focus();
  }

  /** The button takes the window away only with the token in the clipboard: it is shown once, and nowhere else. */
  async copy() {
    if (await copyText(this.token)) this.win.close(); else { this.said = t("sysCopyFailed"); this.paint(); }
  }
}
