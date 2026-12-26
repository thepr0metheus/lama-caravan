import { CaravanIcon } from "./caravan-icons.js";
// The banner over the board when a fresh llama.cpp build crashes cells.
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { InPlace } from "./in-place.js";
import { RestoreBuildWindow } from "./restore-build-window.js";
import { topology } from "./state.js";
import { $, api, escapeHtml, toast } from "./utils.js";

/**
 * One row per machine whose fresh llama.cpp build crashes its cells. The
 * verdict is the machine's own: its scout keeps it and reports it
 * (topology.hostSuspects, scout 2.6+). The controller's own row went with
 * its cells (step 6.9): its machine's cells run through that machine's
 * scout, whose verdict is one of these rows. A row offers the newest archived
 * build of another commit — restored only after a confirmation
 * (restore-build-window.js), never by itself — and a dismissal the machine
 * remembers for that build.
 *
 * A row the operator acted on in this page goes at once, before the
 * server's next word, and stays gone while its incident is the same one
 * (its key: machine, build, candidate, minute of the last crash).
 */
export class LlamaSuspectBanner {
  constructor() {
    this.done = new Set();  // the keys the operator acted on in this page
  }

  rows(topo) {
    return (topo?.hostSuspects || [])
      .filter((row) => row?.suspect)
      .map((row) => ({ ...row, key: `${row.hostId}|${row.currentCommit}:${row.builtAt}:`
        + `${row.restoreCandidate?.id || ""}:${Math.floor((row.lastSeenAt || 0) / 60)}` }))
      .filter((row) => !this.done.has(row.key));
  }

  message(row) {
    return t("llamaSuspectMsgHost").replace("{host}", row.name || row.hostId)
      .replace("{n}", String(row.crashes15m || 0));
  }

  rowHtml(row) {
    const cand = row.restoreCandidate || null;
    const candLabel = cand ? String(cand.version || cand.id).replace("version: ", "b") : "";
    const lastSeen = row.lastSeenAt ? ` · ${Dating.of(lang).clock(row.lastSeenAt)}` : "";
    return `<div class="llama-suspect-row" data-t="board-llama-suspect-row" data-t-id="${escapeHtml(row.hostId)}">`
      + `<span class="llama-suspect-msg">${CaravanIcon.html("warn")} ${escapeHtml(this.message(row))}${escapeHtml(lastSeen)}</span>`
      + (cand ? `<button type="button" class="llama-suspect-restore" data-suspect-restore="${escapeHtml(row.key)}">`
        + `${escapeHtml(t("llamaSuspectRestore"))} ${escapeHtml(candLabel)}</button>` : "")
      + `<button type="button" class="llama-suspect-dismiss" data-suspect-dismiss="${escapeHtml(row.key)}">`
      + `${escapeHtml(t("llamaSuspectDismiss"))}</button></div>`;
  }

  /** The rows as the machines tell of them now, written where they stand (in-place.js): the count and the last crash's time move while the incident is the
   *  same one (issue #764), and the button under the hand stays the same button. Emptied, not only hidden: a check that looks a row up by its data-t must
   *  not find one nobody can see. */
  render(el = $("llamaSuspectBanner"), topo = topology) {
    if (!el) return;
    const rows = this.rows(topo), next = el.cloneNode();
    next.innerHTML = rows.map((row) => this.rowHtml(row)).join("");
    next.hidden = !rows.length;
    InPlace.match(el, next);
    const byKey = new Map(rows.map((row) => [row.key, row]));
    el.onclick = ({ target }) => {
      const { suspectRestore, suspectDismiss } = target.closest("button")?.dataset || {};
      if (suspectRestore) this.restore(byKey.get(suspectRestore), el, topo);
      if (suspectDismiss) this.dismiss(byKey.get(suspectDismiss), el, topo);
    };
  }

  // The banner did its job; the confirmation takes over.
  restore(row, el, topo) {
    this.forget(row, el, topo);
    const cand = row.restoreCandidate || null;
    new RestoreBuildWindow({ id: String(cand?.id || ""), version: cand?.version, commit: cand?.commit },
      { hostId: row.hostId, name: row.name, version: row.llamaBinaryVersion || "" }).open();
  }

  // The machine remembers it for this build; its next build starts clean. One that was not taken is said, and the row is back with the board's next reading.
  dismiss(row, el, topo) {
    this.forget(row, el, topo);
    api("/api/fleet/llama-suspect-dismiss", { method: "POST", body: JSON.stringify({ hostId: row.hostId }) })
      .catch((err) => { this.done.delete(row.key); toast(err.message); });
  }

  forget(row, el, topo) {
    this.done.add(row.key);
    this.render(el, topo);
  }
}

export const SUSPECT_BANNER = new LlamaSuspectBanner();
