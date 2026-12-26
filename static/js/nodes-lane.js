import { CaravanIcon } from "./caravan-icons.js";
import { CARD_FOLD } from "./card-fold.js";
import { CellEye } from "./card-rows.js";
import { MACHINE_PICK } from "./machine-head.js";
import { MACHINE_BUILD, MachineBuild } from "./machine-build.js";
import { MACHINE_MODELS } from "./machine-models.js";
import { CELL_DETAILS } from "./cell-details-control.js";
import { t } from "./i18n.js";
import { SERVER_ORDER, ServerOrder } from "./server-order.js";
import { topology } from "./state.js";
import { topologyServerUpstreamHost } from "./topology-proxies.js";
import { ModelCacheLine } from "./model-cache.js";
import { $, escapeHtml } from "./utils.js";
import { CellName, LaunchFacts } from "./cell-name.js";
import { ServerCard } from "./server-card.js";
import { HostWords } from "./host-words.js";
import { MachineLane } from "./machine-lane.js";
import { NodeEngines } from "./node-engines.js";
import { NodeFold } from "./node-fold.js";
import { NodeLaunchers } from "./node-launchers.js";

/**
 * The lane of the servers: each machine as a rail or a card, with its cells, its cards of engines and its launchers.
 */
export class NodesLane {
  static nodesLaneHtml(only = null) {
    if (!topology) return "";
    // Every machine with a scout, GPU or not. A GPU-less host used to be left to
    // the clients column, where the scout's card showed it; that card is gone
    // with the scout's word about clients (docs/scout-split.md), and a machine
    // this lane skipped would be on no screen at all — nor could its first cell
    // be reserved, the ＋ lives here. `only`: the one machine of its own window
    // (board-view.js) — a window for a machine the board does not have says so.
    const nodes = (topology.nodes || []).filter((n) => only === null || String(n.id) === String(only));
    if (only !== null && !nodes.length) return MachineLane.machineMissingHtml(only);

    // A machine's own page (the owner's choice of 2026-10-25: variant А with the memory map of В) leads with its head — the
    // passport, the band and where its memory goes (machine-head.js) — in place of the card's header and its compute column; the
    // charts of its activity stay on the right until their tab comes.
    const machinePage = only !== null;
    const sections = nodes.map((n) => {
      // Power-cycle this host. Some faults are not fixable in software — a host
      // drops a RAM stick on some boots and comes back with half its memory, which
      // starves cells until the machine is rebooted. Reboot only, never shutdown:
      // nothing on this board can switch a headless box back on.
      const rebootBtn = `<button class="llama-ver-refresh node-reboot" type="button" data-t="node-reboot" data-t-id="${escapeHtml(String(n.id))}" data-reboot-host="${escapeHtml(String(n.id))}" title="${escapeHtml(t("hostRebootTitle"))}" aria-label="${escapeHtml(t("hostRebootTitle"))}">${CaravanIcon.html("pending")}</button>`;
      // Power off. Deliberately NOT the same glyph as reboot and deliberately
      // last: the two sit side by side, and the one that cannot be undone should
      // not be the one under the thumb. Its confirmation asks for the host's name
      // to be typed — see topology-render.js.
      const powerOffBtn = `<button class="llama-ver-refresh node-poweroff" type="button" data-t="node-poweroff" data-t-id="${escapeHtml(String(n.id))}" data-poweroff-host="${escapeHtml(String(n.id))}" title="${escapeHtml(t("hostPowerOffTitle"))}" aria-label="${escapeHtml(t("hostPowerOffTitle"))}">${CaravanIcon.html("power")}</button>`;
      // A schedule for that poweroff. The ⏰ lights up when one is armed and its
      // title shows the time, so an armed daily shutdown is visible at rest —
      // never a surprise. Opens the little editor in topology-render.js.
      const ps = n.powerSchedule || {};
      const psArmed = !!ps.enabled;
      const powerSchedBtn = `<button class="llama-ver-refresh node-power-sched${psArmed ? " armed" : ""}" type="button" data-t="node-power-schedule" data-t-id="${escapeHtml(String(n.id))}" data-power-schedule-host="${escapeHtml(String(n.id))}" title="${escapeHtml(psArmed ? t("hostPowerSchedArmedTitle", { at: ps.at || "", daily: ps.daily ? t("hostPowerSchedDaily") : t("hostPowerSchedOnce") }) : t("hostPowerSchedTitle"))}" aria-label="${escapeHtml(t("hostPowerSchedTitle"))}">${CaravanIcon.html("shutdown")}</button>`;
      // The machine's llama.cpp build left the header for the caravan's strip
      // (2026-09-27, the operator's move); its power stays here.
      const verChip = `<span class="node-power-ctl">${rebootBtn}${powerSchedBtn}${powerOffBtn}</span>`;
      const servers = (n.servers || []);
      // A page of one machine has nothing to fold it away for.
      const collapsed = !machinePage && NodeFold.collapsed.has(n.id);
      // When collapsed, keep a left-edge rail of cable anchors (one per server)
      // so proxy cables stay attached.
      let bodyHtml;
      let machineSide = "";
      if (collapsed) {
        // Each cell by its name (CellName) and its id, as its card has them: it was its port here until a cell held one only while
        // it runs.
        const rail = servers.map((s) => {
          const phase = s.phase || (s.status && s.status.phase) || "running";
          const cls = phase === "running" ? "running" : (phase === "stopped" || phase === "reserved" ? "" : "loading");
          const name = new CellName(s).title;
          return `<span class="node-rail-input" title="${escapeHtml(name)}">
            <span class="topology-handle server-input ${cls}" data-topology-llama-input="1" data-cell-id="${escapeHtml(String(s.cellId || ""))}" data-llama-host="${escapeHtml(topologyServerUpstreamHost(s, n))}"></span>
            <code>${escapeHtml(name)}</code></span>`;
        }).join("");
        bodyHtml = `<div class="node-rail">${rail || `<span class="topology-muted" style="font-size:11px">${escapeHtml(t("topologyNoServers"))}</span>`}</div>`;
      } else {
        const filter = NodeEngines.nodeCellFilter(n, servers);
        const launchers = machinePage ? "" : NodeLaunchers.nodeLaunchersHtml(n, servers);
        // A machine's page has the map of its memory over the list (machine-head.js): its builder hears what each card says of its
        // cell — its name, its window, its stop — for the panel of the cell chosen on the map.
        const picks = machinePage ? new Map() : null;
        const serversHtml = servers.length
          ? servers.map((s) => ServerCard.html(n, s, { fold: true, only: machinePage ? "" : filter.chosen, picks })).join("")
          : "";
        if (picks) {
          // The launch being built on this page, for the model picked there, is told as a cell that stands, so the map lays it as it lays one
          // (machine-build.js).
          MACHINE_BUILD.follow({ name: MACHINE_MODELS.picked }, n.id);
          const launch = MACHINE_BUILD.launch();
          if (launch && MACHINE_BUILD.server() && !picks.has(MachineBuild.KEY)) picks.set(MachineBuild.KEY, LaunchFacts.of(launch, n));
          MACHINE_PICK.know(picks);
          // The page is being written now: the path of the assembly a link opened is there to be brought into the window a step later.
          if (CELL_DETAILS.arrive(n, picks, MACHINE_BUILD)) queueMicrotask(() => MACHINE_BUILD.bringPath());
        }
        // The machine this controller runs on carries its Server stats (CPU,
        // RAM, network, disk, processes — the controller's own monitor, mounted,
        // not rebuilt) under a "Servers" toggle.
        const statsHere = !!n.controllerMachine;
        const statsOpen = localStorage.getItem("topologyCtrlServerStatsOpen") === "1";
        const serversSubtitle = statsHere
          ? `<button class="node-subtitle node-subtitle-toggle" type="button" data-ctrl-stats-toggle aria-expanded="${statsOpen ? "true" : "false"}">${escapeHtml(t("topologyServersHead"))} <span class="node-subtitle-caret">${statsOpen ? CaravanIcon.html("down") : CaravanIcon.html("right")}</span><span class="node-subtitle-hint">${escapeHtml(t("topologyNodeServerCharts"))}</span></button>`
          : `<div class="node-subtitle">${escapeHtml(t("topologyServersHead"))}</div>`;
        const serverStatsSlot = statsHere ? `<div class="node-ctrl-server-stats" data-ctrl-server-stats${statsOpen ? "" : " hidden"}></div>` : "";
        // The machine's eye over its cells, beside the list's title. The count is
        // read off the marks the cells left, so it is the rule's own answer.
        const eye = new CellEye({
          hostId: n.id, on: CARD_FOLD.hidesIdle(n.id), hidden: (serversHtml.match(/data-cell-hidden-by="idle"/g) || []).length,
        }).html();
        // Between what can be started and what is made (2026-09-27, the
        // operator's ask): the caravan, the engines and their shelves above,
        // the machine's cells — their chips and their lines — below.
        const divider = `<div class="node-cells-divider" role="separator"><span>${escapeHtml(t("cellsDividerLabel"))}</span></div>`;
        if (machinePage) {
          // The machine's own page (variant В): its map and its bench in its head, and at their right the column of its engines,
          // its model disk, the incidents and its activity (machineSideHtml, 1.3.636) — the controller machine's server stats
          // there too, under their switch. Its list of cells keeps only their windows — the lines are not drawn (machine.css), a cell
          // in trouble's neither (1.3.653) — and no title, chips, eye or engines of its own.
          const statsSwitch = statsHere
            ? `<button class="node-subtitle node-subtitle-toggle" type="button" data-ctrl-stats-toggle aria-expanded="${statsOpen ? "true" : "false"}">`
              + `${escapeHtml(t("topologyNodeServerCharts"))} <span class="node-subtitle-caret">${statsOpen ? CaravanIcon.html("down") : CaravanIcon.html("right")}</span></button>` : "";
          machineSide = MachineLane.machineSideHtml(n, servers, `${statsSwitch}${serverStatsSlot}`);
          bodyHtml = `<div class="node-body machine-cells"><div class="node-servers">${serversHtml}</div></div>`;
        } else {
          const serversHead = `<div class="node-servers-head">${serversSubtitle}${launchers}${divider}${filter.html()}${eye}</div>`;
          bodyHtml = `<div class="node-body">
          <div class="node-servers">${serversHead}${serversHtml}${serverStatsSlot}</div>
          ${MachineLane.nodeComputeHtml(n)}
        </div>`;
        }
      }
      // A machine card is a real grouping of controls that belong together, and
      // nothing said so: a screen reader user walked into two dozen buttons with
      // no announcement of which machine any of them acts on. role="group" and
      // not the <section>'s implicit region — a landmark per machine would bury
      // the five that describe the page itself, and these are repeated items
      // inside one of those, not sections of the page.
      //
      // The name is assembled from what the header already shows: the role word
      // (translated), the machine's own name, and its address. Capitalised
      // because it opens a phrase; harmless where a script has no case.
      const _roleWord = HostWords.nodeRoleWord(n);
      const _groupName = HostWords.nodeGroupName(n);
      // A machine's place in the operator's order (server-order.js) — Routing's Models column reads
      // it — and the controls that move it lead its head.
      const orderKey = ServerOrder.key("node", n.id);
      if (machinePage) {
        const head = MachineLane.machineHeadOf(n, { side: machineSide });
        return `
      <section class="node-card machine-page ${n.online ? "online" : "offline"}" data-node-id="${escapeHtml(n.id)}"
               role="group" aria-label="${escapeHtml(_groupName)}">
        ${head.html()}
        ${bodyHtml}
      </section>`;
      }
      return `
      <section class="node-card ${n.online ? "online" : "offline"} ${collapsed ? "collapsed" : ""}" data-node-id="${escapeHtml(n.id)}"${SERVER_ORDER.attrs(orderKey)}
               role="group" aria-label="${escapeHtml(_groupName)}">
        <header class="node-head">
          ${SERVER_ORDER.controls(orderKey, n.name || n.id)}
          <button class="node-collapse" type="button" data-node-collapse="${escapeHtml(n.id)}" title="${escapeHtml(collapsed ? t("expand") : t("collapse"))}" aria-expanded="${collapsed ? "false" : "true"}">${collapsed ? CaravanIcon.html("right") : CaravanIcon.html("down")}</button>
          <span class="node-dot ${n.online ? "on" : "off"}"></span>
          <strong>${escapeHtml(n.name || n.id)}</strong>
          <span class="node-role">${escapeHtml(_roleWord)}</span>
          ${n.ip ? `<span class="topology-muted">${escapeHtml(n.ip)}</span>` : ""}
          ${HostWords.scoutOldChipHtml(n)}
          ${ModelCacheLine.of(n).diskChipHtml()}
          ${verChip}
          ${collapsed ? `<span class="node-meta">${servers.length} srv · ${(n.gpus||[]).length} GPU</span>` : ""}
          <span style="flex:1"></span>
          <span class="node-meta" data-live-nodemeta>${escapeHtml(n.platform || "")}</span>
          ${HostWords.scoutDisconnectBtnHtml(n)}
        </header>
        ${HostWords.hostSilenceHtml(n)}
        ${bodyHtml}
      </section>`;
    }).join("");

    // No machine yet: nothing is drawn — "+ Add scout" under the lane says what to do. A muted
    // "no nodes" above it read as leftover debug text (2026-10-08).
    return sections;
  }
}
