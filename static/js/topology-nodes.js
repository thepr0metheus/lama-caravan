// Host-centric nodes view: server cards, telemetry mounts, incidents, models bar. The names below are the ones this module has always given, one
// line each, over the classes the file was cut into (#687): the pages and their pins reach the board by them.
import { LlamaBuild } from "./llama-build.js";
import { cellJobs, cellRunnerId } from "./model-jobs.js";
import { CellError } from "./cell-error.js";
import { CellLife } from "./cell-life.js";
import { CellName } from "./cell-name.js";
import { ServerCard } from "./server-card.js";
import { ServerDetail } from "./server-detail.js";
import { HostWords } from "./host-words.js";
import { NodeGpu } from "./node-gpu.js";
import { NodeEngines } from "./node-engines.js";
import { NodeLaunchers } from "./node-launchers.js";
import { MachineLane } from "./machine-lane.js";
import { NodesLane } from "./nodes-lane.js";
import { LaneIncidents } from "./lane-incidents.js";
import { NodeFold } from "./node-fold.js";
import { drawTopologyCables } from "./cables.js";
import { renderTopology } from "./topology-render.js";
import { $ } from "./utils.js";
// The record rule lives beside the vocabulary (model-jobs.js); the card's modules import it from here.
export { cellJobs, cellRunnerId };
export { CellName, CellWay, LaidRow, LaunchFacts } from "./cell-name.js";

export const topologyNodesViewOn = NodeFold.viewOn;
export const _collapsedNodes = NodeFold.collapsed;

/**
 * What the board does with a machine's fold and with the view mode: the click on a machine's head folds or unfolds it (kept in the
 * browser by NodeFold, the lane drawn again, the cables drawn after it), and the lane says which view it is in. Nothing here runs
 * when the module loads, so the faces below over it reach it only when a page asks.
 */
class NodeFolding {
  static toggle(nodeId) {
    if (NodeFold.collapsed.has(nodeId)) NodeFold.collapsed.delete(nodeId);
    else NodeFold.collapsed.add(nodeId);
    NodeFold.persistCollapsedNodes();
    renderTopology();
    requestAnimationFrame(drawTopologyCables); // anchors moved (card ↔ rail)
  }

  static applyViewMode() {
    // Node view renders INTO the Llama Servers lane (so the Proxy column + SVG
    // cables stay intact). Here we only reflect the toggle's pressed state.
    const lane = $("topologyLlamaServers");
    if (lane) lane.classList.toggle("nodes-mode", NodeFold.viewOn);
    // Widen the servers lane over the stats column (col3+col4) in node mode.
    const lanes = document.querySelector(".topology-lanes");
    if (lanes) lanes.classList.toggle("nodes-on", NodeFold.viewOn);
  }
}

export function hostAgeText(...args) {
  return HostWords.hostAgeText(...args);
}

export function scoutOldChipHtml(...args) {
  return HostWords.scoutOldChipHtml(...args);
}

export function hostSilenceHtml(...args) {
  return HostWords.hostSilenceHtml(...args);
}

export function scoutDisconnectBtnHtml(...args) {
  return HostWords.scoutDisconnectBtnHtml(...args);
}

export function toggleNodeCollapsed(...args) {
  return NodeFolding.toggle(...args);
}

export function applyNodesViewMode(...args) {
  return NodeFolding.applyViewMode(...args);
}

export function nodeSparklineSvg(...args) {
  return NodeGpu.nodeSparklineSvg(...args);
}

export function gpuOutsideOwners(...args) {
  return NodeGpu.gpuOutsideOwners(...args);
}

export function gpuCellsOn(...args) {
  return NodeGpu.gpuCellsOn(...args);
}

export function gpuWhoHtml(...args) {
  return NodeGpu.gpuWhoHtml(...args);
}

export function gpuOutsideBar(...args) {
  return NodeGpu.gpuOutsideBar(...args);
}

export function gpuNameHtml(...args) {
  return NodeGpu.gpuNameHtml(...args);
}

export function nodeGpuRowHtml(...args) {
  return NodeGpu.nodeGpuRowHtml(...args);
}

export function engineSizeText(...args) {
  return NodeEngines.engineSizeText(...args);
}

export function engineRamText(...args) {
  return NodeEngines.engineRamText(...args);
}

export function engineVramText(...args) {
  return NodeEngines.engineVramText(...args);
}

export function nodeEngineStripHtml(...args) {
  return NodeEngines.nodeEngineStripHtml(...args);
}

export function nodeEngineShelfHtml(...args) {
  return NodeEngines.nodeEngineShelfHtml(...args);
}

export function nodeEngineGroupsHtml(...args) {
  return NodeEngines.nodeEngineGroupsHtml(...args);
}

export function caravanModelsWithoutCell(...args) {
  return NodeLaunchers.caravanModelsWithoutCell(...args);
}

export function llamaBuildChipHtml(...args) {
  return NodeLaunchers.llamaBuildChipHtml(...args);
}

export function nodeCaravanGroupHtml(...args) {
  return NodeLaunchers.nodeCaravanGroupHtml(...args);
}

export function nodeCaravanStripHtml(...args) {
  return NodeLaunchers.nodeCaravanStripHtml(...args);
}

export function nodeLaunchersHtml(...args) {
  return NodeLaunchers.nodeLaunchersHtml(...args);
}

export function nodeDriverWarningsHtml(...args) {
  return NodeLaunchers.nodeDriverWarningsHtml(...args);
}

export function nodeMemorySqueezeHtml(...args) {
  return NodeLaunchers.nodeMemorySqueezeHtml(...args);
}

export function firewallBadge(...args) {
  return HostWords.firewallBadge(...args);
}

export function formatUptime(...args) {
  return HostWords.formatUptime(...args);
}

export function nodeCellFilter(...args) {
  return NodeEngines.nodeCellFilter(...args);
}

// The names this module has always given, one line each, over the classes that moved (#687): the pages and their pins reach the card by them.
export function engineRunnerOf(srv) {
  return CellName.engineOf(srv);
}

export function classifyLlamaError(raw, tail = "") {
  return CellError.classify(raw, tail);
}

export function serverLifecycleBar(lcIdx, lcActiveStep, uptimeTxt = "", cfgAttrs = "") {
  return CellLife.bar(lcIdx, lcActiveStep, uptimeTxt, cfgAttrs);
}

export function nodeServerCardHtml(node, s, options = {}) {
  return ServerCard.html(node, s, options);
}

export function nodeServerDetailHtml(cellId) {
  return ServerDetail.html(cellId);
}

export function openNodeServerDetail(cellId) {
  ServerDetail.open(cellId);
}

// Parse "version: 362 (3ac3c20)" → { build: 362, commit: "3ac3c20" }: the one reading of the line (llama-build.js), which the words of a load
// that failed with a build read too (issue #155).
export function parseLlamaBuildVersion(vstr) {
  return LlamaBuild.of(vstr);
}

export function isControllerMachine(...args) {
  return HostWords.isControllerMachine(...args);
}

export function machineAt(...args) {
  return HostWords.machineAt(...args);
}

export function hostPowerTextKey(...args) {
  return HostWords.hostPowerTextKey(...args);
}

export function nodeComputeHtml(...args) {
  return MachineLane.nodeComputeHtml(...args);
}

export function nodeRoleWord(...args) {
  return HostWords.nodeRoleWord(...args);
}

export function nodeGroupName(...args) {
  return HostWords.nodeGroupName(...args);
}

export function machineMissingHtml(...args) {
  return MachineLane.machineMissingHtml(...args);
}

export function machinesLaneHtml(...args) {
  return MachineLane.machinesLaneHtml(...args);
}

export function machinePageView(...args) {
  return MachineLane.machinePageView(...args);
}

export function machineHeadOf(...args) {
  return MachineLane.machineHeadOf(...args);
}

export function machineSideHtml(...args) {
  return MachineLane.machineSideHtml(...args);
}

export function nodesLaneHtml(...args) {
  return NodesLane.nodesLaneHtml(...args);
}

export function parkLaneStats(...args) {
  return LaneIncidents.parkLaneStats(...args);
}

export function mountNodeTelemetry(...args) {
  return LaneIncidents.mountNodeTelemetry(...args);
}

export function toggleCtrlServerStats(...args) {
  return LaneIncidents.toggleCtrlServerStats(...args);
}

export function openIncidentsModal(...args) {
  return LaneIncidents.openIncidentsModal(...args);
}

export function closeIncidentsModal(...args) {
  return LaneIncidents.closeIncidentsModal(...args);
}

export function bindIncidentsModal(...args) {
  return LaneIncidents.bindIncidentsModal(...args);
}

// ── Models bar: two ways in ───────────────────────────────────────────────────
// The board no longer shows or edits where models live. It showed ONE path, and
// models now live in several stores (this disk, the libraries); the ✎ here was a
// second editor for what /models edits, with the stores next to it. What stays
// is the way to each page: what is on the disks, and what can be downloaded.
// Both open in a new tab — the board keeps running where it was.
