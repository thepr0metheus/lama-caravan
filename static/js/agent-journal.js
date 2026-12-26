// The journal of an agent in words (#768): what it did, what it was refused, and what a person changed of its token and its rights. The page of before wrote the whole list of
// rights anew under every change of them, and every refusal by its code; here a change says what it gave and what it took, and the same event over again is one line.
//
// No screen here: the events as the controller tells them, newest first, become lines. How many it tells at the most (`KEPT`) is said, so a hundred is not read as all.
import { AgentRights } from "./agent-rights.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { escapeHtml } from "./utils.js";

export class AgentJournal {
  /** The controller answers with the newest hundred of an agent. */
  static KEPT = 100;

  static TABS = { all: "sysAgentsAll", refused: "sysAgentsRefused", admin: "sysAgentsAdmin" };

  /** What a person did with the account. */
  static ADMIN = { create: "sysAgentsMade", issue: "sysAgentsIssued", rotate: "sysAgentsRotated", revoke: "sysAgentsRevoked", delete: "sysAgentsDeleted" };

  /** How what the agent asked for ended; and why it was refused, by the code the refusal has. */
  static RESULTS = { ok: "sysAgentsOk", accepted: "sysAgentsAccepted", allowed: "sysAgentsAllowed", conflict: "sysAgentsConflict", failed: "sysAgentsFailed", looked: "sysAgentsLooked" };
  static REFUSALS = {
    insufficient_scope: "sysAgentsNoRight", invalid_parameter: "sysAgentsBadAsk", not_found: "sysAgentsNotFound", unverified: "sysAgentsUnverified", revision_changed: "sysAgentsStale",
    revision_conflict: "sysAgentsStale", token_not_current: "sysAgentsTokenGone",
  };

  /** `events`: the controller's answer; `places`: the names of what a right is limited to; `rights`: what the agent holds now. */
  constructor(events, places, rights) { Object.assign(this, { events, places, rights }); }

  static refused(event) { return event.result === "denied" || event.result === "refused"; }
  static byAdmin(event) { return event.actorKind === "admin"; }

  static of(tab, events) {
    return tab === "refused" ? events.filter(AgentJournal.refused) : tab === "admin" ? events.filter(AgentJournal.byAdmin) : events;
  }

  /** How many times an event happened: a refusal repeated within a minute is one event that counts them. */
  static times(events) { return events.reduce((sum, one) => sum + (one.repeats || 1), 0); }

  count(tab) { return AgentJournal.times(AgentJournal.of(tab, this.events)); }

  /** Whether the controller has told as many as it ever does: there may be older ones. */
  get full() { return this.events.length >= AgentJournal.KEPT; }

  /** The lines of a tab, the same event in a row once: [{ event, times }]. */
  lines(tab) {
    const rows = [], same = (a, b) => ["action", "result", "code", "actor"].every((field) => (a[field] ?? "") === (b[field] ?? "")) && AgentRights.key(a.target) === AgentRights.key(b.target);
    for (const event of AgentJournal.of(tab, this.events)) {
      const last = rows.at(-1), times = event.repeats || 1;
      if (last && !AgentJournal.byAdmin(event) && same(last.event, event)) last.times += times; else rows.push({ event, times });
    }
    return rows;
  }

  // ── a line's words, as markup
  what({ event, times }) {
    if (event.action === "set-grants") return this.moved(event.target || {});
    const words = AgentJournal.ADMIN[event.action] ? t(AgentJournal.ADMIN[event.action]) : AgentRights.words(event.action), where = this.where(event.target || {}, event.action);
    return [escapeHtml(words), where ? `<span class="sys-soft">${where}</span>` : "", times > 1 ? `<span class="sys-soft">${IsolatedWords.html("sysAgentsTimes", {}, { n: times })}</span>` : ""].filter(Boolean).join(" ");
  }

  /** A change of the rights by what it gave and what it took. */
  moved({ before, after }) {
    const { given, taken } = AgentRights.moved(before, after);
    const right = ({ id, targets }) => {
      const kind = this.rights.kind(id);
      return `${escapeHtml(AgentRights.named(id))}${kind === "all" ? "" : ` <span class="sys-soft">${this.places.said(kind, targets)}</span>`}`;
    };
    const said = [["sysAgentsGiven", given], ["sysAgentsTaken", taken]].filter(([, list]) => list.length).map(([key, list]) => `<span class="agent-moved">${IsolatedWords.html(key, {})} ${list.map(right).join(" · ")}</span>`);
    return said.join("") || IsolatedWords.html("sysAgentsNotMoved", {});
  }

  /** What an event was about, by names: a whole target of a right as the right says it, else the parts it has. */
  where(target, action) {
    const has = (field) => target[field] !== undefined && target[field] !== null && target[field] !== "";
    if (action === "delete") return has("name") ? this.places.constructor.listed([target.name]) : "";
    if (has("engineId") && has("modelId") && Array.isArray(target.gpuUuids)) return has("cellId") ? this.places.said("assemblies", [target]) : this.places.said("models", [target]);
    const parts = [has("hostId") && !has("cellId") ? this.places.name("hosts", target.hostId) : "", has("cellId") ? this.places.assembly(target.cellId) : "", has("groupId") ? this.places.name("groups", target.groupId) : "",
      has("engineId") ? this.places.name("engines", target.engineId) : "", has("storeId") ? this.places.name("stores", target.storeId) : "", has("repo") ? target.repo : "", has("draftId") ? t("sysAgentsDraft", { id: target.draftId }) : ""];
    return parts.filter(Boolean).map((one) => this.places.constructor.listed([one])).join(" · ");
  }

  /** How it ended: its words, and whether they are a refusal. */
  static ended(event) {
    if (AgentJournal.byAdmin(event)) return { words: IsolatedWords.text("sysAgentsBy", { who: event.actor || "—" }), refused: false };
    if (AgentJournal.refused(event)) {
      const key = AgentJournal.REFUSALS[event.code];
      return { words: key ? t(key) : t("sysAgentsRefusedBy", { code: String(event.code || event.result) }), refused: true };
    }
    const key = AgentJournal.RESULTS[event.result];
    return { words: key ? t(key) : String(event.result), refused: false };
  }

  /** The right a refusal lacks, to be given from its line; "" where it is not for that, or was given since. */
  lacks(event) {
    const { action } = event, fields = this.rights.fields(action);
    if (!AgentJournal.refused(event) || event.code !== "insufficient_scope" || !fields) return "";
    const target = this.places.whole(event.target), known = fields.every((field) => target[field] !== undefined);
    return this.rights.has(action) && (known ? this.rights.covers(action, target) : this.answered(event)) ? "" : action;
  }

  /** Whether a person gave more of the same right after the event. What a refusal was about is not always known — a draft is told by its number —, and the press that answered it is
   *  not asked for again. */
  answered(event) {
    return this.events.slice(0, this.events.indexOf(event)).some(({ action, target }) => action === "set-grants" && AgentRights.moved(target?.before, target?.after).given.some(({ id }) => id === event.action));
  }
}
