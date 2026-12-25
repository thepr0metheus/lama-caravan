import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
// Render orchestration: renderAll/renderTopology, structure fingerprint, live sync.
import { BOARD_VIEW } from "./board-view.js";
import { CARD_FOLD } from "./card-fold.js";
import { CELL_CHAT } from "./cell-chat.js";
import { CELL_DETAILS } from "./cell-details-control.js";
import { CellError } from "./cell-error.js";
import { CellMemory } from "./cell-memory.js";
import { CellSlots } from "./cell-slots.js";
import { CellSpeed } from "./cell-speed.js";
import { CELL_LOG } from "./cell-log.js";
import { CELL_SETTINGS } from "./cell-settings.js";
import { ClientLlamaUpdate } from "./client-llama-update.js";
import { drawTopologyCables, topologyAccentStyle } from "./cables.js";
import { _cvDrag, bindCanvasInteractions, drawCanvasConnectors } from "./canvas.js";
import { drawNodeTelemetry, drawTopologyGpuHistory } from "./charts.js";
import {
  renderPoolStepDialog,
  renderTopologyCloudAccountModal,
  renderTopologyCloudPicker,
  renderTopologyCloudProviders,
} from "./cloud.js";
import { CONSUMER_CARDS, ConsumerCards } from "./consumers.js";
import { appConfirmTyped } from "./dialogs.js";
import { applyLanguage, applyTheme, lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { CellNote } from "./cell-note.js";
import { ModelCacheLine } from "./model-cache.js";
import { ModelDisk } from "./model-disk.js";
import { ScoutRelease } from "./scout-release.js";
import { MachineCpu } from "./machine-cpu.js";
import { MachineHeat } from "./machine-heat.js";
import { TopologyAsk } from "./topology-ask.js";
import { MACHINE_HEAD_LIVE, MachinePanes } from "./machine-head.js";
import { MACHINE_MODELS } from "./machine-models.js";
import { MACHINE_BUILD } from "./machine-build.js";
import { MACHINE_DRAG } from "./machine-plan.js";
import { ModelCopy, ModelLoad } from "./model-copy.js";
import { StartStrip } from "./start-strip.js";
import { MODEL_LIST } from "./model-list.js";
import { fetchProxyDailyStats } from "./model-meta.js";
import { formatTps, startTopologyMonitor, stopTopologyMonitor } from "./polling.js";
import {
  CELL_FORM,
  editRouteContext,
  _pendingCellActions,
  _stoppingCells,
  bindServerSlotControls,
  actOnEngineButton,
  reserveEngineButton,
  serveEngineButton,
  deleteTopologyClientAgent,
  openHostPowerScheduleModal,
  remoteStartupInFlight,
  renderNvidiaSmiSourceButtons,
  startRemoteStartWatch,
  disconnectScout,
  editRouteModel,
  editRouteWait,
  setRouteContextPrefer,
  setRouteModelLock,
} from "./remote-cells.js";
import { POOL_BOARD } from "./pool-board.js";
import { PROVIDER_GLANCES } from "./provider-glances.js";
import { renderTopologyRouterCard, renderTopologyRouterDetail, setEngineModelExposed } from "./routers.js";
import { SERVER_ORDER } from "./server-order.js";
import { SETTINGS_HANDS } from "./settings-hands.js";
import { StageParts } from "./stage-parts.js";
import { state, topology, TOPOLOGY_READINGS, ui } from "./state.js";
import { SUSPECT_BANNER } from "./suspect-banner.js";
import {
  renderKnownProblems,
  renderProjectGitBranch,
  renderSectionTips,
} from "./system-panels.js";
import {
  drawRouteTokenHistory,
  refreshTopologyActivityState,
  topologyRouteDetailHtml,
  topologyServerGroup,
  topologyStatusPill,
  sortedLaneCards,
  sortedTopologyClients,
} from "./topology-activity.js";
import {
  bindTopologyDragAndDrop,
  topologyPointerDrag,
  topologyRouteDetail,
} from "./topology-dnd.js";
import {
  recalcQueueThresholds,
  renderTopologyRawConfigModal,
  renderTopologyScheduleModal,
  topologyQueuePriorityModalOpen,
} from "./topology-modals.js";
import {
  _collapsedNodes,
  applyNodesViewMode,
  engineRamText,
  engineRunnerOf,
  engineVramText,
  gpuOutsideBar,
  gpuWhoHtml,
  hostAgeText,
  hostPowerTextKey,
  isControllerMachine,
  machineHeadOf,
  machinesLaneHtml,
  mountNodeTelemetry,
  nodesLaneHtml,
  nodeSparklineSvg,
  parkLaneStats,
  toggleCtrlServerStats,
  toggleNodeCollapsed,
  topologyNodesViewOn,
} from "./topology-nodes.js";
import {
  topologyBoardAssignmentsForHost,
  clientLaneAgentCards,
  clientNeedsCaption,
  AGENT_IDLE_HOURS,
  clientIsLive,
} from "./topology-proxies.js";
import { UnreadLists } from "./unread-lists.js";
import { renderUsageStatsModal } from "./usage-stats.js";
import { $, api, escapeHtml, markPageState, toast } from "./utils.js";
export let activeView = "topology";  // Classic retired — Topology is the only view
// Live-render bookkeeping: a full renderTopology() rebuilds the whole DOM (and
// resets animations / drops an in-progress drag), so background refreshes only
// do it when the *structure* changes. Otherwise syncTopologyLive() patches the
// volatile numbers in place. Renders are deferred while the user is interacting.
export let _topologyRenderPending = false;
// Foreign modules defer a render during user interaction through this setter
// (rebinding an imported let throws).
export function markTopologyRenderPending() {
  _topologyRenderPending = true;
}
export let _lastStructureFingerprint = "";
// Perf: skip redundant per-tick DOM work when nothing has changed
export let _lastRuntimePanelHtml = {};       // group -> last-rendered panel HTML (per-server cache)
export function setActiveView(view) {
  // The board is the only view: the classic single-server view went with the
  // controller's own cells in step 6.9 (its two unique panels, llama.cpp
  // build and Known Problems, had already moved to the System page).
  activeView = "topology";
  localStorage.setItem("llamacppAdminView", activeView);
  document.querySelectorAll("[data-view-tab]").forEach((button) => {
    button.classList.toggle("active", button.dataset.viewTab === activeView);
  });
  document.querySelectorAll("[data-view]").forEach((panel) => {
    const active = panel.dataset.view === activeView;
    panel.classList.toggle("active", active);
    panel.hidden = !active;
  });
  if (activeView === "topology") {
    refreshTopology().catch((err) => toast(err.message));
    // Recalc once on topology open. It POSTs and returns the fresh thresholds
    // itself, assigning the same `queueThresholds` the GET did — so the GET
    // that used to run first was fetching a value about to be overwritten by
    // the next line.
    recalcQueueThresholds();
    startTopologyMonitor();
  } else {
    stopTopologyMonitor();
  }
}

// What each lane switch (⊟) has to fold; a lane with nothing to fold hides its switch (card-fold.js).
// The main board draws no cells — they are in the machines' windows (board-view.js) — and its cells'
// switch counted the machines, so it stood there folding nothing (2026-10-11).
export function laneSwitchCounts(top, view = BOARD_VIEW) {
  return {
    clients: (top?.clients || []).reduce((n, c) => n + (c.agents || []).length, 0),
    cells: view.isMachine ? (top?.hosts || []).length : 0,
  };
}

export function renderTopology() {
  if (!topology) return;
  // The order of the server cards rides in the topology the page just got.
  SERVER_ORDER.read(topology);
  // The lane switches live in the page's static header, outside the lanes this
  // repaints; their words still follow the language and the current setting.
  CARD_FOLD.syncSwitches(document, laneSwitchCounts(topology));
  // Park live stat/chart elements back home before any innerHTML rebuild so we
  // never destroy them (they're re-mounted into the controller node below).
  parkLaneStats();
  const updated = topology.time ? Dating.of(lang).clock(topology.time) : "";
  const updatedEl = $("topologyUpdated");
  if (updatedEl) updatedEl.textContent = updated ? `${t("topologyUpdatedLabel")} ${updated}` : "";

  const clients = sortedTopologyClients(topology.clients || []);
  const clientsEl = $("topologyClients");
  // The lane is one flat list of cards — an agent or a client's caption —
  // ordered live-first and by name (sortedLaneCards), not client by client: a
  // client with ten agents would otherwise keep its quiet ones among the live
  // ones. A card still shows its client by the accent colour it carries.
  //
  // Only clients: the operator's records. The machine a scout reports is a
  // node in the model-servers lane (docs/scout-split.md); the host card that
  // stood here, with the machine's CPU, GPUs and silence, told about the
  // machine and was read as the client.
  const laneCards = [];
  clients.forEach((client) => {
    const assignments = topologyBoardAssignmentsForHost(client.id);
    const displayName = client.name || client.id;
    const caption = clientNeedsCaption((client.agents || []).length) ? `
      <div class="client-caption" data-t="board-client-caption" data-t-id="${escapeHtml(client.id || "")}">
        <strong>${escapeHtml(displayName)}</strong>
        <button class="client-rename-btn" type="button" title="${escapeHtml(t("trTitleSetName"))}"
          data-client-rename="${escapeHtml(client.id)}" data-client-name="${escapeHtml(displayName)}">${CaravanIcon.html("edit")}</button>
      </div>` : "";
    if (caption) laneCards.push({ live: clientIsLive(client), name: displayName, html: caption });
    clientLaneAgentCards(client, assignments).forEach((card) => laneCards.push({ live: !card.idle, name: card.name, html: `
      <article class="topology-card agent-card${card.idle ? " idle" : ""}" data-t="board-agent-card"
               data-t-id="${escapeHtml(client.id || "")}"
               data-client-id="${escapeHtml(client.id || "")}"
               data-agent-id="${escapeHtml(card.agentId || "")}"${card.idle ? `
               title="${escapeHtml(t("agentIdleTip", { hours: String(AGENT_IDLE_HOURS) }))}"` : ""}
               style="${escapeHtml(topologyAccentStyle(client.id || displayName))}">${card.html}</article>` }));
  });
  // The consumers of the entry first, under the address they are given (consumers.js), in the clients' file both; the client records of the old kind after them.
  if (clientsEl) {
    const old = clients.length ? sortedLaneCards(laneCards).map((card) => card.html).join("") : "";
    const none = !old && !ConsumerCards.of(topology).length;
    clientsEl.innerHTML = new UnreadLists(topology).over("clients", CONSUMER_CARDS.laneHtml(topology, { others: Boolean(old) }) + (none
      ? `<article class="topology-card"><div class="topology-muted">${t("topologyClientsWaiting", {}, true)}</div></article>` : "")) + old;
    CONSUMER_CARDS.bind(clientsEl);
  }

  $("topologyProxies").innerHTML = [
    renderUsageStatsModal(),
    renderTopologyRawConfigModal(),
    renderPoolStepDialog(),
    renderTopologyCloudPicker(),
    renderTopologyCloudAccountModal(),
    topologyRouteDetailHtml(),
    // Routing page is the pools' board (pool-board.js; the owner, 2026-10-12): clients, pools
    // and models joined by cables. The main board keeps its router card.
    window.ROUTER_STANDALONE ? POOL_BOARD.html(topology) : renderTopologyRouterDetail(),
    renderTopologyScheduleModal(),
    // Routing layer: a single router. The proxy is the client's
    // primary/fallback row (left); its handle drags to the router input.
    window.ROUTER_STANDALONE ? ""
      : `<div class="router-stack">${(topology.routers || []).filter((s) => s.id === "router:default").map(renderTopologyRouterCard).join("")}</div>`,
  ].join("");
  if (window.ROUTER_STANDALONE) POOL_BOARD.mount($("topologyProxies"));

  applyNodesViewMode();
  // The main board shows each machine at a glance; a machine's own window, its whole card
  // (board-view.js; the owner, 2026-10-11).
  const llamaServersEl = $("topologyLlamaServers");
  // One engine editor stands in a build's Settings tab while that tab holds it (cell-settings.js, issue #197): the drawing may replace the host around
  // it, and the node — one, moved, never copied — goes back into it before the lists stand where they were scrolled to (#750).
  if (llamaServersEl) MachinePanes.replace(llamaServersEl, BOARD_VIEW.isMachine ? nodesLaneHtml(BOARD_VIEW.machine) : machinesLaneHtml(), () => CELL_SETTINGS.mounted());
  if (BOARD_VIEW.isMachine) {
    MACHINE_MODELS.readOnce();
    // The launch builder's saved sets: read once a page, as the texts of the list are; its shelf where it was swiped to, its ends said.
    MACHINE_BUILD.readOnce();
    MACHINE_BUILD.mounted(document);
    // The row of a model picked off the list — an assembly pressed on the rack, a link — in the list's sight, its pane alone (issue #152).
    MACHINE_MODELS.mounted(document);
    // The rack's figures and little charts come with the drawing, not with the next tick of the monitor.
    drawNodeTelemetry();
  }
  // The cloud providers under the machines, each at a glance (provider-glances.js; the owner,
  // 2026-10-12). A machine's own window has none.
  if (!BOARD_VIEW.isMachine) PROVIDER_GLANCES.mount($("boardProviderCards"), topology, { after: drawTopologyCables });
  if (BOARD_VIEW.isMachine) {
    // The window is named after its machine, in the tab and in the page's head: "Main board" there
    // would say the wrong page.
    // A window for a machine the board does not have keeps the name its address asked for.
    const shown = (topology.nodes || []).find((n) => String(n.id) === BOARD_VIEW.machine);
    const name = String(shown ? (shown.name || shown.id) : BOARD_VIEW.machine);
    const title = document.querySelector(".page-title");
    if (name) {
      document.title = `${name} — Lama Caravan`;
      if (title) { title.removeAttribute("data-i18n"); title.textContent = name; }
    }
  }
  mountNodeTelemetry();  // relocate live controller charts into the controller node
  // The limit and the switch on the route's context line, edited in place.
  document.querySelectorAll("[data-route-ctx]").forEach((chip) => {
    chip.addEventListener("click", (e) => {
      e.stopPropagation();
      editRouteContext(chip.dataset.ctxHost, chip.dataset.ctxAgent, chip.dataset.ctxRole,
                       chip.dataset.ctxValue, !!chip.dataset.ctxPrefer);
    });
  });
  // The row underneath opens the route detail on click; a click on the switch
  // or its caption must not — the label swallows both.
  document.querySelectorAll("[data-route-ctx-prefer-label]").forEach((label) => {
    label.addEventListener("click", (e) => e.stopPropagation());
    label.addEventListener("keydown", (e) => e.stopPropagation());
  });
  document.querySelectorAll("[data-route-ctx-prefer]").forEach((box) => {
    box.addEventListener("change", () => {
      setRouteContextPrefer(box.dataset.ctxHost, box.dataset.ctxAgent, box.dataset.ctxRole,
                            box.dataset.ctxValue, box.checked);
    });
  });
  document.querySelectorAll("[data-route-wait]").forEach((chip) => {
    chip.addEventListener("click", (e) => {
      e.stopPropagation();
      editRouteWait(chip.dataset.waitProxy, chip.dataset.waitValue);
    });
  });
  document.querySelectorAll("[data-route-model]").forEach((chip) => {
    chip.addEventListener("click", (e) => {
      e.stopPropagation();
      editRouteModel(chip.dataset.modelHost, chip.dataset.modelAgent, chip.dataset.modelRole,
                     chip.dataset.modelValue, !!chip.dataset.modelAuto);
    });
  });
  // The lock on the name: same record, a second decision. The name travels
  // along with it — the server accepts both fields at once, and a missing
  // one means "clear".
  document.querySelectorAll("[data-route-model-lock]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      setRouteModelLock(btn.dataset.modelHost, btn.dataset.modelAgent, btn.dataset.modelRole,
                        btn.dataset.modelValue, !btn.dataset.modelAuto);
    });
  });
  // Create a client by hand — a button in the lane's header.
  const addClientBtn = document.getElementById("topologyClientAddBtn");
  if (addClientBtn && !addClientBtn.dataset.bound) {
    addClientBtn.dataset.bound = "1";
    addClientBtn.addEventListener("click", () => CONSUMER_CARDS.create());
  }
  // Delete an agent: the record, its route settings; its ports stay free.
  document.querySelectorAll("[data-agent-delete-client]").forEach((btn) => {
    btn.addEventListener("click", (e) => { e.stopPropagation();
      deleteTopologyClientAgent(btn.dataset.agentDeleteClient, btn.dataset.agentDeleteId); });
  });
  // Keep polling if a remote server is mid-startup (e.g. page reloaded during
  // a download) even when no client-side placeholder initiated it.
  if (remoteStartupInFlight()) startRemoteStartWatch();

  // The GPUs of the machines whose scouts answer — the controller's own
  // machine among them (its own GPU cards, with the legacy logs modal, went
  // with its cells in step 6.9). They are the hosts' (topology.hosts), not the
  // clients': a client is the operator's record and has no hardware of its own.
  const remoteGpuCards = [];
  for (const host of (topology?.hosts || [])) {
    if (host.state !== "online") continue;
    for (const gpu of (host.gpus || [])) {
      if (!gpu.name) continue;
      const used  = MachineSize.pageMiB(gpu.memoryUsedMiB);
      const total = MachineSize.pageMiB(gpu.memoryTotalMiB);
      const util  = gpu.utilizationGpuPct ?? 0;
      const temp  = gpu.temperatureC ?? "n/a";
      const cname = escapeHtml(host.name || host.id || "");
      remoteGpuCards.push(`
        <article class="topology-card gpu-card" style="opacity:.9">
          <div class="topology-card-head">
            <strong>${cname}</strong>
            ${topologyStatusPill(`${util}%`)}
          </div>
          <div class="topology-model">${escapeHtml(gpu.name || "GPU")}</div>
          <div class="topology-meta">
            <span>VRAM ${used} / ${total}</span>
            <span>${escapeHtml(String(temp))}C</span>
            <span class="topology-muted" style="font-size:11px">remote</span>
          </div>
        </article>`);
    }
  }

  const gpusEl = $("topologyGpus");
  if (gpusEl) gpusEl.innerHTML = remoteGpuCards.join("") ||
    `<article class="topology-card"><div class="topology-muted">${escapeHtml(t("topologyNoGpusDetected"))}</div></article>`;
  renderTopologyCloudProviders();
  // The cloud lane skips a repaint when nothing in it changed, and its cards keep the
  // place they were drawn with: a new order puts them where it says.
  SERVER_ORDER.apply();
  bindTopologyDragAndDrop();

  // No machine-wide stop door is bound here (2026-11-08): `[data-llama-stop]` and `[data-node-stop]` posted {hostId}, which the
  // controller reads as a stop of every cell of the machine, and nothing draws them; a cell is stopped by its own ⏹ (data-cell-id).
  // Node collapse/expand
  $("topologyLlamaServers")?.querySelectorAll("[data-node-collapse]").forEach((btn) => {
    btn.addEventListener("click", () => toggleNodeCollapsed(btn.dataset.nodeCollapse));
  });
  // A machine's eye: hide its cells that are not running, or show them again.
  $("topologyLlamaServers")?.querySelectorAll("[data-cell-eye]").forEach((btn) => {
    btn.addEventListener("click", () => {
      CARD_FOLD.toggleHideIdle(btn.dataset.cellEye);
      renderTopology();
    });
  });
  // A machine's chips: all its cells, or only the ones one launcher runs.
  $("topologyLlamaServers")?.querySelectorAll("[data-cell-filter]").forEach((btn) => {
    btn.addEventListener("click", () => {
      CARD_FOLD.setLauncher(btn.dataset.cellFilter, btn.dataset.cellFilterId || "");
      renderTopology();
    });
  });
  // A model of an engine with no cell yet: "+" makes its cell (variant B).
  // The "+" stands over the chips, under any of them: a chip that would hide
  // the new cell gives way to its engine's, so the cell is seen as it comes.
  $("topologyLlamaServers")?.querySelectorAll("[data-engine-reserve]").forEach((btn) => {
    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      CARD_FOLD.reveal(btn.dataset.engineReserve, btn.dataset.engineKind);
      reserveEngineButton(btn);
    });
  });
  // A model of an engine with no cell: unload it or delete its files (step 3).
  $("topologyLlamaServers")?.querySelectorAll("[data-engine-act]").forEach((btn) => {
    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      actOnEngineButton(btn);
    });
  });
  // An engine's server itself, its strip's switch: start it or stop it (step 3г).
  $("topologyLlamaServers")?.querySelectorAll("[data-engine-serve]").forEach((btn) => {
    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      serveEngineButton(btn);
    });
  });
  // A model an engine serves as a router output: stop that (the board makes no new ones).
  $("topologyLlamaServers")?.querySelectorAll("[data-engine-expose]").forEach((btn) => {
    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      btn.disabled = true;
      setEngineModelExposed(btn.dataset.engineExpose, btn.dataset.engineKind, btn.dataset.engineModel,
        btn.dataset.engineExposed !== "1");
    });
  });
  // A machine's one ✕: let go of its scout, or forget a silent one.
  $("topologyLlamaServers")?.querySelectorAll("[data-scout-disconnect]").forEach((btn) => {
    btn.addEventListener("click", () => disconnectScout(btn.dataset.scoutDisconnect));
  });
  // The controller machine's node: "Servers" header toggles the mounted
  // Server stats slot.
  $("topologyLlamaServers")?.querySelectorAll("[data-ctrl-stats-toggle]").forEach((btn) => {
    btn.addEventListener("click", () => toggleCtrlServerStats(btn));
  });
  // Client nodes: update llama.cpp on the client to the controller's commit
  // (or to the latest release when the controller has none — the confirm
  // window says which). The scout runs it as a background job; its heartbeat
  // flips the chip to a "building…" indicator on the next topology poll.
  ClientLlamaUpdate.bind($("topologyLlamaServers"));
  // A machine's model cache: how many of the last models it keeps (scout 2.34+), and the files in it that the scout did not download.
  ModelCacheLine.bind($("topologyLlamaServers"), refreshTopology);
  CellNote.bind($("topologyLlamaServers"), refreshTopology);
  ScoutRelease.bind($("topologyLlamaServers"));
  // Power-cycle a host. Confirmed with the host's own name TYPED (appConfirmTyped), because
  // the two headers look alike, rebooting the controller takes the board down with it, and
  // every cell of the machine goes with it. Reboot only — nothing here can switch a headless box back on.
  $("topologyLlamaServers")?.querySelectorAll("[data-reboot-host]").forEach((btn) => {
    btn.addEventListener("click", async (event) => {
      event.stopPropagation();
      const hostId = btn.getAttribute("data-reboot-host") || "";
      const isCtrl = isControllerMachine(hostId);
      const ok = await appConfirmTyped(
        t(hostPowerTextKey(hostId, "reboot")).replace("{host}", hostId), hostId,
        { confirmLabel: t("hostRebootOk"), scene: "stop", detail: hostId });
      if (!ok) return;
      try {
        const res = await api("/api/host/reboot", {
          method: "POST", body: JSON.stringify({ hostId }),
        });
        toast(res?.ok ? t("hostRebootIssued").replace("{host}", hostId)
                      : (res?.result?.error || t("hostRebootFailed")));
      } catch (err) {
        // The controller rebooting itself kills this very request: with no answer of its own (`err.data`) that is
        // the expected shape of success. An answer is its refusal, and nothing reboots.
        toast(isCtrl && !err.data ? t("hostRebootIssued").replace("{host}", hostId) : err.message);
      }
    });
  });

  // Power off. Everything about this is one step heavier than reboot, because
  // the board cannot undo it: no button here switches a machine back on, so a
  // wrong click ends with someone walking to the rack. The name is typed here as
  // for a reboot, and the warning stands in the question.
  $("topologyLlamaServers")?.querySelectorAll("[data-poweroff-host]").forEach((btn) => {
    btn.addEventListener("click", async (event) => {
      event.stopPropagation();
      const hostId = btn.getAttribute("data-poweroff-host") || "";
      const isCtrl = isControllerMachine(hostId);
      const ok = await appConfirmTyped(
        t(hostPowerTextKey(hostId, "poweroff")).replace("{host}", hostId) + "\n\n"
          + t("hostPowerOffWarning").replace("{host}", hostId), hostId,
        { confirmLabel: t("hostPowerOffOk"), scene: "stop", detail: hostId });
      if (!ok) return;
      try {
        const res = await api("/api/host/poweroff", {
          method: "POST", body: JSON.stringify({ hostId }),
        });
        toast(res?.ok ? t("hostPowerOffIssued").replace("{host}", hostId)
                      : (res?.result?.error || t("hostPowerOffFailed")));
      } catch (err) {
        // Powering off the controller kills this very request: no answer is
        // the expected shape of success here, exactly as for reboot, and an answer is a refusal.
        toast(isCtrl && !err.data ? t("hostPowerOffIssued").replace("{host}", hostId) : err.message);
      }
    });
  });

  // ⏰ Scheduled poweroff editor.
  $("topologyLlamaServers")?.querySelectorAll("[data-power-schedule-host]").forEach((btn) => {
    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      const hostId = btn.getAttribute("data-power-schedule-host") || "";
      const node = (topology?.nodes || []).find((n) => String(n.id) === hostId);
      openHostPowerScheduleModal(hostId, node?.powerSchedule || {});
    });
  });

  // Stopped-slot Start / remove controls (both classic + node lane)
  bindServerSlotControls($("topologyLlamaServers"));
  // The placement map of the cell whose settings its window edits, drawn from the form into the new Memory tab (cell-settings.js).

  // Refresh source buttons whenever topology re-renders
  renderNvidiaSmiSourceButtons();

  // Invalidate per-tick caches — full DOM was just rebuilt, next tick must re-sync
  _lastRuntimePanelHtml = {};
  ui._lastActivityFingerprint = "";
  ui._lastCloudProvidersKey = "";
  // Record the structure we just rendered so background ticks can tell whether
  // they need another full rebuild or just a live patch.
  _lastStructureFingerprint = topologyStructureFingerprint();
  _topologyRenderPending = false;  // a full render satisfies any deferred refresh
  if (topologyRouteDetail?.port || topologyRouteDetail?.clientIp) drawRouteTokenHistory();
  requestAnimationFrame(drawTopologyCables);
  if (ui.topologyCanvasRouterId) requestAnimationFrame(() => { drawCanvasConnectors(); bindCanvasInteractions(); });
  // Charts are driven by the 1s monitor timer; draw once here for initial render
  drawTopologyGpuHistory();
}

// The board is "ready" for automation the moment its content has rendered ONCE
// — every later refresh is an update, not an arrival. See docs/testability.md.
let _boardRenderedOnce = false;

export async function refreshTopology() {
  const number = TOPOLOGY_READINGS.setOut();
  const held = topology;
  const reading = await api(TopologyAsk.path(held), TopologyAsk.options(held));
  // What the page holds is newer and has drawn itself already.
  if (!TOPOLOGY_READINGS.land(number, TopologyAsk.landed(held, reading))) return;
  // The caravan's shelf lists the models the page holds: a moved stamp brings them in before the render that would draw the old ones.
  await MODEL_LIST.follow(topology?.modelsStamp);
  // Structure-aware: full rebuild only when the graph changed, else a cheap in-place patch — and never rebuild mid-interaction (deferred).
  applyTopologyUpdate();
  if (!_boardRenderedOnce) {
    _boardRenderedOnce = true;
    markPageState("ready");
  }
  // The cell editor is one node in a window's Settings tab and no part of the lanes: the board's drawing does not reach it. So its form, and the tab with its
  // line of what waits for a restart (issue #652), follow every reading that landed, drawn at once or held back by a focused field. Without it «Current command»
  // kept the line of before an Apply until the page was reloaded (issue #377). After the board's own drawing: nothing of the board waits on them.
  CELL_FORM.followBoard();
  CELL_SETTINGS.followBoard(document);
  // And the note of the assembly shown: the keyboard in its field holds the full drawing back, and somebody else may have saved another one (issue #764).
  CELL_DETAILS.followNote(document);
  // Daily spend is a DAILY aggregate and it rode this tick — which fires every 1.5-5s, so the board asked for yesterday's totals up to forty times a minute.
  // main.js owns it on a 60s timer; that is the right cadence for a number that changes once a day.
}

/** The machine a machine's page shows, or null on any other page. */
export function machinePageNode() {
  const id = document.querySelector(".node-card.machine-page")?.dataset?.nodeId;
  return (id && (topology?.nodes || []).find((n) => n.id === id)) || null;
}

/** What a part of a machine's page written in place is given: its presses, and the settings' fields, which the writing left out of the page. */
const bindMachinePart = (root) => { bindServerSlotControls(root); CELL_SETTINGS.mounted(); };
/** That page's map drawn again in place, for a plan laid or moved between two readings. */
export function patchMachinePage() {
  const n = machinePageNode();
  const el = document.querySelector(".node-card.machine-page");
  if (n && el) MACHINE_HEAD_LIVE.patch(el, machineHeadOf(n), bindMachinePart);
}

// The mouse or Space is down: what they hold, drawn anew, is another element when they let go, and the click never comes (issue #764). A finger holds it to the
// end of its click, which is the end of the press.
export const pressHeld = () => !!document.querySelector?.(":active") && globalThis.event?.type !== "click";

// True while the user is mid-interaction — rebuilding the DOM now would drop an in-progress cable drag or close a proxy form, so we defer the render.
export function topologyInteractionActive() {
  if (pressHeld()) return true;
  if (topologyPointerDrag || _cvDrag || POOL_BOARD.busy || MACHINE_DRAG.busy || MACHINE_BUILD.busy || SETTINGS_HANDS.busy) return true;
  // A focused select/text field anywhere on the poll-rebuilt page defers the rebuild too: a full render replaces the DOM under the user's cursor —
  // closing an open dropdown mid-choice (a port-registry router select) or stealing the caret from a text field (cell note). The deferred render
  // lands via flushPendingTopologyRender on focusout. Two fields defer nothing. One in a block the render never replaces (data-survives-render: the
  // "+ Add scout" address): while it had the focus the board stood still, and a scout added with Enter did not appear until the focus moved on. And
  // the field of a conversation with a model: the render gives it back as it was (cell-chat-page.js `keeps`, issue #746).
  const ae = document.activeElement;
  return !!(ae && ae.matches
            && ae.matches("select, textarea, input:not([type=checkbox]):not([type=radio])")
            && !(ae.closest && ae.closest("[data-survives-render]"))
            && !CELL_CHAT.page.keeps(ae));
}

// Exact phase string — used as a structural key. The fast-moving bits inside a
// phase (download %, t/s, what the cell holds) are NOT in the phase, so they stay
// live-patched; any phase transition (downloading→loading→running) is structural
// → full render.
export function topologyServerPhase(s) {
  return (s.phase) || (s.status && s.status.phase) || "stopped";
}

// Identity of the graph: anything that changes which cards/handles/cables exist
// or how they connect. Deliberately EXCLUDES fast-moving numbers — t/s, download
// and load %, ageSeconds, a GPU's VRAM and what a cell's processes hold in RAM and
// on the cards (cell-memory.js) — which syncTopologyLive() patches in place. A
// number in neither is drawn once and then shown frozen as if it were live: a
// cell's badge said "GPU 0.3G" for minutes while it held 2.4 (2026-11-07).
export function topologyStructureFingerprint() {
  return Object.values(topologyStructureParts()).join("||");
}

// The fingerprint by part, named: window.__fpDebug prints which one moved. The
// names lived in a list of their own there and drifted — hosts and engines were
// missing, so every part after clients was printed under its neighbour's name.
export function topologyStructureParts() {
  if (!topology) return {};
  // Agents and the SETTINGS on their routes go into the fingerprint on equal footing with the assignments themselves: anything missing here doesn't appear on the
  // board until the page reloads — and reads as "didn't save". That's exactly what happened: an agent created by hand sat invisible in the record, and the
  // context-window chip kept showing the old number. The model name and its lock are the same kind of setting: while they weren't included here, the operator would
  // press the lock, the server would record it, and the board would keep showing the old state until a reload — which is exactly "didn't save".
  const clients = (topology.clients || [])
    .map((c) => {
      // Takes what the board actually DRAWS. While a reader that preferred
      // the scout's live report stood here, an edit to the stored record (the
      // context window) never reached the fingerprint: the board stayed
      // silent until a reload. The live report is gone (2026-09-24); the
      // stored rows are what is drawn.
      const routes = topologyBoardAssignmentsForHost(c.id)
        .map((row) => `${row.agentId}=` + (row.routes || [])
          .map((r) => `${r.role}@${r.proxyId || ""}#${r.contextLength || ""}${r.contextAuto ? "A" : ""}`
                       + `~${r.modelName || ""}${r.modelNameAuto ? "O" : ""}`)
          .sort().join("+"))
        .sort().join(";");
      return `${c.id}:${c.name || ""}:`
        + `${(c.agents || []).map((a) => a.id).sort().join("|")}:${routes}`;
    })
    .sort().join(",");
  // Which machines are on the board and whether their scouts answer: a host
  // appearing, or going silent, adds or removes a node's banner — structure.
  // Its age is not; the live patcher moves that.
  // What a machine's next boot does to its card (driver_outlook.py) is said on
  // it: a warning coming or going rebuilds the card. So do its model cache's setting and
  // the foreign files in it (model-cache.js); what it holds and what the disk has left move
  // with every download and are patched in place.
  const hosts = (topology.nodes || [])
    .map((n) => `${n.id}:${n.online ? 1 : 0}:${n.scoutVersion ? 1 : 0}:`
      + (Array.isArray(n.driverWarnings) ? n.driverWarnings : [])
        .map((w) => `${w?.kind || ""}${w?.reason || ""}${w?.kernel || ""}${w?.installed || ""}${w?.loaded || ""}`).join("+")
      + `:${ModelCacheLine.of(n).fingerprint()}`)
    .sort().join(",");
  // Autostart is a setting of the card like the model: while ↟ was not here,
  // pressing it left the button spinning until something else changed — the
  // server had done it, the board still said "working" (2026-09-24).
  // A cell is in it by its id (the row's `id` carries it, slot:<cellId> or
  // remote:<cellId>), not by a port: a cell holds one only while it runs, the
  // board draws none, and a run on another port changes nothing it draws. The
  // queue its card's slots panel is drawn for is: it is its machine's model's
  // (topologyServerGroup), and a model listing the cell later — or another —
  // moves the panel to that queue.
  // Each cell once, on its machine: the copy of every cell in `server.llamaServers` (and its own part here, `classicSrv`) went with
  // issue #85 — the topology carried 51 cells twice, 209 KB a read on the live board.
  const nodeSrv = (topology.nodes || [])
    .flatMap((n) => (n.servers || []).map((s) =>
      `${n.id}/${s.cellId}>${topologyServerGroup(s)}:${s.model || ""}:${topologyServerPhase(s)}`
      + `:${s.bootEnabled ? 1 : 0}${s.bootSupported ? 1 : 0}`))
    .sort().join(",");
  const gpus = (topology.nodes || [])
    .flatMap((n) => (n.gpus || []).map((g) => `${n.id}/${g.index}`))
    .sort().join(",");
  // The engines next to the cells (scout 2.12+): one coming or going, a
  // model loading or unloading, its window or its keep_alive moving — the
  // card says each, so each rebuilds it. Its memory is live (the patcher).
  const engines = (topology.nodes || [])
    .flatMap((n) => (Array.isArray(n.engines) ? n.engines : []).map((e) =>
      `${n.id}/${e.kind}:${e.port}:${e.state}:${e.listen}:${e.version}:${e.installedKnown === false ? 0 : 1}:`
      + `${e.reachable === false ? 0 : 1}${e.blockedBy || ""}:${e.firewall?.state || ""}:${(e.controls || []).join("+")}`
      + `${e.holds === true ? "~" : ""}:${e.runBy || ""}${e.autostart === true ? "^" : ""}`
      + `${e.serverAction?.op || ""}${e.serverError?.at || ""}${e.downloading?.model || ""}${e.downloadError?.at || ""}:`
      + (Array.isArray(e.models) ? e.models : [])
        .map((m) => `${m.name}${m.loaded === true ? "+" : m.loaded === false ? "-" : "?"}${m.contextLength ?? ""}@${m.expiresAt || ""}${m.exposed === true ? "#" : ""}`
          + `${m.action?.op || ""}${m.actionError?.at || ""}${m.staysLoaded === true ? CaravanIcon.html("resident") : ""}`)
        .join("|")))
    .sort().join(",");
  // Routing a port feeds is structure too: binding a port from the "unassigned" list
  // changed only routerId, and Routing kept the old clients and the old badge.
  // What is blocked for a client and the models it sees are on its cards (1.3.675): changed from another tab, or a model
  // started or stopped, the board redraws them.
  // So do its errors of the last 30 days, which its card lists.
  const prox = (topology.proxies || [])
    .map((p) => `${p.port}:${p.label || ""}>${p.upstreamHost}:${p.upstreamPort}:${p.upstreamType}:${p.providerId || ""}:${p.enabled !== false ? 1 : 0}:${p.mode || ""}:${p.priority || 0}@${p.routerId || ""}~${(p.deny || []).join("+")}=${(p.models || []).join("+")}`
      + `!${p.misses ? (p.misses.items || []).map((m) => `${m.method} ${m.path} ${m.status}x${m.count}`).join(";") + `+${p.misses.more}` : "?"}`)
    .sort().join(",");
  // The pools are outputs in Routing: their names and rows label it — a row of a local model by
  // its output, and an open row as open. Their settings say the window each states to its clients:
  // the number, the switch and the controller's word on what it states now (`window`).
  // What every client of the entry is read against (1.3.675): the names a client blocked for nothing sees, what can be blocked,
  // the models called straight with whether each runs, and the window of the move while it waits for its answer. A reading not
  // made is "?", not the empty list it would read as.
  const list = (x, f) => (Array.isArray(x) ? x.map(f).join("+") : "?");
  const entry = [list(topology.entryModels, String), list(topology.denyChoices?.models, (m) => `${m.key}${m.runs ? "" : "-"}`),
    list(topology.denyChoices?.pools, (x) => x.key), list(topology.liveCatalog, (m) => `${m.pool}${m.runs ? "" : "-"}`),
    topology.entryMove ? list(topology.entryMove.twins, (x) => x.id) : ""].join("|");
  const cloud = (topology.pools || [])
    .map((p) => `${p.id}:${p.name}:${(p.steps || []).map((s) => `${s.id}=${s.accountId || ""}/${s.model || ""}/${s.output || ""}${s.enabled === false ? "-" : ""}${s.unlisted ? "!" : ""}`).join("+")}`
      + `#${p.contextLength ?? ""}${p.contextAuto ? "A" : ""}=${"window" in p ? p.window ?? "none" : "?"}`)
    .sort().join(",");
  // The levels of the subscription models: their handles stand on Routing's models. Which
  // models stand there is the accounts' added models (pool-board.js): one added or taken off — from
  // this page or another — redraws the column.
  const levels = JSON.stringify(topology.modelLevels?.set || {}) + JSON.stringify(topology.addedModels || {});
  // The cloud providers' blocks on the main board, their accounts and their faults (provider-glances.js):
  // a provider put there or taken off, an account added, signed in or tripped redraws them — from
  // this page or another; so does a file of these lists that stopped reading or reads again (unread-lists.js). Their readings redraw them by themselves.
  const providers = (topology.cloudAccounts || [])
    .map((a) => `${a.id}:${a.name || ""}:${a.hasCredential ? 1 : 0}:${a.type || ""}:${a.accountType || ""}:${a.testAliasOf || ""}`)
    .join(",") + `|${Object.keys(topology.cloudApiHealth?.endpoints || {}).sort().join(",")}`
    + `|${(topology.boardProviders || []).map((p) => `${p.kind}=${(p.accounts || []).join("+")}`).join(",")}|${JSON.stringify(topology.unreadLists || {})}`;
  // In Routing, the proxy's word on each pool — which row served, why the others did not — is
  // what its rows say; its time is not (it moves with every request).
  const decided = window.ROUTER_STANDALONE
    ? Object.entries(topology.poolsRuntime?.pools || {}).map(([id, st]) => `${id}>${st?.selectedStepId || ""}:`
      + (st?.steps || []).map((r) => `${r.stepId}=${r.reason}`).join("+")).sort().join(",") + `:${topology.poolsRuntime?.available ? 1 : 0}`
    : "";
  // llama.cpp build state per node: the client-update job flipping running
  // on/off and a finished build changing the binary version/mtime must
  // re-render the version chip (building indicator, stale badge, ⇪ button),
  // and so must the machine's standing with llama.cpp's package (#229): a
  // version installed, chosen or deleted moves the chip and /engines' panel.
  const llamaVer = (topology.nodes || [])
    .map((n) => `${n.id}:${(n.llamaBinaryVersion || "").slice(0, 40)}:${(n.llamaBinaryMtime || "").slice(0, 19)}:${n.llamaUpdate?.running ? 1 : 0}:${(n.powerSchedule || {}).enabled ? (n.powerSchedule.at || "") : ""}:${JSON.stringify(n.enginePackages ?? null)}`)
    .sort().join(",");
  // The words on the cells' cards: a cell's own note and the comment on its model, and the star on it (1.3.680). One written on
  // another page — a model's comment on /models, a star from another tab — is on the card at the next answer, and does not wait for
  // something else to rebuild it.
  const notes = JSON.stringify(topology.cellNotes || {}) + JSON.stringify(topology.cellModelNotes || {})
    + JSON.stringify(topology.modelRatings || {});
  // The models the page holds (model-list.js): the caravan's shelf on each card lists them, so a new list rebuilds the cards. And what the catalog says of the engines
  // a machine's list of models names (issue #760): its answer writes the launch block alone while an assembly is shown (machine-build.js `catalogChanged`).
  const models = `${state?.modelsStamp || ""}${JSON.stringify(BOARD_VIEW.isMachine && (MACHINE_BUILD.engineCatalog || []).map(({ id, name, icon, iconImage, note }) => [id, name, icon, iconImage, note]))}`;
  // The loads that failed on each machine (issue #155): one remembered or lifted dims a quant card and a cell's Quant node, or lets them go,
  // and a lift by a run that loaded changes no phase of the board — the cards are rebuilt for it.
  const loads = (topology.nodes || [])
    .map((n) => `${n.id}:${(n.loadFailures || []).map((f) => `${f.file}@${f.runner}=${f.at}`).join("+")}`)
    .sort().join(",");
  // What each cell of the machine shown says of its failure (issue #764): a start that failed again stands in the phase of the one before, and its reason is another.
  // Nothing else is drawn whole for it: the main board says no reason, and Routing writes its own over in place (pool-board.js `paintLive`).
  const falls = (topology.nodes || []).filter((n) => String(n.id) === BOARD_VIEW.machine)
    .flatMap((n) => (n.servers || []).map((s) => `${s.cellId}${CellError.fingerprint(s)}`)).sort().join(",");
  const view = `${topologyNodesViewOn ? 1 : 0}:${[..._collapsedNodes].sort().join("+")}`;
  // In-flight cell actions are structural: adding/clearing one must re-render
  // the card even when the server-side topology has not moved yet.
  const pendingCells = `${[..._pendingCellActions.keys()].sort().join("+")}:${[..._stoppingCells].sort().join("+")}`;
  const modals = `${topologyQueuePriorityModalOpen ? 1 : 0}:${topologyRouteDetail?.proxyId || ""}`;
  // The order of the server cards: Routing's Servers panel is built in that
  // order, and a new order — from this page or another — rebuilds it (server-order.js).
  const order = SERVER_ORDER.current().join(",");
  return { clients, hosts, nodeSrv, gpus, engines, prox, entry, cloud, levels, providers, decided, llamaVer, notes, models, loads, falls, view, pendingCells, modals, order };
}

// Decide between a full structural rebuild and a cheap in-place live patch —
// and never rebuild while the user is interacting (defer until they finish).
export function applyTopologyUpdate() {
  if (!topology) return;
  SERVER_ORDER.read(topology);   // before the fingerprint: a new order is a new structure
  SUSPECT_BANNER.render();
  if (topologyInteractionActive()) {
    if (!_topologyRenderPending && pressHeld()) setTimeout(flushPendingTopologyRender, 60);   // nothing says of its end that every press has
    _topologyRenderPending = true;
    return;
  }
  const fp = topologyStructureFingerprint();
  if (fp !== _lastStructureFingerprint) {
    // Set window.__fpDebug = 1 in the console to see WHICH fingerprint part
    // forces full rebuilds — the #1 suspect when the board redraws too often.
    if (window.__fpDebug && _lastStructureFingerprint) {
      const a = _lastStructureFingerprint.split("||"), b = fp.split("||");
      const parts = Object.keys(topologyStructureParts());
      b.forEach((v, i) => { if (v !== a[i]) console.debug(`[fp] ${parts[i]} changed:\n  was: ${a[i]}\n  now: ${v}`); });
    }
    renderTopology();          // structure changed → full rebuild
  } else {
    syncTopologyLive();        // patch volatile numbers, keep DOM + animations
  }
}

// Flush a render that was deferred because the user was dragging / had a form open. Called when the interaction ends.
export function flushPendingTopologyRender() {
  if (!_topologyRenderPending) return;
  _topologyRenderPending = false;
  applyTopologyUpdate();
}

// ── Live in-place patch (no DOM rebuild) ─────────────────────────────────────
// Runs on background ticks when the graph STRUCTURE is unchanged. Updates only
// the fast-moving numbers by writing text/width into pre-existing hooks, so
// animations keep running and an in-progress drag is never disturbed. Covers the
// node view + the clients column (classic view falls back to a full render).
function _liveSet(root, sel, text) {
  const el = root ? root.querySelector(sel) : document.querySelector(sel);
  if (el && el.textContent !== text) el.textContent = text;
  return el;
}

// The load line of a cell on its way (scout 2.43, model-copy.js ModelLoad): its words, and its bar — at the share while the scout
// measures one, looping while it does not. The card, the folded line's strip and the window's band carry one each.
export function _liveLoad(root, s, phase) {
  const text = _liveSet(root, "[data-live-load]", ModelLoad.words(s, phase));
  const bar = text?.parentElement?.querySelector(".msl-bar");
  if (!bar) return;
  const load = ModelLoad.now(s);
  bar.classList.toggle("indeterminate", load?.pct == null);
  const fill = bar.querySelector("span");
  if (fill) fill.style.width = load?.pct != null ? `${load.pct}%` : "";
}

export function syncTopologyLive() {
  if (!topology) return;
  // The pools' cards say which step serves and why the others wait: the proxy's word changes
  // between structural renders. The lane draws itself only when its own key moved.
  renderTopologyCloudProviders();

  const updatedEl = $("topologyUpdated");
  if (updatedEl && topology.time) {
    updatedEl.textContent = `${t("topologyUpdatedLabel")} ${Dating.of(lang).clock(topology.time)}`;
  }

  (topology.nodes || []).forEach((n) => {
    const nodeEl = document.querySelector(`.node-card[data-node-id="${CSS.escape(n.id)}"]`);
    if (!nodeEl) return;

    // A silent scout's age grows every tick; the banner itself comes and goes
    // with a full render (the host's state is in the fingerprint).
    _liveSet(nodeEl, "[data-live-hostage]", hostAgeText(n));
    // What its model cache holds and what the disk has left move with every download.
    _liveSet(nodeEl, "[data-live-cachefigures]", ModelCacheLine.of(n).figures());
    _liveSet(nodeEl, "[data-live-diskpct]", ModelCacheLine.of(n).diskWords());
    // The machine's page draws the same disk as a bar, and a move's progress: patched as the figures are.
    ModelDisk.patch(nodeEl, n);

    // The header carries only the platform. The processor's load and the RAM's line are the Compute panel's first row, written
    // again by the class that drew it (machine-cpu.js), so the tick cannot say it another way.
    _liveSet(nodeEl, "[data-live-nodemeta]", n.platform || "");
    MachineCpu.of(n).patch(nodeEl);
    // The hottest sensor in the head: written only when what it says changed (machine-heat.js); the scout's report comes every 60 s.
    MachineHeat.of(n).patch(nodeEl);
    // An engine's memory moves between reports; what it has loaded and how
    // it answers are structure (the fingerprint) and rebuild its strip — drawn
    // only while its chip is pressed.
    (Array.isArray(n.engines) ? n.engines : []).forEach((e) => {
      const strip = nodeEl.querySelector(`[data-t="node-engine"][data-t-id="${CSS.escape(`${n.id}:${e.kind}:${e.port}`)}"]`);
      if (strip) {
        _liveSet(strip, "[data-live-engine-ram]", engineRamText(e));
        _liveSet(strip, "[data-live-engine-vram]", engineVramText(n, e));
      }
    });

    // Server cards: token speed, download and load progress, what the cell holds.
    (n.servers || []).forEach((s) => {
      // A cell is found by its id (data-cell-id), the one address the board gives it: it holds a port only while it runs, and
      // a parked cell's card was looked for by a port it does not have. A row that names no cell has no card to patch.
      const id = String(s.cellId || "");
      if (!id) return;
      const at = CSS.escape(id);
      // A folded cell's block holds its live figures where the full card held them (launch-cell-stage.js): the slots' panel, the
      // copy's line, and the row of facts of its Power step.
      const card = nodeEl.querySelector(`.node-server[data-cell-id="${at}"]`)
        || nodeEl.querySelector(`[data-cell-details-live][data-cell-id="${at}"]`);
      const running = topologyServerPhase(s) === "running";
      // A folded cell's line carries the one live number it shows — generation
      // speed — and breathes while the cell answers a request; the card behind
      // it is patched below as always, for the moment it floats open. The
      // builder asks the same class (cell-speed.js), so the two cannot disagree.
      const line = nodeEl.querySelector(`.cell-row[data-cell-id="${at}"]`);
      if (line) {
        const speed = new CellSpeed(s, running);
        const tpsEl = _liveSet(line, "[data-live-rowtps]", speed.words(formatTps));
        line.classList.toggle("busy", speed.working);
        if (tpsEl) {
          tpsEl.classList.toggle("held", speed.held);
          const hint = speed.hint();
          if (hint) tpsEl.setAttribute("title", hint);
          else tpsEl.removeAttribute("title");
        }
        if (ModelLoad.ON_ITS_WAY.includes(topologyServerPhase(s))) _liveLoad(line, s, topologyServerPhase(s));
        // The copy under the line's name (start-strip.js): the same figures as the card's, without the model's name.
        if (topologyServerPhase(s) === "downloading") {
          const copy = ModelCopy.now(s);
          const words = line.querySelector("[data-live-rowdl]");
          const stripBar = line.querySelector(".fr-strip .msl-bar > span");
          if (stripBar) stripBar.style.width = `${copy.pct ?? 0}%`;
          if (words) _liveSet(line, "[data-live-rowdl]", StartStrip.words(copy, s.downloadingFile || t("topologyRemoteDownloading"), words.dataset.stripName));
        }
      }
      // What the cell's processes hold moves while they hold any — a model can load after its server answers — and the card is not
      // drawn again for it: the badges of the line and of the card or block, its facts and its cards' figures are
      // written again here, from the class and the reading of the report the builder draws them with (cell-memory.js), so the two
      // cannot disagree. A cell in an engine keeps what it was drawn with: its figures are the engine's, told when the engine loads
      // the model (Ollama's size and size_vram), and a load is structure — the engines' part of the fingerprint.
      if (!engineRunnerOf(s)) {
        const memory = CellMemory.of({ live: CellMemory.holds(topologyServerPhase(s)), phase: topologyServerPhase(s), ...CellMemory.measured(s, n) });
        memory.patch(line);
        memory.patch(card);
      }
      if (!card) return;
      if (running) {
        StageParts.write(card, [...new CellSpeed(s, running).facts(formatTps), new CellSlots(topologyServerGroup(s)).fact()]);
      } else if (topologyServerPhase(s) === "downloading") {
        const copy = ModelCopy.now(s);
        // The bar of the card's status line is `.msl-bar` (the old `.remote-dl-bar` is the progress panel's): the words moved live
        // and the bar stood where the card was first drawn — 12 % said, a sliver shown (the owner's screenshot, 2026-10-18).
        for (const bar of card.querySelectorAll(".remote-dl-bar > span, .model-status-line .msl-bar:not(.indeterminate) > span")) {
          bar.style.width = `${copy.pct ?? 0}%`;
        }
        _liveSet(card, "[data-live-dl]", ModelCopy.line(copy, s.downloadingFile || t("topologyRemoteDownloading")));
      } else if (ModelLoad.ON_ITS_WAY.includes(topologyServerPhase(s))) {
        _liveLoad(card, s, topologyServerPhase(s));
      }
    });

    // A machine's page: the map of its memory and the words of its band (machine-head.js).
    if (nodeEl.matches?.(".machine-page")) MACHINE_HEAD_LIVE.patch(nodeEl, machineHeadOf(n), bindMachinePart);

    // GPU rows: utilisation/temp/power, VRAM bar + text, sparkline.
    (n.gpus || []).forEach((g) => {
      const row = nodeEl.querySelector(`[data-gpu-row="${CSS.escape(`${n.id}:${g.index}`)}"]`);
      if (!row) return;
      const used = Number(g.memoryUsedMiB || 0), total = Number(g.memoryTotalMiB || 0);
      const pct = total > 0 ? Math.min(100, Math.round((used / total) * 100)) : 0;
      const usedGb = (used / 1024).toFixed(1), totalGb = (total / 1024).toFixed(1);
      const util = g.utilizationGpuPct ?? "?", temp = g.temperatureC ?? "?", power = g.powerDrawW ?? "?";
      _liveSet(row, "[data-live-gpuutil]", `${util}% · ${temp}°C · ${power}W`);
      _liveSet(row, "[data-live-gpuvram]", `VRAM ${usedGb} / ${totalGb} ${MachineSize.pageUnit}`);
      const barWrap = row.querySelector("[data-live-gpuvrambar]");
      if (barWrap) {
        barWrap.title = `${usedGb} / ${totalGb} ${MachineSize.pageUnit}`;
        const bar = barWrap.querySelector("span");
        if (bar) bar.style.width = `${pct}%`;
        // The outside owners' bands — the same function as the first render.
        const outsides = barWrap.querySelector("[data-live-gpuoutside]");
        const [outsideHtml, outsideKey] = gpuOutsideBar(g);
        if (outsides && outsides.dataset.key !== outsideKey) {
          outsides.innerHTML = outsideHtml;
          outsides.dataset.key = outsideKey;
        }
      }
      // Who holds the card: the fleet's cells and everyone else by name, or idle.
      const whoEl = row.querySelector("[data-live-gpuwho]");
      if (whoEl) {
        const html = gpuWhoHtml(n, g);
        if (whoEl.innerHTML !== html) whoEl.innerHTML = html;
      }
      const sparkEl = row.querySelector("[data-live-gpuspark]");
      if (sparkEl) {
        const svg = nodeSparklineSvg(g.history, 1, "var(--accent,#6ea8fe)", total);
        if (sparkEl.innerHTML !== svg) sparkEl.innerHTML = svg;
      }
    });
  });

  // The log open in a cell's Power step is read again while the cell runs (cell-log.js): on this tick, not on a timer of its own.
  CELL_LOG.follow(document);

  // Cheap cable redraw (anchors may have shifted as text widths changed) + keep
  // activity classes/chips in sync via the existing fingerprinted helper.
  refreshTopologyActivityState();
  requestAnimationFrame(drawTopologyCables);
}

export function renderAll() {
  applyLanguage();
  applyTheme();
  renderProjectGitBranch();
  renderSectionTips();
  renderKnownProblems();
  renderTopology();
}

