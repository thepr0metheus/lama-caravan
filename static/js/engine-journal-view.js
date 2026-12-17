// The journal of an agent's installs on the card of an engine (issue #330, EngineJournal), under the table of machines and versions: a press
// opens it, a choice narrows it to a machine, and it draws the last entries — each with its time, the agent's account, the machine, the version
// and the package's SHA-256, and how it ended in the journal's own words (`result` and its `code`, as they were written). An administrator's;
// a viewer has no press. Under the entries, how many it shows of how many the controller returned. A journal that holds no install of the engine
// says that, and one that could not be read says its error: an empty table would be read as «the agent did nothing».
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { Button } from "./ui-parts.js";
import { EngineJournal } from "./engine-journal.js";
import { escapeHtml } from "./utils.js";

export class EngineJournalView {
  /** `journal`: the EngineJournal; `admin`: whether the account may read it; `machines`: an engine's id → every machine the controller asked
   *  (EngineInstalled.fleet), for the choice and the names. */
  constructor(journal, { admin = () => false, machines = () => [] } = {}) {
    Object.assign(this, { journal, admin, machines });
  }

  /** The block for engine `row`; "" for a viewer. */
  html(row) {
    if (!this.admin()) return "";
    const journal = this.journal;
    const open = journal.opened(row.id);
    const press = new Button({ kind: "quiet", text: t(open ? "engineJournalHide" : "engineJournalShow"),
      attrs: `data-engine-journal-act="toggle" data-engine-journal-engine="${escapeHtml(row.id)}" data-engines-focus="journal-toggle" data-t="engine-journal-toggle" aria-expanded="${open}"` }).html();
    return `<section class="engines-journal" data-t="engine-journal" data-t-state="${open ? journal.state : "shut"}">`
      + `<header class="engines-journal-head"><h3>${escapeHtml(t("engineJournalTitle"))}</h3>${press}</header>${open ? this.bodyHtml(row) : ""}</section>`;
  }

  name(machines, hostId) {
    return String(machines.find((one) => one.hostId === hostId)?.machine || hostId || "—");
  }

  bodyHtml(row) {
    const journal = this.journal;
    const machines = this.machines(row.id) || [];
    const options = [`<option value="">${escapeHtml(t("engineJournalAllMachines"))}</option>`,
      ...machines.map((one) => `<option value="${escapeHtml(String(one.hostId))}"${journal.host === one.hostId ? " selected" : ""}>${escapeHtml(String(one.machine))}</option>`)].join("");
    const choice = `<label class="engines-journal-machine">${escapeHtml(t("enginesVerMachine"))}<select data-engine-journal-host data-t="engine-journal-host">${options}</select></label>`;
    if (journal.state === "asking") return `${choice}<p class="engines-card-hint" data-t="engine-journal-note" data-t-state="reading">${escapeHtml(t("engineJournalReading"))}</p>`;
    if (journal.state === "failed") {
      return `${choice}<p class="engines-card-hint is-refused" role="alert" data-t="engine-journal-note" data-t-state="failed">${escapeHtml(t("engineJournalUnread", { error: journal.error }))}</p>`;
    }
    const all = journal.installs();
    if (!all.length) return `${choice}<p class="engines-card-hint" data-t="engine-journal-note" data-t-state="none">${escapeHtml(t("engineJournalNone"))}</p>`;
    const head = ["engineJournalWhen", "engineJournalAccount", "enginesVerMachine", "enginesVerVersion", "engineJournalResult"]
      .map((word) => `<th scope="col">${escapeHtml(t(word))}</th>`).join("");
    const rows = journal.shown().map((event) => this.eventHtml(event, machines)).join("");
    const limit = EngineJournal.LIMIT;
    return `${choice}<table class="engines-journal-table" data-t="engine-journal-table"><thead><tr>${head}</tr></thead><tbody>${rows}</tbody></table>`
      + `<p class="engines-card-hint" data-t="engine-journal-note" data-t-state="read">${escapeHtml(t("engineJournalShown", { shown: Math.min(all.length, limit), total: all.length }))}</p>`;
  }

  /** One entry: the controller's words as they were written. The package's SHA-256 is cut to its first twelve letters, whole in its hover. */
  eventHtml(event, machines) {
    const target = event.target && typeof event.target === "object" ? event.target : {};
    const when = Number(event.at) > 0 ? Dating.of(lang).dateTime(Number(event.at)) : "—";
    const sha = String(target.packageSha256 || "");
    const result = `${String(event.result ?? "—")}${event.code ? ` · ${String(event.code)}` : ""}`;
    return `<tr data-t="engine-journal-row" data-t-id="${escapeHtml(String(event.operationId ?? ""))}" data-t-state="${escapeHtml(String(event.result ?? ""))}">`
      + `<td>${escapeHtml(when)}</td><td title="${escapeHtml(String(event.agentId ?? ""))}">${escapeHtml(String(event.actor ?? event.agentId ?? "—"))}</td>`
      + `<td>${escapeHtml(this.name(machines, String(target.hostId || "")))}</td>`
      + `<td><code>${escapeHtml(String(target.version ?? "—"))}</code>${sha ? ` <code class="engines-journal-sha" title="${escapeHtml(sha)}">${escapeHtml(sha.slice(0, 12))}</code>` : ""}</td>`
      + `<td data-t="engine-journal-result">${escapeHtml(result)}</td></tr>`;
  }
}
