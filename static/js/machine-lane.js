import { BOARD_CLOCK } from "./board-clock.js";
import { BoardView } from "./board-view.js";
import { MACHINE_PICK, MachineHead, MachineMap, MachineSide } from "./machine-head.js";
import { MachineCpu } from "./machine-cpu.js";
import { MachineHeat } from "./machine-heat.js";
import { MACHINE_PLAN } from "./machine-plan.js";
import { MACHINE_BUILD } from "./machine-build.js";
import { MACHINE_MODELS } from "./machine-models.js";
import { CellCalls } from "./cell-call.js";
import { CellOutput } from "./cell-output.js";
import { nodeTelemetryRowsHtml } from "./charts.js";
import { lang, t } from "./i18n.js";
import { CELL_STOP_HOLD, _reservingCells, topologyHost } from "./remote-cells.js";
import { EngineGate } from "./engine-gate.js";
import { state, topology, ui } from "./state.js";
import { runnerRegistry } from "./llama-edit.js";
import { ModelCacheLine } from "./model-cache.js";
import { ModelDisk } from "./model-disk.js";
import { ON_DEMAND } from "./on-demand-view.js";
import { cellRunnerId } from "./model-jobs.js";
import { escapeHtml } from "./utils.js";
import { CellName } from "./cell-name.js";
import { CellPlace } from "./cell-place.js";
import { HostWords } from "./host-words.js";
import { NodeGpu } from "./node-gpu.js";
import { NodeLaunchers } from "./node-launchers.js";

/**
 * The lane of machines and a machine's own page: its compute row, its head, its side and the view the page is drawn from.
 */
export class MachineLane {
  // Returns the node-grouped HTML for the Llama Servers lane.
  // A machine's Compute panel: the CPU and its RAM, each GPU, the history charts. One drawing for the
  // machine's own window (nodesLaneHtml) and its glance on the main board (machinesLaneHtml); the live
  // patch (topology-render.js, syncTopologyLive) finds its hooks in either.
  static nodeComputeHtml(n) {
    // A machine waiting for its first report since the controller started has no figure yet: its load, its RAM in use, its
    // cards' memory and heat live in memory alone and come with that report (issue #105). Said in words — a CPU at 0% or a
    // card with nothing on it would be an idle machine drawn where an unknown one is.
    if (n?.waiting) {
      return `<div class="node-gpus"><div class="node-subtitle">${escapeHtml(t("topologyGpusSection"))}</div>`
        + `<div class="topology-muted" data-t="node-compute-waiting" style="font-size:12px">${escapeHtml(t("nodeComputeWaiting"))}</div></div>`;
    }
    const servers = n.servers || [];
    // Cells that run on this host WITHOUT touching a GPU (n-gpu-layers 0,
    // command cells): no card's figures say they are there, so this line is the board's
    // only trace of them — which is why they keep their names while the GPU rows lost
    // theirs (issue #188): taking this line too would leave a running CPU cell with no
    // sign anywhere on the board. Named by CellName, not by a port: a cell holds
    // one only while it runs.
    const cpuCells = servers.filter((srv) => {
      const ph = srv.phase || (srv.status && srv.status.phase) || "";
      // Same rule as the card's chip: a GPU-pinned cell is never a CPU cell,
      // even in the window where it holds no VRAM yet.
      // Nor is a cell in an engine: its own process holds no model.
      return ph === "running" && !(srv.gpuIndexes || []).length && !CellPlace.pinnedToGpu(srv) && !CellName.engineOf(srv);
    }).map((srv) => new CellName(srv).title);
    // The processor's row leads the panel, always drawn, so a machine's CPU and RAM show even with no cell on its processor: the load in
    // its head, the RAM as a line of its own with its word, its bar and its figures, then the cells that run on the processor, when any
    // do. The row, its words and its live patch are one class's (machine-cpu.js; issue #82: the RAM's bar stood under "CPU 0.9%").
    const cpuRowHtml = MachineCpu.of(n).rowHtml(cpuCells);
    // CPU first, then the GPUs (swapped on request — the CPU/RAM summary now
    // lives here, so it leads).
    const gpusHtml = cpuRowHtml + ((n.gpus || []).length
      ? n.gpus.map((g) => NodeGpu.nodeGpuRowHtml(n, g)).join("")
      // The reason outranks a dash: "no cards" and "can't ask a card" are
      // different messages, and the second one names what to fix (after a
      // driver update, that's "needs a reboot", while the card is right
      // there).
      : `<div class="topology-muted" style="font-size:12px"${n.gpuError ? ` title="${escapeHtml(n.gpuError)}"` : ""}>${escapeHtml(n.gpuError || t("topologyNoGpu"))}</div>`);
    return `<div class="node-gpus"><div class="node-subtitle">${escapeHtml(t("topologyGpusSection"))}</div>${NodeLaunchers.nodeDriverWarningsHtml(n)}${gpusHtml}${nodeTelemetryRowsHtml(n)}</div>`;
  }

  // A machine's window that has no machine to show: the board does not have this one (forgotten,
  // never added), or the window names none. Said, with the way back — an empty window read as
  // "still loading".
  static machineMissingHtml(id) {
    const said = String(id || "") ? t("machineNotOnBoard", { id: String(id) }) : t("machineNotNamed");
    return `<div class="machine-missing" data-t="machine-missing">${escapeHtml(said)}`
      + ` <a href="/board" data-t="machine-missing-back">${escapeHtml(t("machineBackToBoard"))}</a></div>`;
  }

  // The main board's machines (the owner, 2026-10-11): each one as its load at a glance — its head and
  // its Compute panel. A click on the card opens the machine's own window (main.js; the owner,
  // 2026-10-12: no "↗ Open" button, the card itself opens), which holds the rest: its servers,
  // engines, models and cells, the card the main board used to show whole, the machine's system (in a
  // column of the board's one width the head had no room for it) and the scout's ✕ — letting a machine
  // go is done in its window, not on its glance. The machine's name is the card's link, for the
  // keyboard and a click with a modifier.
  static machinesLaneHtml() {
    if (!topology) return "";
    return (topology.nodes || []).map((n) => {
      const name = String(n.name || n.id);
      const id = escapeHtml(String(n.id));
      const opens = escapeHtml(t("machineOpenTitle", { name }));
      return `
      <section class="node-card machine-glance ${n.online ? "online" : "offline"}" data-node-id="${id}" data-t="machine-glance" data-t-id="${id}"
               role="group" aria-label="${escapeHtml(HostWords.nodeGroupName(n))}" title="${opens}">
        <header class="node-head">
          <span class="node-dot ${n.online ? "on" : "off"}"></span>
          <a class="machine-name" href="${escapeHtml(BoardView.url(n.id))}"
             data-machine-open="${id}" data-t="machine-open" data-t-id="${id}">${escapeHtml(name)}</a>
          <span class="node-role">${escapeHtml(HostWords.nodeRoleWord(n))}</span>
          ${n.ip ? `<span class="topology-muted">${escapeHtml(n.ip)}</span>` : ""}
          ${HostWords.scoutOldChipHtml(n)}
          ${ModelCacheLine.of(n).diskChipHtml()}
          ${MachineHeat.of(n).html()}
        </header>
        ${HostWords.hostSilenceHtml(n)}
        <div class="node-body">${MachineLane.nodeComputeHtml(n)}</div>
      </section>`;
    }).join("");
  }

  /** The head of a machine's page (machine-head.js) with what only this module knows: who holds a card besides the cells, how long a
   *  silent machine has been silent, whether a cell is being reserved here. One place for both its drawings — the page's, with its
   *  side column (`side`, machineSideHtml), and the live patch's (topology-render.js), which keeps the column as drawn. */
  /** Machine `n` as its page reads it: a cell whose stop is under way is "stopping", holding what its machine has not freed yet, until the
   *  board's stop hold lets it go (remote-cells.js CellStopHold, cell-stop.js CellStop; issue #124) — the head, the plan's wait and the check
   *  for a running copy read one phase. Its RAM is its own piece by the facts the map's RAM lane goes by (MACHINE_PICK.cells), and what the
   *  scout names on a card is the map's own (`gpuOutsideOwners`). */
  static machinePageView(n) {
    return n && CELL_STOP_HOLD.over(n, { phase: (s) => MachineMap.phase(s), owners: NodeGpu.gpuOutsideOwners,
                                         keepsRam: (s) => !!MACHINE_PICK.cells.get(MachineMap.idOf(s))?.fit?.keepsRam });
  }

  static machineHeadOf(n, { side = "" } = {}) {
    // The launch being built on this machine's page (machine-build.js), for the model picked there: a cell that stands under the builder's
    // key, laid by the map as one. No cell of the machine is under that key — a cell's id is the controller's, given when its Start makes
    // it — so it stands until the builder lets it go.
    MACHINE_BUILD.follow({ name: MACHINE_MODELS.picked }, n.id);
    const view = MachineLane.machinePageView(n);
    // A cell that stands and is shown nowhere but in its dashes goes, and a plan of it with it (issue #130): a stopped assembly of the model
    // picked before, once another is picked. A cell in error chosen from the band's count stays while the launch block shows it (issue #95), and
    // so does a plan whose start is under way: that start goes on.
    const shown = { model: MACHINE_MODELS.picked, inspected: MACHINE_BUILD.inspected };
    if (MACHINE_PICK.unseen(view, MACHINE_PICK.cellId, shown)) MACHINE_PICK.letGo();
    if (MACHINE_PLAN.on && !MACHINE_PLAN.busy && MACHINE_PICK.unseen(view, MACHINE_PLAN.cellId, shown)) MACHINE_PLAN.clear();
    const launch = MACHINE_BUILD.server();
    // A plan whose cell started, stopped or left since it was laid means nothing any more.
    if (MACHINE_PLAN.on && !MACHINE_PLAN.validFor(n, (s) => MachineMap.phase(s), launch)) MACHINE_PLAN.clear();
    return new MachineHead(view, {
      owners: NodeGpu.gpuOutsideOwners, age: HostWords.hostAgeText, reserving: _reservingCells.has(String(n.id)),
      oldScout: HostWords.scoutOldChipHtml(n),
      cells: MACHINE_PICK.cells, chosen: MACHINE_PICK.cellId, side, plan: MACHINE_PLAN, launch,
      // The groups beside the lanes are drawn from the reading the polling holds, together with the state of the operator's controls.
      groups: ON_DEMAND.list(n),
      // The runs and the stops of its assemblies are timed by the controller, and so is how long ago they were.
      when: { lang, now: BOARD_CLOCK.now() * 1000 },
      // What each cell answers now: its server's count and speed, and the requests waiting in its model's queue, by the monitor's rows.
      calls: CellCalls.of(n.servers, { agents: ui.latestSystemMonitor?.latest?.agentProxies?.agents ?? null, pools: topology?.pools,
                                       outputOf: (cellId) => CellOutput.of(cellId), now: Date.now(),
                                       rowOf: (server) => runnerRegistry().find((r) => r.id === cellRunnerId(server?.slotConfig || {})) || null }),
      // The launch builder's engines: the registry the runner tabs read, and the machine's gate of each engine (issues #223, #760), as the
      // form's tabs ask it. No rule of which file an engine takes (issue #720): an engine ID is refused by no file's name.
      runners: { rows: runnerRegistry(), gate: (row) => EngineGate.takes(topologyHost(n.id), row, { ok: true }) },
      library: { rows: state.models, artifacts: state.artifacts, ratings: topology?.modelRatings, engineRows: MACHINE_MODELS.engineRows },
    });
  }

  /** The machine's model cache, charts and, on the controller's page, its own server stats. */
  static machineSideHtml(n, servers, stats = "") {
    const side = new MachineSide({
      warnings: `${NodeLaunchers.nodeDriverWarningsHtml(n)}${NodeLaunchers.nodeMemorySqueezeHtml(servers)}`,
      disk: ModelDisk.of(n, MACHINE_MODELS.picked, ui.accountRole === "admin").html(),
      activity: nodeTelemetryRowsHtml(n, { cards: false }),
      stats,
      machine: n.name || n.id,
    });
    return side.html();
  }
}
