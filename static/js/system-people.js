// The row «People and sign-ins» of /system (#768): who may open the caravan, and where each of them is signed in. A sign-in of before was a name, an address and a moment, five
// of them and «+3»; here each says its device, when it was made and last used, which one is this very browser, and the ones nobody came by for a week stand apart with one
// button for them all. How long is old, and what a device is called, the controller says (`old`, `device`): the page guesses neither.
import { AccountRules } from "./account-rules.js";
import { BOARD_CLOCK } from "./board-clock.js";
import { Dating } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { PasswordWindow } from "./password-window.js";
import { Reading } from "./system-reading.js";
import { SystemParts, SystemRow } from "./system-row.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class SystemPeople extends SystemRow {
  /** A sign-in seen within this is open now: an open page asks the controller all the time, one in a hidden tab once a minute. Seconds. */
  static LIVE = 300;

  static ROLES = { admin: "sysPeopleAdmin", viewer: "sysPeopleViewer" };

  static HEIRS = { "add-shut": "system-person-add", person: "system-person-add", delete: "system-person-add", close: "system-people-close-others", "close-old": "system-people-close-others" };

  constructor(page) {
    super(page);
    this.overview = new Reading(() => page.call("/api/auth/overview"));
    this.adding = null;   // the open form of a new person: `said`, why it was not sent
    this.password = new PasswordWindow(page.doc, { send: (name, password) => this.change({ action: "set-password", username: name, password }), done: (name) => page.say(IsolatedWords.text("sysPeoplePassDone", { name })) });
  }

  get id() { return "people"; }
  get name() { return t("sysRowPeople"); }
  get readings() { return [this.overview]; }
  get begun() { return !!this.adding; }

  async read() { await this.overview.again(); this.page.paint(); }

  facts() { const said = super.facts(); return { ...said, accounts: !said.unread && this.overview.value.enabled }; }

  // ── what stands of the people and their sign-ins
  get people() { return this.overview.value.users || []; }
  get entries() { return this.overview.value.sessions || []; }
  get old() { return this.entries.filter((one) => one.old && !one.current); }
  get others() { return this.entries.filter((one) => !one.current); }

  /** The sign-ins somebody came by in the last week, this browser's own first. */
  get now() { const old = new Set(this.old); return this.entries.filter((one) => !old.has(one)).sort((a, b) => Number(!!b.current) - Number(!!a.current)); }

  // ── the line
  line(state) {
    if (state === "no-accounts") return `<span>${escapeHtml(t("sysPeopleNone"))}</span>`;
    const n = this.old.length, entries = t("sysPeopleEntries", { n: this.entries.length });
    return `<span>${escapeHtml(t("sysPeopleCount", { n: this.people.length }))} · ${escapeHtml(n ? t("sysPeopleEntriesOld", { entries, n }) : entries)}</span>`;
  }

  action(state, open) {
    const n = state === "known" && !open && this.page.admin() ? this.old.length : 0;
    return n ? new Button({ text: t("sysPeopleCloseOld", { n }), attrs: 'data-sys-act="close-old" data-t="system-people-close-old"' }).html() : "";
  }

  // ── what the row opens
  body(state) {
    if (state === "no-accounts") return "";
    const admin = this.page.admin(), { old, others } = this;
    const list = (entries, cls = "") => `<ul class="sys-list is-entries${cls}">${entries.map((one) => this.entry(one, admin)).join("")}</ul>`;
    return `<section class="sys-part" data-in-place="people"><h3>${escapeHtml(t("sysPeopleHead"))}</h3><ul class="sys-list is-people">${this.people.map((one) => this.person(one, admin)).join("")}</ul>${admin ? this.form() : ""}</section>`
      + `<section class="sys-part" data-in-place="entries"><h3>${escapeHtml(t("sysPeopleEntriesHead"))}</h3>${list(this.now)}</section>`
      + (old.length ? `<section class="sys-part" data-in-place="old"><h3>${escapeHtml(t("sysPeopleOldHead"))}${admin ? new Button({ text: t("sysPeopleCloseAll", { n: old.length }), attrs: 'data-sys-act="close-old" data-t="system-people-close-old"' }).html() : ""}</h3>${list(old, " is-old")}</section>` : "")
      + (admin && others.length ? `<div class="sys-buttons">${new Button({ text: t("sysPeopleCloseOthers"), attrs: 'data-sys-act="close-others" data-t="system-people-close-others"' }).html()}</div>` : "")
      + (admin ? "" : SystemParts.soft(t("sysPeopleAdminOnly")));
  }

  person(one, admin) {
    const mine = one.username === this.overview.value.user, name = escapeHtml(one.username), role = one.role === "admin" ? "admin" : "viewer";
    const said = [mine ? t("sysPeopleYou") : "", t(SystemPeople.ROLES[role]), one.createdAt ? t("sysPeopleSince", { at: Dating.of(lang).dayNum(one.createdAt) }) : ""].filter(Boolean).join(" · ");
    const button = (act, words, hook) => new Button({ text: t(words), attrs: `data-sys-act="${act}" data-sys-id="${name}" data-t="${hook}" data-t-id="${name}"` }).html();
    // One's own role and account are not to be changed from here: whoever does it by a slip has nobody to undo it.
    const acts = admin ? button("password", "sysPeoplePassword", "system-person-password")
      + (mine ? "" : button("role", role === "admin" ? "sysPeopleToViewer" : "sysPeopleToAdmin", "system-person-role") + button("delete", "sysPeopleDelete", "system-person-delete")) : "";
    return `<li data-t="system-person" data-t-id="${name}" data-in-place="person:${name}"><bdi class="sys-who">${name}</bdi><span class="sys-soft">${escapeHtml(said)}</span><span class="sys-acts">${acts}</span></li>`;
  }

  /** What made a sign-in; a device the controller could not name is not guessed at. */
  static device(one) {
    if (!one.device) return t("sysPeopleNoDevice");
    return one.device.kind === "script" ? t("sysPeopleScript", { name: one.device.name }) : one.device.name;
  }

  entry(one, admin) {
    const id = escapeHtml(one.id), when = Dating.of(lang), several = this.people.length > 1, machine = this.machineAt(one.ip);
    const quiet = BOARD_CLOCK.since(one.lastSeen), live = !one.current && quiet !== null && quiet < SystemPeople.LIVE;
    const seen = one.current || live ? `<b class="is-good">${escapeHtml(t(one.current ? "sysPeopleThis" : "sysPeopleLive"))}</b>`
      : escapeHtml(one.lastSeen ? t("sysPeopleSeen", { at: when.short(one.lastSeen) }) : t("sysPeopleNotSeen"));
    const said = [several ? `<bdi>${escapeHtml(one.username)}</bdi>` : "", seen, one.createdAt ? escapeHtml(t("sysPeopleIn", { at: when.short(one.createdAt) })) : "",
      machine ? IsolatedWords.html("sysPeopleFrom", { host: machine }) : one.ip ? IsolatedWords.html("sysPeopleAddress", { ip: one.ip }) : ""].filter(Boolean);
    const close = admin && !one.current ? new Button({ kind: "icon", icon: "close", label: t("sysPeopleCloseOne"), title: t("sysPeopleCloseOne"), attrs: `data-sys-act="close" data-sys-id="${id}" data-t="system-entry-close" data-t-id="${id}"` }).html() : "";
    return `<li data-t="system-entry" data-t-id="${id}" data-in-place="entry:${id}"><span class="sys-who"${one.ua ? ` title="${escapeHtml(one.ua)}"` : ""}>${escapeHtml(SystemPeople.device(one))}</span><span class="sys-soft">${said.join(" · ")}</span><span class="sys-acts">${close}</span></li>`;
  }

  /** The machine of the fleet that stands at an address; "" while the board's picture is not known, or none does. */
  machineAt(ip) {
    const { topology } = this.page, found = ip && topology.known ? (topology.value.nodes || []).find((one) => one.role === "host" && one.ip === ip) : null;
    return found ? found.name || found.id : "";
  }

  form() {
    if (!this.adding) return `<div class="sys-buttons" data-in-place="add">${new Button({ text: t("sysPeopleAdd"), attrs: 'data-sys-act="add" data-t="system-person-add"' }).html()}</div>`;
    const field = (name, words, more) => `<input name="${name}" placeholder="${escapeHtml(t(words))}" aria-label="${escapeHtml(t(words))}" data-t="system-person-new-${name}" ${more}>`;
    return `<form class="sys-add" data-sys-form="person" data-in-place="form" data-t="system-person-form" novalidate>${field("name", "sysPeopleName", `maxlength="${AccountRules.NAME}" autocomplete="off"`)}${field("password", "sysPeoplePass", 'type="password" autocomplete="new-password"')}`
      + `<select name="role" aria-label="${escapeHtml(t("sysPeopleRole"))}" data-t="system-person-new-role"><option value="viewer">${escapeHtml(t("sysPeopleViewer"))}</option><option value="admin">${escapeHtml(t("sysPeopleAdmin"))}</option></select>`
      + `${new Button({ kind: "main", text: t("sysPeopleAddDo"), submit: true, attrs: 'data-t="system-person-add-do"' }).html()}${new Button({ text: t("cancel"), attrs: 'data-sys-act="add-shut" data-t="system-person-add-shut"' }).html()}`
      + `${this.adding.said ? `<p class="is-bad" role="alert" data-t="system-person-said">${escapeHtml(this.adding.said)}</p>` : ""}</form>`;
  }

  // ── what a person does
  pressed(act, id) {
    if (act === "add") { this.adding = { said: "" }; this.page.paint(); this.page.doc.querySelector('[data-t="system-person-new-name"]')?.focus(); } else if (act === "add-shut") { this.adding = null; this.page.paint(); }
    else if (act === "password") this.password.open(id);
    else if (act === "role") void this.turn(id);
    else if (act === "delete") void this.remove(id);
    else if (act === "close") void this.close(id);
    else if (act === "close-old") void this.closeOld();
    else if (act === "close-others") void this.closeOthers();
  }

  /** The form of a new person, sent. What the controller would refuse is said before it is asked. */
  async sent(_form, { name, password, role }) {
    const username = name.trim(), said = AccountRules.name(username, this.people.map((one) => one.username)) || AccountRules.password(password);
    if (said) { this.adding = { said }; this.page.paint(); return; }
    try { await this.change({ action: "create", username, password, role }); } catch (error) { this.adding = { said: Reading.why(error) }; this.page.paint(); return; }
    this.adding = null;
    this.page.say(IsolatedWords.text("sysPeopleAdded", { name: username }));
    this.page.paint();
  }

  /** A change of the accounts, and the accounts read again after it. */
  async change(body) {
    await this.page.call("/api/auth/users", { method: "POST", body });
    await this.read();
  }

  async turn(name) {
    const role = this.people.find((one) => one.username === name)?.role === "admin" ? "viewer" : "admin";
    try { await this.change({ action: "set-role", username: name, role }); } catch (error) { this.refuse(error); }
  }

  async remove(name) {
    if (!(await this.page.ask(t("sysPeopleDeleteSo"), { title: IsolatedWords.text("sysPeopleDeleteTitle", { name }), confirmLabel: t("sysPeopleDeleteDo"), danger: true }))) return;
    try { await this.change({ action: "delete", username: name }); } catch (error) { this.refuse(error); }
  }

  /** Closes sign-ins and reads the list again, whatever came of it: what is drawn is what is open. The answer, or null for a refusal. */
  async shut(body) {
    let answer = null;
    // A sign-in that is not there any more is closed, by its own person or by another page: that is no refusal.
    try { answer = await this.page.call("/api/auth/sessions/revoke", { method: "POST", body }); } catch (error) { if (error.status !== 404) this.refuse(error); }
    await this.read();
    return answer;
  }

  async close(id) { await this.shut({ id }); }

  /** The old ones the page shows: one that somebody came by meanwhile the controller keeps, and the page says so. */
  async closeOld() {
    const answer = await this.shut({ old: this.old.map((one) => one.id) });
    if (!answer) return;
    this.page.say([t("sysPeopleClosed", { n: answer.revoked }), answer.kept.length ? t("sysPeopleKept", { n: answer.kept.length }) : ""].filter(Boolean).join(" "));
  }

  async closeOthers() {
    const n = this.others.length;
    if (!(await this.page.ask(t("sysPeopleCloseOthersSo", { n }), { title: t("sysPeopleCloseOthersTitle"), confirmLabel: t("sysPeopleCloseDo"), danger: true }))) return;
    const answer = await this.shut({ others: true });
    if (answer) this.page.say(t("sysPeopleClosed", { n: answer.revoked }));
  }
}
