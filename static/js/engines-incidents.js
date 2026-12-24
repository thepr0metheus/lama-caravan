// The incidents block that stood in the middle column of a machine's page (the owner, 2026-11-17: «инциденты перенести в
// /engines»): how many slow or failed requests the caravan's ports had in the last day, and the way into their list. /engines
// draws it above the table of engine IDs; the machine page's foot keeps two columns — its list of models and its disk/activity.
// The count is the board's own rule (charts.js topologyIncidentItems over the monitor series polling.js holds), the list and
// its modal are the board's own card (topology-nodes.js openIncidentsModal relocates it into the modal and parks it back).
// This class gives the block its beat and its home outside the board: the monitor is read on the board's monitor beat, and the
// block redraws when the count moves — between counts there is no figure to patch in place. While the monitor has not said,
// the count is a dash and its state "unknown": an absence is not a clear day.
import { renderTopologyIncidents, systemSamples, topologyIncidentItems } from "./charts.js";
import { t } from "./i18n.js";
import { MONITOR_BEAT_MS, refreshSystemMonitor } from "./polling.js";
import { ui } from "./state.js";
import { openIncidentsModal } from "./topology-nodes.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EnginesIncidents {
  /** `root`: the box the block is drawn into (engines.html #enginesIncidents). `open`: the way into the list, the board's own
   *  opener by default; a snapshot hands in its own to see the press without the board's DOM. */
  constructor({ doc, root, open = openIncidentsModal } = {}) {
    this.doc = doc; this.root = root; this.open = open;
    this.key = ""; this.timer = null; this.bound = false;
  }

  // The count the board's rule answers over the monitor series the page holds; null while the monitor has not said.
  count() {
    const monitor = ui.latestSystemMonitor;
    return monitor ? topologyIncidentItems(systemSamples(monitor) || []).length : null;
  }

  // Draw the unknown at once (a dash, not an empty box), then read and keep the beat.
  async load() {
    this.paint();
    await this.beat();
    this.start();
  }

  // One beat: the board's own read and merge of the monitor (polling.js), the board's own writer of the incidents card
  // (it keeps updating while the modal is open), then this block's redraw if the count moved.
  async beat() {
    await refreshSystemMonitor();
    renderTopologyIncidents();
    this.sync();
  }

  start() {
    if (this.timer) return;
    this.timer = setInterval(() => {
      if (this.doc?.hidden) return;
      this.beat();
    }, MONITOR_BEAT_MS);
  }

  stop() {
    clearInterval(this.timer);
    this.timer = null;
  }

  sync() {
    const n = this.count();
    if ((n === null ? "unknown" : String(n)) !== this.key) this.paint();
  }

  paint() {
    if (!this.root) return;
    const n = this.count();
    this.key = n === null ? "unknown" : String(n);
    const known = n !== null;
    const title = t("machineIncidentsTitle");
    const whose = t("machineSideWholeCaravan");
    const said = `${title} · ${whose}`;
    this.root.innerHTML = `<section class="machine-side-part engines-incidents-part" aria-label="${escapeHtml(said)}" data-t="engines-incidents">`
      + `<div class="machine-side-title">${escapeHtml(title)}<span class="machine-side-whose">${escapeHtml(whose)}</span></div>`
      + `<div class="machine-incidents"><span class="machine-incidents-count" data-t="engines-incidents-count" data-t-state="${known ? (n ? "some" : "none") : "unknown"}">${known ? n : "—"}</span>`
      + `<span class="machine-incidents-hint">${escapeHtml(t("machineIncidentsHint"))}</span>`
      + new Button({ kind: "quiet", text: t("machineIncidentsOpen"), attrs: 'data-engines-incidents data-t="engines-incidents-open"' }).html()
      + "</div></section>";
  }

  // One listener for the block's way in, bound once: the section is written whole when the count moves, and a listener on the
  // button itself would go deaf with it.
  bind() {
    if (this.bound || !this.root?.addEventListener) return;
    this.bound = true;
    this.root.addEventListener("click", (e) => {
      if (!e.target?.closest?.("[data-engines-incidents]")) return;
      e.preventDefault?.();
      this.open();
    });
  }
}