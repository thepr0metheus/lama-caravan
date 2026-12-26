// Entry point: DOMContentLoaded wiring and the standalone Routing page init.
import { BootStep } from "./boot-step.js";
import { LAUNCH_CATALOG } from "./launch-catalog.js";
import { modelsByPath } from "./form.js";
import { initDialogLlamas } from "./dialog-llamas.js";
import { BOARD_VIEW } from "./board-view.js";
import { COLUMN_HEADS } from "./board-heads.js";
import { CARD_FOLD, FoldPeek } from "./card-fold.js";
import { CELL_CHAT } from "./cell-chat.js";
import { CELL_LOG } from "./cell-log.js";
import { CellName } from "./cell-name.js";
import { CELL_SETTINGS } from "./cell-settings.js";
import { CELL_DETAILS } from "./cell-details-control.js";
import { UI_MENUS } from "./ui-menus.js";
import { UI_STRIPS } from "./ui-strips.js";
import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { DiskActions } from "./disk-actions.js";
import { ModelDisk } from "./model-disk.js";
import { MachineDrawer } from "./machine-drawer.js";
import { CellFit, MACHINE_PICK, MachineMap } from "./machine-head.js";
import { PeakMark } from "./peak-mark.js";
import { BuildLimit } from "./build-limit.js";
import { QUANT_CARD } from "./quant-card.js";
import { PATH_LINE } from "./launch-path-line.js";
import { POOL_BOARD } from "./pool-board.js";
import { MODEL_TEXT } from "./model-text.js";
import { QUANT_PLACE } from "./quant-place.js";
import { MACHINE_MODELS } from "./machine-models.js";
import { ON_DEMAND } from "./on-demand-view.js";
import { MACHINE_BUILD, MachineBuild } from "./machine-build.js";
import { LaunchSafety } from "./launch-safety.js";
import { LaunchConfig } from "./launch-config.js";
import { AliasCatalogReader, PlannedBuild } from "./build-values.js";
import { AliasRoles } from "./alias-roles.js";
import { LaunchGroup, LaunchTarget, SavedTarget } from "./launch-target.js";
import { MACHINE_DRAG, MachinePlanStart } from "./machine-plan.js";
import { drawLiveTopologyCable, drawTopologyCables } from "./cables.js";
import { drawCanvasConnectors } from "./canvas.js";
import { drawTopologyServerStats, openChartModal, SampleSpan, systemSamples } from "./charts.js";
import { appConfirm } from "./dialogs.js";
import { applyLanguage, applyTheme, initLanguage, onLangChange, setupLangSelect, t } from "./i18n.js";
import { closeConfirmModal, runnerRegistry } from "./llama-edit.js";
import { cellRunnerId } from "./model-jobs.js";
import { fetchModelPricing, fetchProxyDailyStats } from "./model-meta.js";
import { initOnboarding } from "./onboarding-tours.js";
import { bindMonitorDrawer, CHECKOUT_CHIP, CONTROLLER_SILENCE, formatTps, LIVE_REFRESH_MS, loadState, refreshOnDemand, refreshRoutingState, scheduleLiveRefresh, startTopologyMonitor } from "./polling.js";
import { refreshRouteErrBadges } from "./topology-activity.js";
import { CELL_FORM, cellConfigChecked, cellServiceAction, purgeRemoteModelCache } from "./remote-cells.js";
import { RoomScroll } from "./room-scroll.js";
import { rebindProxyRouter } from "./routers.js";
import { mountScoutAdd } from "./scout-add.js";
import { machinePageView, openIncidentsModal } from "./topology-nodes.js";
import { state, topology, ui } from "./state.js";
import {
  clearTopologyPointerDrag,
  topologyPointerDrag,
  topologyRouterInputAtPoint,
} from "./topology-dnd.js";
import { activeView, flushPendingTopologyRender, machinePageNode, patchMachinePage, refreshTopology, renderAll, renderTopology, setActiveView } from "./topology-render.js";
import { openUsageStatsModal, refreshUsageOnReturn } from "./usage-stats.js";
import { $, api, bindTooltips, markPageState, toast, fillVersionChipFromHealth } from "./utils.js";

// The pixel-llama page loader is inline in index.html/routing.html so it shows
// before the modules download; window.__plHide is defined there.
function hideAppLoader() { try { window.__plHide?.(); } catch { /* already gone */ } }

function initRouterStandalonePage() {
  bindTooltips();
  $("confirmCancel").addEventListener("click", closeConfirmModal);
  $("confirmDelete").addEventListener("click", () => { if (ui.pendingConfirm) ui.pendingConfirm(); });
  $("confirmOverlay").addEventListener("click", (event) => {
    if (event.target.id === "confirmOverlay") closeConfirmModal();
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !$("confirmOverlay").hidden) closeConfirmModal();
  });
  PATH_LINE.bind(document);   // a model's long name goes under the hand
  // A group switched on from a card's tile: the groups and the machines are read again at once, not on their beat (group-switches.js).
  Object.assign(POOL_BOARD, { refresh: () => refreshOnDemand(true), reread: () => refreshTopology().catch(() => {}), silence: CONTROLLER_SILENCE });
  // Routing page is the pools' board (pool-board.js): it draws what the topology says, the live beat keeps the topology
  // fresh, and the monitor runs the drops along its cables. A `?id=` from the routers' days names nothing any more.
  BootStep.waitsFor("/api/topology");
  refreshTopology().then(() => {
    renderTopology();
    startTopologyMonitor();
    scheduleLiveRefresh(LIVE_REFRESH_MS, refreshRoutingState);
    hideAppLoader();
    markPageState("ready");
  }).catch((err) => { hideAppLoader(); markPageState("error", err.message); toast(err.message); });
}

// Account chip + language picker: the header trio every page carries.
// This used to live inline in the board's boot path, which is why the
// standalone Routing — returning before it — had neither.
function bindUserChip() {
  const doLogout = async () => {
    try { await api("/api/auth/logout", { method: "POST", body: "{}" }); } catch { /* ignore */ }
    window.location = "/login";
  };
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  // Header account chip: shown when sign-in is enabled; menu = Security / Log out.
  api("/api/auth/me").then((me) => {
    ui.accountRole = !me.enabled ? "admin" : me.authenticated ? me.role : "";
    MACHINE_BUILD.preferences.attach(!me.enabled ? "local-owner" : me.authenticated ? me.user : null);
    const launchHost = globalThis.location ? new URL(globalThis.location.href).searchParams.get("host") : null;
    if (launchHost && MACHINE_BUILD.resume(MACHINE_MODELS, launchHost)) renderTopology();
    MACHINE_BUILD.panel.paint();
    if (!me.enabled || !me.authenticated) return;
    $("userChipName").textContent = me.user + (me.role === "viewer" ? t("userViewerSuffix") : "");
    $("userChip").hidden = false;
    const menu = $("userMenu");
    const closeMenu = () => { menu.hidden = true; $("userChipBtn").setAttribute("aria-expanded", "false"); };
    $("userChipBtn").addEventListener("click", (e) => {
      e.stopPropagation();
      menu.hidden = !menu.hidden;
      $("userChipBtn").setAttribute("aria-expanded", String(!menu.hidden));
    });
    // Capture phase: the board's delegated click router stopPropagation()s
    // most clicks, so a bubble-phase listener never saw them and the menu
    // stayed open forever. Capture runs before any of that.
    document.addEventListener("click", (e) => { if (!$("userChip").contains(e.target)) closeMenu(); }, true);
    document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !menu.hidden) closeMenu(); });
    $("userMenuLogout").addEventListener("click", doLogout);
    $("userMenuSecurity")?.addEventListener("click", () => {
      closeMenu();
      window.location.href = "/system#security";
    });
  }).catch(() => {});
}

// Coming back to the page re-reads the usage panels. The numbers move WHILE the
// tab is in the background — that is exactly when the tokens are being spent —
// and until now the card kept showing whatever it read on first paint, with
// nothing to say the figure was old. Returning to a stale percentage that looks
// current is absence drawn as a fact.
//
// Two events, because they are two different returns: `visibilitychange` covers
// switching tabs inside the browser, `focus` covers coming back to the browser
// from another application, which does not fire visibilitychange when the tab
// was never hidden. Both funnel into one call, and the minute-old floor inside
// it (RETURN_REFRESH_MIN_AGE_MS) is what keeps the pair from re-reading twice.
//
// Bound HERE, once, on DOMContentLoaded. The cloud card's own click delegate
// lives in bindTopologyDragAndDrop, which runs again on every board repaint —
// a listener added there would fire once per repaint that had ever happened.
function bindUsageRefreshOnReturn() {
  const onReturn = () => { if (!document.hidden) refreshUsageOnReturn(); };
  document.addEventListener("visibilitychange", onReturn);
  window.addEventListener("focus", onReturn);
}

document.addEventListener("DOMContentLoaded", async () => {
  BootStep.waitsFor("the language files");
  // Which board this is — the main one, or a machine's own window — before anything draws:
  // the styles show each its own parts (board-view.js).
  BOARD_VIEW.mark();
  initDialogLlamas();
  bindUsageRefreshOnReturn();
  // The language table is its own module now (see i18n-data.js), so it has
  // to arrive before the first render — otherwise the page paints English
  // and only repaints on the next language change.
  await initLanguage();
  BootStep.waitsFor("the page's own setup");
  applyLanguage();
  applyTheme();
  initOnboarding();

  if (window.ROUTER_STANDALONE) {
    // Routing page draws the graph itself and has no board to repaint.
    onLangChange(renderTopology);
    setupLangSelect();
    bindUserChip();
    fillVersionChipFromHealth();
    initRouterStandalonePage();
    // The standalone boot exits before the shared boot tail below — fetch the
    // pricing map here too, or Routing's $/1M tags stay empty forever.
    fetchModelPricing().catch(() => {});
    return;
  }
  // The board is the one page whose translated text is mostly built inside
  // renderers rather than sitting in [data-i18n] attributes, so a language
  // change has to run the whole thing. renderAll() opens with its own
  // applyLanguage() — needed when polling calls it over fresh DOM — so that
  // pass runs twice here. It is idempotent, and this happens only when someone
  // picks a language; not worth a second entry point to avoid.
  onLangChange(renderAll);

  bindUserChip();
  // The header's checkout chip came with /api/state; it is read again when the page comes back into view (issue #84: the beat read it
  // every 1.5 s, and it changes only with a deploy). Routing, above, has no state of its own and says the build /health names.
  CHECKOUT_CHIP.bind(document, window);
  // ＋ Add scout under Machines: the one way a machine joins as a scout host.
  mountScoutAdd();
  // Folded board cards float open on hover and pin on a click (card-fold.js).
  // Bound once, on the document: the lanes are repainted wholesale. No card
  // floats up while a cable is being dragged across the lane.
  new FoldPeek(CARD_FOLD, {
    busy: () => !!topologyPointerDrag,
    changed: () => { renderTopology(); requestAnimationFrame(drawTopologyCables); },
  }).bind(document);
  // A cell's log (cell-log.js): read when its tab opens, again by its buttons and its choice of a run.
  CELL_LOG.bind(document);
  CELL_DETAILS.bind(document);
  // A cell window's text chat (cell-chat.js): Send, Clear, Enter in the message, and what is typed; an assembly of a switched-on on-demand group
  // is written to through its group's queue, and what its group says of it is the on-demand screen's (on-demand-view.js, issue #746).
  CELL_CHAT.bind(document, { format: formatTps, talk: (cellId) => ON_DEMAND.talk(cellId), silent: () => ON_DEMAND.silent, refresh: () => refreshOnDemand(true) });
  // A cell window's settings (cell-settings.js): its meanings, read through the one dictionary reader, edited in the cell
  // editor's form itself; the saved-set hand is admin's only, and writes where the builder's sets are kept.
  CELL_SETTINGS.bind(document, { form: CELL_FORM, confirm: appConfirm,
                                admin: () => ui.accountRole === "admin", catalog: LAUNCH_CATALOG,
                                write: (path, body) => api(path, { method: "POST", body }) });
  // The parts' "⋯" menus (ui-menus.js): open, close by Escape or a click outside, step aside when an item is chosen.
  UI_MENUS.bind();
  if (BOARD_VIEW.isMachine) MachineDrawer.bind(document, FoldPeek.layerAbove);
  // The parts' strips (ui-strips.js): the mouse wheel turns a strip sideways while it holds more than it shows.
  UI_STRIPS.bind();
  // A cell chosen on a machine's map (machine-head.js): its blocks ringed and its row in the list beside the lanes opened, without a drawing
  // of the board; Escape or a second press closes it. A like or a dislike is the model's: the answer goes on the topology, so that a drawing
  // before the next reading does not undo it.
  MACHINE_PICK.bind(document, { redraw: renderTopology, notify: toast, openChart: openChartModal,
                                marked: (model, presses) => MACHINE_MODELS.marked(document, model, presses),
                                // The press is the kind, not the number: the controller counts the presses of a model (issue #180).
                                save: async (model, kind) => {
                                  const res = await api("/api/model-rating", { method: "POST", body: { model, rating: kind } });
                                  if (topology) topology.modelRatings = res.ratings;
                                  return res;
                                } });
  // «Forget peak» on a build's row of the machine page (issue #712): the controller forgets the most the build's runs held, and the row the page holds
  // says so, so that a drawing before the next reading does not bring it back. The answer is the block the row holds now.
  PeakMark.bind(document, { notify: toast, forgetPeak: async (cellId) => {
    await api("/api/topology/server-cell/forget-peak", { method: "POST", body: { cellId } });
    const row = (machinePageNode()?.servers || []).find((item) => MachineMap.idOf(item) === String(cellId));
    if (!row) return null;
    row.peak = PeakMark.forgotten(row.peak);
    patchMachinePage();   // the build's row in the drawer says the same peak (#653)
    return row.peak;
  } });
  BuildLimit.bind(document, { node: machinePageNode, ceilings: () => ON_DEMAND.ceilings, patch: patchMachinePage });
  // The list that picks a model (machine-models.js): a filter, a work, words typed, a row picked. The new-cell wizard it
  // used to open at the end of the launch builder's rail is gone (issue #11); a stopped configuration's Start runs a model again.
  // A row pressed takes the page to its model, or — the row picked pressed again — to none (issue #152, #151): the assembly the launch block
  // showed goes from the block, and its choice from the rack with a plan of it not carried out (MachinePick.release) — the path, the lanes and
  // the list speak of one model, or of none.
  // A mark of an engine ID in the list's column (issue #720) is an admin's word.
  MACHINE_MODELS.bind(document, { read: () => api("/api/model-notes"), redraw: renderTopology, admin: () => ui.accountRole === "admin",
                                  // A text of the model picked, written where it is looked at (issue #186): the comment /models and /hf keep —
                                  // one for the model, whatever its quants — sent by the one endpoint every page writes it with, and refused in
                                  // the controller's own words, which are said as they are.
                                  write: async (model, field, note) => {
                                     if (field !== "engineNote") return api("/api/model-notes", { method: "POST", body: { model, field, note } });
                                     // The engine's note lives in the catalog (issue #52, #279): the one endpoint /engines writes it with.
                                     return MACHINE_BUILD.writeEngineNote(model, note, api);
                                   },
                                  notify: toast,
                                  leave: () => {
                                    const shown = MACHINE_BUILD.inspected;
                                    MACHINE_BUILD.inspect("");
                                    // The block's assembly is let go of the rack (issue #152): the cell it inspected — or the launch it was
                                    // building, whose choice is the builder's key (issue #171). The drawing empties the block a step later
                                    // (`MachineBuild.follow`); the choice of a page that shows no model does not wait for it.
                                    MACHINE_PICK.release(shown || MachineBuild.KEY);
                                  },
                                  opened: () => MACHINE_BUILD.bringPath() });
  // The engine marks are written at /models and /hf too, most likely in another tab: a page come back into view reads them again, as /hf does.
  // What the block could not read of the engines is asked for again with them (issue #772): a drawing alone never asks a second time.
  document.addEventListener("visibilitychange", () => {
    if (document.hidden || !BOARD_VIEW.isMachine) return;
    MACHINE_MODELS.readTexts();
    if (MACHINE_BUILD.read === "failed") MACHINE_BUILD.readOnce(true);
  });
  // Group controls are bound on the document so they survive redraws of the list beside the lanes.
  // An assembly carried into a group or out of one (issue #456, on-demand-drop.js) reads the fleet again after the controller took the move, so
  // the lanes say it at once; the question before a running one leaves its group names it as the page names it.
  const ownName = (cellId) => MACHINE_PICK.cells.has(cellId) ? MACHINE_PICK.shownOf(cellId) : "";
  ON_DEMAND.bind(document, { preview: () => refreshOnDemand("preview"), selection: () => MACHINE_PICK.cellId,
                             refresh: () => refreshOnDemand(true), reread: () => refreshTopology().catch(() => {}), redraw: renderTopology, name: ownName,
                             facts: (cellId) => MACHINE_PICK.cells.get(cellId), patch: patchMachinePage });
  // The launch builder under the map (machine-build.js): a card put in its place by a press or carried there; the whole launch, no cell yet,
  // chosen on the map under the builder's key, so the map's places, drag and plan lay it as they lay a cell that stands. The sets the
  // controller keeps are read once a page (topology-render.js).
  // What a start keeps of the launch: the config of the cell to be, assembled from its data (launch-config.js LaunchConfig — the same rules
  // the cell form writes its Save with), a set of exact settings kept as it is (MachineBuild.kept: a set taken from an assembly is that
  // assembly's, issue #122), then the start's own checks. The command shown and the start read this one config. Where the engine ID the
  // cell is put on starts from its values, the launch's values by alias ID go with it (#651 step 5.4c): the line is shown of them, the
  // controller is asked of the assembly with them, and the save keeps them; what is not sent is named.
  const launchConfig = async (launch) => {
    if (!launch) return null;
    // The aliases first: the depth of a draft goes where they say (cell-config.js DraftDepth). Unread, the config is made without it.
    await AliasCatalogReader.PAGE.read().catch(() => null);
    const filled = LaunchConfig.of(launch);
    if (!filled) return null;
    // A launch on values says its roles in its values: the start's checks read them in the role words laid on its config (`view`,
    // LaunchConfig.of), which go to no save.
    const kept = MachineBuild.kept(filled.config, launch);
    const laid = filled.view?.[AliasRoles.KEY] || null;
    const { config, refused } = cellConfigChecked(kept, launch.file, laid ? { ...kept, [AliasRoles.KEY]: laid } : kept);
    if (refused) throw new Error(refused);
    // The build the plan's Start saves, over the config a start keeps; none is a launch on fields (MachinePlanStart.run: its config alone).
    return { config, view: laid ? { ...config, [AliasRoles.KEY]: laid } : config, cacheModels: filled.cacheModels, values: filled.values ?? null,
             skipped: filled.skipped || [], unplaced: filled.unplaced || [], build: filled.build ? filled.build.over(config) : null };
  };
  if (BOARD_VIEW.isMachine) DiskActions.bind(document, {
    disk: () => ModelDisk.of(machinePageNode(), MACHINE_MODELS.picked, ui.accountRole === "admin"),
    library: () => ({ rows:state.models, artifacts:state.artifacts }), config:launchConfig, refresh:refreshTopology, name: (mark) => CellName.ofMark(mark, ownName),
    source: (host) => {
      const id = MACHINE_BUILD.inspected;
      const runnerOf = (name, number) => runnerRegistry().find((row) => row.id === name) || MACHINE_BUILD.engineRow(name, number);
      if (!id) {
        const launch = MACHINE_BUILD.launch();
        if (launch?.host !== host || MACHINE_BUILD.model !== MACHINE_MODELS.picked) return null;
        return { launch, file:launch.file, runner:runnerOf(launch.runner, launch.engineId), ownLine:MACHINE_BUILD.launchAliases()?.row?.ownLine };
      }
      const server = machinePageNode()?.servers?.find((item) => MachineMap.idOf(item) === id);
      const config = server?.slotConfig;
      if (!config) return null;
      const runner = runnerOf(cellRunnerId(config), server.engineId);
      const groups = ON_DEMAND.groups().forHost(host);
      const group = !ON_DEMAND.read()?.answer || groups.some((item) => item.unreadable) ? null : groups.some((item) => item.member(id));
      return { id, runner, group, config, ownLine:server.ownLine, file:config[server.ownLine?.modelField || runner?.modelFiles?.[0]], cacheModels:server.cacheModels, values:server.slotValues, engineId:server.engineId };
    },
  });
  MACHINE_BUILD.bind(document, {
    trainNode: () => machinePageView(machinePageNode()), patch: patchMachinePage, saved: () => refreshTopology(),
    // The launch the builder holds is chosen on the map under its key, and the builder lets that choice go itself (issue #171): when it
    // has nothing picked, or takes the lock off, there is no launch on the rack to be chosen. `release` is the choice's own way out —
    // it also drops the plan laid for that cell, which is the launch's too, and leaves another cell's choice alone.
    ask: (fresh) => LAUNCH_CATALOG.read(fresh), choose: (key) => { MACHINE_PICK.cellId = String(key); },
    unchoose: (key) => { MACHINE_PICK.release(key); }, redraw: renderTopology,
    // A stopped configuration released from its lock picks its model on the list, so the builder keeps building it (issue #49).
    models: MACHINE_MODELS,
    trained: (file) => modelsByPath().get(file)?.ggufMeta?.contextLength,
    defaults: () => state.config || {}, notes: () => ({ texts: MACHINE_MODELS.texts, unread: MACHINE_MODELS.unread }),
    config: launchConfig,
    // The line of a build as it is (the review's point 3 on !1149): its values by alias ID where it keeps them, its engine ID where its record
    // names one — a line of a moved engine is said of its values, never made again out of its fields —, and the machine it starts on where
    // the asker names one (`hostId`: the folder of the version there, the review of !1202, finding 2).
    preview: (config, values = null, engineId = "", hostId = "") => api("/api/llama-command-preview", { method: "POST",
      body: { config, runnerCommand: true, ...(values ? { values } : {}), ...(engineId ? { engineId } : {}), ...(hostId ? { hostId } : {}) } }),
    write: (path, body, signal) => api(path, { method: "POST", body, signal }), admin: () => ui.accountRole === "admin",
    // What is said of an assembly's start over its conversation is the on-demand screen's, drawn from the reading it holds.
    startWords: (cellId) => ON_DEMAND.startHtml(cellId),
    // The card «По умолчанию» (#651 step 5.4d): what the caravan sets at a new start, by the start's own computation, ordered by the
    // stars of /params — the one AliasFavorites of the page, which the Settings tab stars too.
    caravan: (launch) => LaunchConfig.caravan(launch), favorites: () => LAUNCH_CATALOG.favorites,
    aliases: (fresh) => AliasCatalogReader.PAGE.read(fresh),
  });
  // A cell dragged on the rack, a handle moved, and the plan's Start and Cancel (machine-plan.js). Every cell by its cellId.
  // A launch built under the map is a cell that is not made yet, with no cellId and no port: its Start makes it on its machine — the save with
  // no cellId, which names the cell it made — with the config a start keeps of it, or starts the cell that keeps its assembly already, as
  // the controller names it (launch-target.js, issue #110, #122). The questions name the cells as the page shows them (issue #102); the kept
  // cell is read as the page reads it (machinePageView), so one still stopping is one that runs and nothing starts on it (issue #124).
  // A cell of the machine as the plan's Start saves it (build-values.js PlannedBuild, #651 step 5): a build on values keeps its values, the
  // plan's roles placed in them by the form's rule; a build the plan cannot be laid over is refused in words, before anything is asked.
  const plannedBuild = (server, cellId) => {
    const runner = cellRunnerId(server?.slotConfig);
    return PlannedBuild.read({ server, row: runnerRegistry().find((r) => r.id === runner) || { id: runner }, cell: MACHINE_PICK.shownOf(cellId) });
  };
  const launchTarget = new LaunchTarget({
    launch: () => MACHINE_BUILD.launch(), config: launchConfig, build: plannedBuild,
    same: (hostId, config, values = null, engineId = "") => api("/api/topology/server-cell/same-assembly", { method: "POST",
      body: { hostId, config, ...(values ? { values } : {}), ...(engineId ? { engineId } : {}) } }),
    map: (plan) => new MachineMap(machinePageNode(), { cells: MACHINE_PICK.cells, plan, launch: MACHINE_BUILD.server() }),
    seen: (cellId) => (machinePageView(machinePageNode())?.servers || []).find((s) => MachineMap.idOf(s) === String(cellId)) || null,
    notify: toast,
    // A word typed that its alias's template refuses (the review's Important F on 0558c3771), or a model of its own Python code that the launch
    // does not trust (issue #154; the Power of such a launch is shut before it comes to that, issue #703): said, and nothing saved or started.
    refused: (config) => MACHINE_BUILD.refusal(config),
  });
  const savedTarget = new SavedTarget({
    map: (plan) => new MachineMap(machinePageNode(), { cells: MACHINE_PICK.cells, plan }), build: plannedBuild, read: () => refreshTopology(), notify: toast,
  });
  const group = new LaunchGroup({
    demand: ON_DEMAND, match: (plan, notify) => launchTarget.match(plan, notify), redraw: renderTopology,
    confirm: (words) => appConfirm(words, { danger: false, confirmLabel: t("pathEnableGroup") }),
  });
  MACHINE_BUILD.launchGroup = group;
  document.addEventListener("click", (event) => {
    const enable = event.target.closest?.("[data-enable-launch-group]");
    if (enable && !enable.disabled) group.enable(MACHINE_BUILD.plan, enable.dataset.enableLaunchGroup);
    if (event.target.closest?.("[data-launch-models]")) {
      const tab = document.getElementById("machine-edge-models");
      MachineDrawer.show(tab, "pinned");
      tab.querySelector(".edge-label").focus();
    }
  });
  // The phase as the page reads it (machinePageView): a cell a plan gives way to is waited for until its memory is free, not until the
  // topology first says "stopped" — the card held 31 GB ~4 s longer, and the start would have gone onto a full card (issue #124).
  const phaseOf = (cellId) => {
    const server = (machinePageView(machinePageNode())?.servers || []).find((s) => MachineMap.idOf(s) === String(cellId));
    return server ? MachineMap.phase(server) : "";
  };
  MACHINE_DRAG.bind(document, {
    cells: () => MACHINE_PICK.cells, node: machinePageNode, chosenId: () => MACHINE_PICK.cellId,
    place: (facts, node) => CellFit.of(facts).place(node),
    choose: (cellId, node = "") => { MACHINE_BUILD.inspect(cellId, node); MACHINE_PICK.cellId = String(cellId); MACHINE_PICK.show(document); },
    patch: patchMachinePage,
    bring: (cellId) => MACHINE_PICK.bringRow(document, cellId),
    // A working cell dragged off the lanes is stopped by its own confirmed Stop: its power switch where the page has the builder — the cell
    // window has no Stop since issue #87 — and the Stop of its row opened beside the rack where it has none.
    stop: (cellId) => document.querySelector(`${LaunchSafety.toggleOf(cellId, "power")}[data-node-cell-stop], [data-t="machine-model-stop"][data-t-id="${CSS.escape(String(cellId))}"]`)?.click(),
    name: (cellId) => MACHINE_PICK.nameOf(cellId),
    notify: toast,
    // The places beside the lanes (issue #456): a row of the list carried into an on-demand group or out of it, by the same pointer.
    aside: ON_DEMAND.drop,
    // A part of a saved assembly's model, taken by its row in the Place node (issue #504): the row as the builder drew it.
    parts: (cellId, kind) => MACHINE_BUILD.carryOf(cellId, kind),
  });
  new MachinePlanStart({
    save: (body) => api("/api/topology/server-cell/save-config", { method: "POST", body: JSON.stringify(body) }),
    act: (cellId, action) => cellServiceAction(cellId, action),
    phase: async (cellId) => { await refreshTopology().catch(() => {}); return phaseOf(cellId); },
    name: (cellId) => MACHINE_PICK.shownOf(cellId),
  }).bind(document, {
    target: async (plan) => {
      if (MACHINE_BUILD.owns(plan.cellId)) {
        const train = MACHINE_BUILD.train;
        if (!train?.ready(plan)) { toast(t("trainUnconfirmed")); return null; }
        const owner = train.local;
        const ready = () => train.local === owner && train.ready(plan);
        const key = plan.key();
        const target = await launchTarget.of(plan);
        if (!target || !ready() || key !== plan.key() || !ON_DEMAND.admin()) return null;
        const allowed = await group.allow(plan, target);
        if (!allowed) return null;
        return { ...allowed, verify: async () => ready() && await allowed.verify() && train.local === owner && owner.verifyStops(train, plan) };
      }
      return savedTarget.of(plan);
    },
    confirm: (question) => appConfirm(question, { danger: false, confirmLabel: t("dlgStartLabel"), scene: "start" }),
    notify: toast,
    redraw: renderTopology,
    // The launch built under the map is a cell now, with a row and a name of its own, chosen by that name: the builder's places are empty for
    // the next one, whatever the start does next.
    made: (key, cellId) => {
      if (key !== MachineBuild.KEY) return;
      MACHINE_BUILD.made();
      MACHINE_BUILD.inspect(cellId);
      MACHINE_PICK.cellId = String(cellId);
    },
  });
  // The loaded quant's chip in a cell's window (quant-card.js, issue #73): a press opens its card, and the card stays open past the drawings.
  QUANT_CARD.bind(document);
  // The path's Model step (issue #747): the model's name on its way while it is pointed at, and the presses of what is written of the model.
  if (BOARD_VIEW.isMachine) PATH_LINE.bind(document);
  if (BOARD_VIEW.isMachine) MODEL_TEXT.bind(document, { redraw: renderTopology, notify: toast, bring: RoomScroll.bring });
  // Where the quant step's row of bars stands (quant-place.js, issue #749): its arrows, the wheel, the keys, bound once on the document; the
  // drawing is the builder's, and what was under the eyes stays there across its drawings.
  QUANT_PLACE.bind(document);
  // A click on a machine's glance opens the machine's page (board-view.js) in this tab (the owner,
  // 2026-10-12: the card itself opens, no "↗ Open"; 2026-10-17: in this tab, not in a window of
  // its own). The machine's name is the card's link, and a link is the browser's: a click on it,
  // with a modifier or without, goes where the browser takes it. A click on the card's body follows
  // that link. What has a click of its own keeps it: a history chart opens its chart, a button is a
  // button. Bound once, on the lane, which is static.
  $("topologyLlamaServers")?.addEventListener("click", (e) => {
    if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    const card = e.target.closest?.(".machine-glance[data-node-id]");
    if (!card || e.target.closest?.("[data-open-chart],[data-open-route-activity],a,button,input,select,textarea")) return;
    card.querySelector?.("[data-machine-open]")?.click?.();
  });

  // The cell editor's model-cache purge button (the editor node stands in the Settings tab, issue #195;
  // the dialog's Apply/Cancel and their handlers went with the dialog — the tab's foot carries Apply and Discard).
  $("tr-purgeCache")?.addEventListener("click", purgeRemoteModelCache);
  // Redraw Server Stats charts when card is opened (canvas has zero size while closed)
  document.querySelector(".topology-server-stats-card")?.addEventListener("toggle", () => {
    const samples = SampleSpan.last(systemSamples(ui.latestSystemMonitor), 600);
    if (samples.length) drawTopologyServerStats(samples);
  });
  setupLangSelect();
  // System lives on its own page now (/system: Controller, llama.cpp,
  // Security, Diagnostics tabs) — the header button just navigates.
  $("systemInfoBtn")?.addEventListener("click", () => { window.location.href = "/system"; });
  $("usageStatsBtn")?.addEventListener("click", openUsageStatsModal);
  $("boardIncidentsBtn")?.addEventListener("click", openIncidentsModal);
  $("confirmCancel").addEventListener("click", closeConfirmModal);
  $("confirmDelete").addEventListener("click", () => {
    if (ui.pendingConfirm) ui.pendingConfirm();
  });
  $("confirmOverlay").addEventListener("click", (event) => {
    if (event.target.id === "confirmOverlay") closeConfirmModal();
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !$("confirmOverlay").hidden) { closeConfirmModal(); return; }
    // The cell editor's dialog went with issue #195: its Escape, backdrop and Ctrl+Enter went with it. The editor
    // stands in the Settings tab now, and the tab's foot carries Apply — no screen of its own to dismiss or submit.
    if (event.key === "Escape" && topologyPointerDrag) clearTopologyPointerDrag();
  });
  document.addEventListener("pointermove", (event) => {
    if (!topologyPointerDrag) return;
    document.querySelectorAll("[data-topology-proxy-input]").forEach((target) => target.classList.remove("drag-over"));
    document.querySelectorAll("[data-topology-llama-input]").forEach((target) => target.classList.remove("drag-over"));
    document.querySelectorAll("[data-topology-cloud-input]").forEach((target) => target.classList.remove("drag-over"));
    document.querySelectorAll("[data-topology-router-input]").forEach((target) => target.classList.remove("drag-over"));
    // route-router / proxy-router → target a router input.
    topologyRouterInputAtPoint(event.clientX, event.clientY)?.classList.add("drag-over");
    drawLiveTopologyCable(event.clientX, event.clientY);
  });
  document.addEventListener("pointerup", (event) => {
    if (!topologyPointerDrag) return;
    const payload = { ...topologyPointerDrag };
    // route-router / proxy-router: re-bind the proxy to the dropped router
    const routerEl = topologyRouterInputAtPoint(event.clientX, event.clientY);
    clearTopologyPointerDrag();
    if (!routerEl || !payload.proxyId) return;
    rebindProxyRouter(payload.proxyId, routerEl.dataset.routerId).catch((err) => toast(err.message));
  });
  window.addEventListener("resize", () => {
    if (activeView === "topology") requestAnimationFrame(() => { drawTopologyCables(); if (ui.topologyCanvasRouterId) drawCanvasConnectors(); });
  });
  // The router card is sticky (stays centred on scroll) → redraw cables so they
  // keep tracking it. rAF-throttled; only on the topology view.
  let _scrollCablePending = false;
  const redrawCablesOnScroll = () => {
    if (activeView !== "topology" || _scrollCablePending) return;
    _scrollCablePending = true;
    requestAnimationFrame(() => { _scrollCablePending = false; drawTopologyCables(); });
  };
  window.addEventListener("scroll", redrawCablesOnScroll, { passive: true });
  // The board's columns scroll on their own (1.3.548): an element's scroll does not bubble, so it is heard on the way down.
  // Only a column of the board counts — a list or a terminal scrolling inside a card would redraw the cables for nothing.
  // A body that is not at its top is `scrolled`: the line under its column's title, which stands over it, then shows (columns.css).
  // The title names the section the body shows at its top: the machines' column holds the cloud providers too (board-heads.js; issue #83).
  document.addEventListener("scroll", (event) => {
    const column = event.target;
    if (!column?.classList?.contains?.("board-scroll")) return;
    column.classList.toggle("scrolled", Number(column.scrollTop) > 0);
    COLUMN_HEADS.follow(column);
    redrawCablesOnScroll();
  }, { capture: true, passive: true });
  if (typeof ResizeObserver !== "undefined") {
    const board = document.querySelector(".topology-board");
    if (board) {
      let pending = false;
      const observer = new ResizeObserver(() => {
        if (activeView !== "topology" || pending) return;
        pending = true;
        requestAnimationFrame(() => {
          pending = false;
          drawTopologyCables();
        });
      });
      observer.observe(board);
    }
  }
  bindMonitorDrawer();
  bindTooltips();
  // Board renders deferred while a select/text field held focus (see
  // topologyInteractionActive) land here once the focus moves on. The timeout
  // lets document.activeElement settle on the newly-focused element first.
  document.addEventListener("focusout", () => setTimeout(flushPendingTopologyRender, 60));
  // The loader hides the moment the board is actually populated — polling the
  // DOM beats awaiting the init chain, whose slowest call (/api/state tail)
  // can finish many seconds after the topology already rendered. Populated is
  // the page's own word: refreshTopology marks it ready once the board is drawn,
  // or the page says why it is not. It waited for a cell's card, and a board with
  // no machine — a first run — or the main board, which shows no cells since the
  // machines' windows (2026-10-11), kept the loader up for the whole 15 s.
  const boardReady = new Promise((resolve) => {
    const t0 = Date.now();
    (function tick() {
      const said = document.body?.dataset.tState;
      if (said === "ready" || said === "error" || Date.now() - t0 > 15000) resolve();
      else setTimeout(tick, 120);
    })();
  });
  boardReady.then(hideAppLoader);
  try {
    BootStep.waitsFor("/api/state");
    await loadState();
    BootStep.waitsFor("/api/topology");
    setActiveView(activeView);
    // Readiness is NOT marked here. loadState() brings /api/state — service,
    // cpu, gpu — but the board's own content is /api/topology, and marking
    // ready on the former announced a populated board 1.5 s before it had a
    // single card on it. refreshTopology() marks it once it has actually
    // rendered; forcing an extra fetch here instead would double the fleet
    // probing every page load, which four parallel test workers turn into
    // eight round trips over the LAN.
  } catch (err) {
    hideAppLoader();
    // Say WHY, and say it now: a page left at "loading" makes every waiter
    // time out slowly with nothing to show for the wait.
    markPageState("error", err.message);
    toast(err.message);
  }
  // Once at boot, then hourly-ish. This is the only owner now — refreshTopology
  // used to call it as well, on every 1.5-5s tick, and the two fired in the
  // same boot tick besides.
  fetchProxyDailyStats().catch(() => {});
  setInterval(() => fetchProxyDailyStats().catch(() => {}), 60_000);
  fetchModelPricing().catch(() => {});
  setInterval(() => fetchModelPricing().catch(() => {}), 24 * 3600 * 1000);
  refreshRouteErrBadges().catch(() => {});
  setInterval(() => refreshRouteErrBadges().catch(() => {}), 60_000);
});
