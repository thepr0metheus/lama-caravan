import { CaravanIcon } from "./caravan-icons.js";
import { drawTopologyCables } from "./cables.js";
import { renderTopologyIncidents } from "./charts.js";
import { $ } from "./utils.js";

// Move the live controller stats/charts elements back to their home .lane-stats
// section (called before every lane rebuild so innerHTML doesn't destroy them).
const _LANE_STATS_CARDS = ["topology-server-stats-card", "topology-gpu-history-card", "topology-incidents-card"];

/**
 * The statistics column of the lane: the cards it parks, the telemetry mount and the window of incidents.
 */
export class LaneIncidents {
  static modalOpen = false;

  static parkLaneStats() {
    const home = document.querySelector(".lane-stats");
    if (!home) return;
    _LANE_STATS_CARDS.forEach((cls) => {
      // Keep the incidents card in its modal while it's open — don't yank it home.
      if (cls === "topology-incidents-card" && LaneIncidents.modalOpen) return;
      const el = document.querySelector("." + cls);
      if (el && el.parentElement !== home) home.appendChild(el);
    });
  }

  // After a node-mode render, relocate the live Server stats card (canvases, so
  // we move the DOM rather than rebuild it) into its slot in the controller
  // machine's node, under its Servers toggle. The incidents card stays parked
  // until its modal is opened.
  static mountNodeTelemetry() {
    const root = $("topologyLlamaServers");
    if (!root) return;
    const statsSlot = root.querySelector("[data-ctrl-server-stats]");
    const serverCard = document.querySelector(".topology-server-stats-card");
    if (statsSlot && serverCard) {
      if (serverCard.tagName === "DETAILS") serverCard.open = true;  // show charts, not just the summary
      statsSlot.appendChild(serverCard);
    }
  }

  // Show/hide the mounted Server-telemetry charts under the controller's
  // "Servers" header (state persisted so it survives re-renders).
  static toggleCtrlServerStats(btn) {
    const slot = $("topologyLlamaServers")?.querySelector("[data-ctrl-server-stats]");
    if (!slot) return;
    const willOpen = slot.hasAttribute("hidden");
    if (willOpen) slot.removeAttribute("hidden"); else slot.setAttribute("hidden", "");
    btn.setAttribute("aria-expanded", willOpen ? "true" : "false");
    const caret = btn.querySelector(".node-subtitle-caret");
    if (caret) caret.innerHTML = willOpen ? CaravanIcon.html("down") : CaravanIcon.html("right");
    localStorage.setItem("topologyCtrlServerStatsOpen", willOpen ? "1" : "0");
    requestAnimationFrame(drawTopologyCables);  // node height changed → reattach cables
  }

  // Incidents open in a modal: relocate the live incidents card into the modal
  // body (it keeps updating — renderTopologyIncidents targets it by id), park it
  // back home on close.
  static openIncidentsModal() {
    const overlay = $("incidentsModalOverlay");
    const body = $("incidentsModalBody");
    const card = document.querySelector(".topology-incidents-card");
    if (!overlay || !body || !card) return;
    LaneIncidents.modalOpen = true;
    body.appendChild(card);
    overlay.hidden = false;
    renderTopologyIncidents();
  }

  static closeIncidentsModal() {
    LaneIncidents.modalOpen = false;
    const overlay = $("incidentsModalOverlay");
    if (overlay) overlay.hidden = true;
    const home = document.querySelector(".lane-stats");
    const card = document.querySelector(".topology-incidents-card");
    if (home && card) home.appendChild(card);
  }

  // The modal's own ways out — the × and the backdrop — bound by whichever page draws it: the board (topology-dnd.js, on every
  // repaint) and /engines (engines-page.js), where the incidents block moved (the owner, 2026-11-17). One binder, so the two pages
  // cannot offer different ways out of the same window; bound once per element, as the route-activity opener is — the board's
  // binder runs again on every repaint, and a listener added each time would fire once per repaint that had ever happened.
  static bindIncidentsModal(doc = document) {
    const close = doc.getElementById("incidentsModalClose");
    if (close && !close.dataset.incidentsModalBound) {
      close.dataset.incidentsModalBound = "1";
      close.addEventListener("click", LaneIncidents.closeIncidentsModal);
    }
    const overlay = doc.getElementById("incidentsModalOverlay");
    if (overlay && !overlay.dataset.incidentsModalBound) {
      overlay.dataset.incidentsModalBound = "1";
      overlay.addEventListener("click", (e) => {
        if (e.target === overlay) LaneIncidents.closeIncidentsModal();
      });
    }
  }
}
