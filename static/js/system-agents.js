// The row «Agents» of /system (#768): programs that work with the caravan by a token of their own — until when each token holds, what each may do, and what it did. The switches
// of the rights are the owner's choice («1 · Выключатели»); which rights there are, their names and their limits are of agent-rights.js and agent-places.js, the choosing is
// agent-picker.js, the journal's words are agent-journal.js. Here they are drawn, and every change goes to the controller with the revision of the account that was shown.
import { AgentJournal } from "./agent-journal.js";
import { AgentPicker } from "./agent-picker.js";
import { AgentPlaces } from "./agent-places.js";
import { AgentRights } from "./agent-rights.js";
import { AgentTokenWindow } from "./agent-token-window.js";
import { Dating } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { Reading } from "./system-reading.js";
import { SystemParts, SystemRow } from "./system-row.js";
import { Addr, Button, Pill, Switch } from "./ui-parts.js";
import { copyText, escapeHtml, isConflict } from "./utils.js";

export class SystemAgents extends SystemRow {
  /** How many lines of the journal stand at first, and how many more a press brings. */
  static LINES = 6;
  static MORE = 20;

  static GROUPS = { look: "sysAgentsLook", settings: "sysAgentsSettings", models: "sysAgentsModels", assemblies: "sysAgentsAssemblies", other: "sysAgentsOther" };

  static HEIRS = { edit: "system-right-turn", "right-save": "system-right-turn", "right-shut": "system-right-turn", "add-shut": "system-agent-add", agent: "system-agent-add",
                   revoke: "system-token-issue", give: "system-journal-seek", more: "system-journal-seek" };

  constructor(page) {
    super(page);
    this.accounts = new Reading(() => page.call("/api/auth/agents"));
    this.chosen = "";      // the agent whose rights are open
    this.adding = null;    // the open form of a new agent: `said`, why it was not sent
    this.busy = false;     // a change of an account is on its way: what would change it too waits for the answer
    this.named = null;     // the names of what the rights are limited to, and what they were made of
    this.tokenWindow = new AgentTokenWindow(page.doc, { issue: async (shown, expiresAt) => (await this.change("issue", shown, { expiresAt })).token, current: ({ id }) => this.list.find((one) => one.id === id) });
    this.fresh();
  }

  /** As an agent is opened: no right being chosen for, the whole journal from its newest line. `find`: what stands in the field of its search, `sought`: what it was asked for. */
  fresh() {
    Object.assign(this, { picker: null, tab: "all", lines: SystemAgents.LINES, find: "", sought: "" });
    this.journal = new Reading((agent, operation) => this.page.call(`/api/auth/agent-audit?${new URLSearchParams({ agentId: agent, ...(operation ? { operationId: operation } : {}) })}`));
  }

  get id() { return "agents"; }
  get name() { return t("sysRowAgents"); }
  /** Whether who looks may see the agents is asked before the agents are: a viewer is not refused, and is not told of a refusal. */
  get readings() { return this.page.admin() ? [this.accounts] : [this.page.me]; }
  get begun() { return !!(this.adding || this.picker || this.find); }

  // ── what is asked
  async read({ beat = false } = {}) {
    if (!this.page.admin()) return;
    await this.accounts.again();
    await this.heard(beat);
  }

  /** The accounts were read: the row is drawn by them, and the journal of the agent that stands open is asked for after them. */
  async heard(beat = false) {
    this.keep();
    this.page.paint();
    if (this.page.open.has(this.id) && this.journal.due(beat)) await this.readJournal();
  }

  /** The agent that stands open stays so whatever else comes into the list. One that is no more leaves its place to the first, and nothing of it goes over to that one: neither
   *  its journal nor the right that was being chosen for it. */
  keep() {
    if (!this.accounts.known || this.list.some((one) => one.id === this.chosen)) return;
    this.chosen = this.list[0]?.id || "";
    this.fresh();
  }

  async readJournal() {
    const { account, journal } = this;
    if (!account) return;
    await journal.again(account.id, this.sought);
    if (journal === this.journal) this.page.paint();
  }

  /** The row was opened: its journal is asked for then, and not before anybody looks. */
  opened() { void this.readJournal(); }

  facts() {
    const said = super.facts(), list = said.unread ? [] : this.list;
    return { ...said, viewer: !said.unread && !this.page.admin(), agents: list.length, expired: list.some((one) => one.tokenState === "expired") };
  }

  get list() { return this.accounts.value?.accounts || []; }
  get account() { return this.list.find((one) => one.id === this.chosen) || null; }

  /** What a right is limited to, by its names, as they were read last: a refusal since takes none of them out of an open choosing, and is said there. Made once for what was read: a
   *  choosing asks for it at every letter typed. While the main file of the settings does not read, the controller gives its machines and assemblies as empty lists: they are not
   *  known then, and a thing stands by its ID instead of being called gone (#768). Whether it reads, the list of the models' files says: while that one is not read, nothing is gone. */
  get places() {
    const { state, topology, files, unreadSettings: { main } } = this.page, { resources } = this.accounts.value;
    const read = { resources: main ? null : resources, nodes: main || !topology.value ? null : topology.value.nodes || [], library: state.value, unread: state.known ? "" : state.words, sure: files.known && !main };
    if (!this.named || Object.entries(read).some(([what, one]) => this.named.read[what] !== one)) this.named = { read, places: new AgentPlaces(read) };
    return this.named.places;
  }

  get rights() { return this.rightsOf(this.account); }
  rightsOf(account) { return new AgentRights(account, this.accounts.value.actions); }

  // ── the line
  static until(account) { return Dating.of(lang).dayNum(account.expiresAt); }

  line(state) {
    if (state === "viewer") return `<span>${escapeHtml(t("sysAgentsViewer"))}</span>`;
    if (state === "nobody") return `<span>${escapeHtml(t("sysAgentsNobody"))}</span>`;
    const warned = { expired: "sysAgentsExpired", revoked: "sysAgentsRevokedWord", unissued: "sysAgentsNoToken" };
    return `<span>${this.list.map((one) => `<span>${one.tokenState === "active" ? IsolatedWords.html("sysAgentsUntil", { name: one.name, at: SystemAgents.until(one) })
      : `<bdi>${escapeHtml(one.name)}</bdi> <b class="is-todo">${escapeHtml(t(warned[one.tokenState]))}</b>`}</span>`).join(" · ")}</span>`;
  }

  // ── what the row opens
  body(state) {
    if (state === "viewer") return `<p>${escapeHtml(t("sysAgentsViewerWhy"))}</p>`;
    const { account } = this, head = `<div class="sys-chips" data-in-place="agents" role="group" aria-label="${escapeHtml(t("sysRowAgents"))}">${this.list.map((one) => this.chip(one, one === account)).join("")}${this.adding ? "" : new Button({ text: t("sysAgentsAdd"), attrs: 'data-sys-act="add" data-t="system-agent-add"' }).html()}</div>${this.form()}`;
    if (account) return `${head}${this.token(account)}${this.switches()}${this.history()}`;
    // One that was just added stands open before the list that has it is read: there is nothing to say of it yet, and there are agents.
    return this.list.length ? head : `${head}<p class="sys-soft">${escapeHtml(t("sysAgentsNobodyWhy"))}</p>`;
  }

  chip(one, on) {
    const id = escapeHtml(one.id), dot = { active: "good", expired: "todo" }[one.tokenState] || "none";
    return `<button type="button" class="ui-pill" aria-pressed="${on}" data-sys-act="agent" data-sys-id="${id}" data-t="system-agent" data-t-id="${escapeHtml(one.name)}">${SystemParts.dot(dot)}<bdi>${escapeHtml(one.name)}</bdi></button>`;
  }

  form() {
    if (!this.adding) return "";
    const words = escapeHtml(t("agentName"));
    return `<form class="sys-add" data-sys-form="agent" data-in-place="form" data-t="system-agent-form" novalidate><input name="name" maxlength="64" autocomplete="off" placeholder="${words}" aria-label="${words}" data-t="system-agent-name">`
      + `${new Button({ kind: "main", text: t("sysPeopleAddDo"), submit: true, attrs: 'data-t="system-agent-add-do"' }).html()}${new Button({ text: t("cancel"), attrs: 'data-sys-act="add-shut" data-t="system-agent-add-shut"' }).html()}`
      + `${this.adding.said ? `<p class="is-bad" role="alert" data-t="system-agent-said">${escapeHtml(this.adding.said)}</p>` : ""}</form>`;
  }

  token(one) {
    const at = SystemAgents.until(one), warned = (key) => `<b class="is-todo">${escapeHtml(t(key))}</b>`, button = (act, words, hook, kind = "plain") => new Button({ kind, text: t(words), disabled: this.busy && !(act === "issue" && this.tokenWindow.busy), attrs: `data-sys-act="${act}" data-t="${hook}"` }).html();
    const said = { active: () => IsolatedWords.html("sysAgentsHolds", { at }), expired: () => SystemParts.filled("sysAgentsCannot", { what: `<b class="is-todo">${IsolatedWords.html("sysAgentsExpiredAt", { at })}</b>` }),
                   revoked: () => SystemParts.filled("sysAgentsCannot", { what: warned("sysAgentsRevokedShort") }), unissued: () => escapeHtml(t("sysAgentsNotIssued")) }[one.tokenState]();
    const acts = one.tokenState === "active" ? button("issue", "sysAgentsReplaceDots", "system-token-issue") + button("revoke", "sysAgentsRevokeDots", "system-token-revoke")
      : button("issue", "sysAgentsIssueDots", "system-token-issue", "main") + button("delete", "sysAgentsDeleteDots", "system-agent-delete");
    return SystemParts.facts([[t("sysAgentsToken"), `<span class="agent-token"><span>${said}</span><span class="sys-buttons">${acts}</span></span>`, "token"],
      [t("sysAgentsId"), new Addr({ text: one.id, label: t("sysCopy"), attrs: 'data-sys-act="copy-id" data-t="system-agent-id"' }).html(), "number"]]);
  }

  // ── the rights
  switches() {
    const { rights } = this, places = this.places;
    return `<section class="sys-part" data-in-place="rights"><h3>${escapeHtml(t("agentGrants"))} <span class="sys-soft" data-t="system-rights-count">${escapeHtml(t("sysAgentsOf", { n: rights.on, all: rights.ids.length }))}</span></h3>`
      + `${rights.groups.map(([group, ids]) => `<h4 class="sys-soft">${escapeHtml(t(SystemAgents.GROUPS[group]))}</h4><ul class="sys-rights">${ids.map((id) => this.right(id, rights, places)).join("")}</ul>`).join("")}</section>`;
  }

  right(id, rights, places) {
    const on = rights.has(id), open = this.picker?.right === id, kind = rights.kind(id), words = AgentRights.named(id), key = escapeHtml(id);
    // A right limited by what this page cannot choose can be taken away here and not given.
    const shut = this.busy || (!on && !kind);
    const said = open ? "" : on ? places.said(kind, rights.targets(id)) : kind ? "" : escapeHtml(t("sysAgentsNotHere"));
    const edit = on && !open && kind && kind !== "all" ? new Button({ kind: "quiet", text: t("sysAgentsChange"), disabled: this.busy, attrs: `data-sys-act="edit" data-sys-id="${key}" data-t="system-right-edit" data-t-id="${key}"` }).html() : "";
    return `<li class="${on || open ? "is-on" : ""}" data-t="system-right" data-t-id="${key}" data-in-place="right:${key}">${new Switch({ on: on || open, label: words, disabled: shut, attrs: `data-sys-act="turn" data-sys-id="${key}" data-t="system-right-turn" data-t-id="${key}"` }).html()}`
      + `<span class="sys-right-name">${escapeHtml(words)}</span><span class="sys-right-where">${said}</span><span class="sys-acts">${edit}</span>${open ? this.picker.html(this.busy) : ""}</li>`;
  }

  // ── the journal
  history() {
    const { journal } = this, head = `<h3>${escapeHtml(t("sysAgentsJournal"))}</h3>`, seek = escapeHtml(t("sysAgentsSeek"));
    const field = `<form data-sys-form="seek" class="agent-seek"><input type="search" name="operation" value="${escapeHtml(this.sought)}" placeholder="${seek}" aria-label="${seek}" autocomplete="off" data-sys-change="seek" data-sys-type="seek" data-t="system-journal-seek"></form>`;
    // The field of the search outlives a refusal, with what is typed in it.
    if (!journal.known) return `<section class="sys-part" data-in-place="journal">${head}${journal.value ? `<div class="sys-chips">${field}</div>` : ""}<p class="sys-soft" data-t="system-journal-unread">${escapeHtml(journal.words)}</p></section>`;
    const book = new AgentJournal(journal.value.events, this.places, this.rights), rows = book.lines(this.tab), left = rows.length - this.lines;
    const tabs = Object.entries(AgentJournal.TABS).map(([tab, words]) => new Pill({ text: t(words), count: String(book.count(tab)), on: this.tab === tab, attrs: `data-sys-act="tab" data-sys-id="${tab}" data-t="system-journal-tab" data-t-id="${tab}"` }).html()).join("");
    return `<section class="sys-part" data-in-place="journal">${head}<div class="sys-chips">${tabs}${field}</div>`
      + `${rows.length ? `<ul class="sys-journal" data-in-place="events">${rows.slice(0, this.lines).map((row, at) => this.event(row, at, book)).join("")}</ul>` : `<p class="sys-soft">${escapeHtml(t(this.sought ? "sysAgentsNoSuch" : "sysAgentsNoEvents"))}</p>`}`
      + `${left > 0 ? `<div class="sys-buttons">${new Button({ text: t("sysAgentsMore", { n: Math.min(SystemAgents.MORE, left) }), attrs: 'data-sys-act="more" data-t="system-journal-more"' }).html()}</div>` : ""}`
      + `${book.full && left <= 0 ? SystemParts.soft(t("sysAgentsKept", { n: AgentJournal.KEPT })) : ""}</section>`;
  }

  event(row, at, book) {
    const { event } = row, { words, refused } = AgentJournal.ended(event), lacks = book.lacks(event), id = event.operationId ? IsolatedWords.text("sysAgentsOperation", { id: event.operationId }) : "";
    return `<li data-t="system-event" data-t-id="${escapeHtml(event.action)}" data-in-place="event:${at}"><time>${escapeHtml(Dating.of(lang).short(event.at))}</time><span class="sys-event">${book.what(row)}</span>`
      + `<span class="${refused ? "is-bad" : "sys-soft"}"${id ? ` title="${escapeHtml(id)}"` : ""}>${escapeHtml(words)}</span><span class="sys-acts">${lacks ? new Button({ kind: "quiet", text: t("sysAgentsGive"), disabled: this.busy, attrs: `data-sys-act="give" data-sys-id="${at}" data-t="system-event-give" data-t-id="${escapeHtml(lacks)}"` }).html() : ""}</span></li>`;
  }

  painted() { this.tokenWindow.paint(); }

  // ── what a person does
  pressed(act, id) {
    if (act.startsWith("pick-")) { this.picker?.pressed(act.slice(5), id); this.page.paint(); return; }
    const does = {
      agent: () => { this.chosen = id; this.fresh(); void this.readJournal(); }, add: () => { this.adding = { said: "" }; }, "add-shut": () => { this.adding = null; },
      issue: () => this.tokenWindow.open(this.account), revoke: () => void this.revoke(), delete: () => void this.remove(), "copy-id": () => void this.copy(),
      turn: () => this.turn(id), edit: () => this.choose(id), "right-save": () => void this.save(this.picker.right, this.picker.targets, this.picker.account), "right-shut": () => { this.picker = null; },
      tab: () => Object.assign(this, { tab: id, lines: SystemAgents.LINES }), more: () => { this.lines += SystemAgents.MORE; }, give: () => this.give(Number(id)),
    }[act];
    if (!does) return;
    does();
    this.page.paint();
    if (act === "add") this.page.doc.querySelector('[data-t="system-agent-name"]')?.focus();
  }

  changed(act, _id, control) {
    if (act === "seek") { void this.seek(control.value); return; }
    this.picker?.changed(act.slice(5), control.value);
    this.page.paint();
  }

  /** The words of a search move its list at once. An operation is asked for when its whole ID stands in the field, and the journal is whole again as soon as the field is empty. */
  typed(act, control) {
    if (act === "seek") { this.find = control.value; if (!this.find) void this.seek(""); return; }
    this.picker?.typed(act.slice(5), control.value);
    this.page.paint();
  }

  async seek(words) {
    if (words.trim() === this.sought) return;
    Object.assign(this, { sought: words.trim(), lines: SystemAgents.LINES });
    await this.readJournal();
  }

  async sent(form, fields) {
    if (form === "seek") { await this.seek(fields.operation); return; }
    const name = fields.name.trim(), taken = this.list.some((one) => one.name === name), said = !name ? t("sysPeopleNameNeeded") : taken ? IsolatedWords.text("sysPeopleNameTaken", { name }) : "";
    if (said) { this.adding = { said }; this.page.paint(); return; }
    try {
      const { account } = await this.page.call("/api/auth/agents", { method: "POST", body: { action: "create", name } });
      Object.assign(this, { adding: null, chosen: account.id });
      this.fresh();
    } catch (error) { this.adding = { said: Reading.why(error) }; }
    await this.read();
  }

  /** A change of an account, at the revision it was `shown` with: the list is read on while a choice, a window or a question stands open, and nobody's change is written over by who
   *  did not see it. It throws what the controller refuses with, and the accounts are read again either way: what is drawn is what is. An account somebody changed meanwhile is
   *  told apart: the press is to be made once more, over what it became. A conflict the controller gives a key says its own words: pressing again would not help. */
  async change(action, shown, more = {}) {
    const { id, revision } = shown;
    let said = null, refusal = null;
    this.busy = true;
    this.page.paint();
    try { said = await this.page.call("/api/auth/agents", { method: "POST", body: { action, id, revision, ...more } }); } catch (error) { refusal = error; }
    await this.accounts.again();
    this.busy = false;
    this.keep();
    const moved = !!refusal && isConflict(refusal) && !refusal.data?.key, { picker } = this;
    // The choice that stands open is of this very agent: before the answer none is opened.
    if (picker) {
      if (moved) this.choose(picker.right, picker.wanted);
      else if (said && !said.account) this.picker = null;   // deleted: there is nobody to choose for
      // What this page made of the account itself the choice goes on over. Where somebody else changed it in between, it does not.
      else if (said && picker.account.revision === revision) picker.account = said.account;
    }
    void this.heard();
    if (refusal) throw moved ? new Error(t("sysAgentsMoved")) : refusal;
    return said;
  }

  /** The same, with its refusal said in the row. */
  async changing(...change) {
    try { await this.change(...change); return true; } catch (error) { this.refuse(error); return false; }
  }

  async revoke() {
    const { account } = this;
    if (await this.page.ask(t("sysAgentsRevokeSo"), { title: IsolatedWords.text("sysAgentsRevokeTitle", { name: account.name }), confirmLabel: t("sysAgentsRevoke"), danger: true })) await this.changing("revoke", account);
  }

  async remove() {
    const { account } = this, n = this.rights.on;
    if (!(await this.page.ask(n ? t("sysAgentsDeleteSo", { n }) : t("sysAgentsDeleteBare"), { title: IsolatedWords.text("sysAgentsDeleteTitle", { name: account.name }), confirmLabel: t("sysAgentsDelete"), danger: true }))) return;
    await this.changing("delete", account);
  }

  async copy() { this.page.say(t(await copyText(this.account.id) ? "sysCopied" : "sysCopyFailed")); }

  /** A switch pressed: a right that is on goes, one for the whole caravan comes at once, and one that is limited is chosen for first. */
  turn(id) {
    if (this.picker?.right === id) this.picker = null;
    else if (this.rights.has(id)) void this.save(id, []);
    else if (this.rights.kind(id) === "all") void this.save(id, [{}]);
    else this.choose(id);
  }

  /** Opens the choosing of a right: what it is given for, and what the agent's other rights name, offered. A right that was taken back while it was being chosen for is given for
   *  nothing, and is not begun as one that never was: what somebody took away is not on again by itself. */
  choose(id, wanted = null) {
    const { rights, account } = this, near = rights.ids.filter((one) => one !== id).flatMap((one) => rights.targets(one)), given = rights.has(id) || (this.picker?.right === id && !!this.picker.held);
    this.picker = new AgentPicker({ account, right: id, kind: rights.kind(id), fields: rights.fields(id), places: () => this.places, held: given ? rights.targets(id) : null, near, wanted });
  }

  /** The right a refusal lacked, given from its line: what it was refused for is chosen already. */
  give(at) {
    const book = new AgentJournal(this.journal.value.events, this.places, this.rights), event = book.lines(this.tab)[at]?.event, id = event && book.lacks(event);
    if (!id) return;
    if (this.rights.kind(id) === "all") { void this.save(id, [{}]); return; }
    this.choose(id, event.target);
    this.page.paint();
    this.page.doc.querySelector(`[data-t="system-right"][data-t-id="${id}"]`)?.scrollIntoView?.({ block: "center" });
    this.page.doc.querySelector('[data-t="system-right-save"]')?.focus();
  }

  /** The right given for exactly these targets, of the agent as it was shown: a switch is of what is drawn, a choice of what stood when it was opened. What stood so already is not
   *  sent. */
  async save(id, targets, shown = this.account) {
    const rights = this.rightsOf(shown), words = (list) => list.map(AgentRights.key).sort().join();
    const done = words(rights.targets(id)) === words(targets) || await this.changing("set-grants", shown, { grants: rights.given(id, targets) });
    if (done && this.picker?.right === id) this.picker = null;
    this.page.paint();
  }
}
