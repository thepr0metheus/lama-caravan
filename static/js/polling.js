// State loading and polling loops: loadState, monitors, live refresh.
import { BOARD_VIEW } from "./board-view.js";
import { CELL_CHAT } from "./cell-chat.js";
import { formatEventTime } from "./charts.js";
import { dirtyOptionalToggles } from "./constants.js";
import { appPrompt } from "./dialogs.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { ControllerSilence, PollPace } from "./poll-pace.js";
import { _nvidiaSmiSource } from "./remote-cells.js";
import { setState, state, topology, ui } from "./state.js";
import { proxyTelemetrySummary, refreshTopologyActivityState } from "./topology-activity.js";
import { activeView, applyTopologyUpdate, patchMachinePage, pressHeld, refreshTopology, renderAll } from "./topology-render.js";
import { $, api, escapeHtml, toast } from "./utils.js";
import { VersionChip } from "./version-chip.js";

export let liveRefreshTimer = null;

export function metricNumber(value) {
  const number = Number(value);
  return Number.isFinite(number) ? number : 0;
}

export function formatTps(value) {
  const number = metricNumber(value);
  if (number >= 100) return number.toFixed(1);
  if (number >= 10) return number.toFixed(2);
  return number.toFixed(3).replace(/0+$/, "").replace(/\.$/, "");
}

// formatCtxTokens lives in utils.js now (the config form needs it and
// polling.js imports the form); re-exported so its readers keep this import.
export { formatCtxTokens } from "./utils.js";

// The board's live beat. It was five seconds while the controller's own
// single server ran and 1.5 s otherwise; that server went with the
// controller's own cells in step 6.9, and 1.5 s is what the board has had.
export const LIVE_REFRESH_MS = 1500;
// The monitor's beat: the board polls the series once a second (startSystemMonitor), and /engines keeps its incidents block
// on the same beat (engines-incidents.js) — one period, not a second one that drifts from it.
export const MONITOR_BEAT_MS = 1000;
// How often the on-demand groups are read (issue #304): the monitor's beat repaints what is held, a new reading comes this often.
export const ON_DEMAND_BEAT_MS = 5000;

// The paces of the polls (poll-pace.js, issue #735): one reading on its way, and a longer wait after each failure. One pace to a reading,
// shared by every poll that takes it, so that two loops of a page do not ask for the same thing side by side:
// - the monitor series: the board's drawer (startSystemMonitor), the board's own beat (startTopologyMonitor), /engines
//   (engines-incidents.js);
// - the board's picture: the live beat of the board and of Routing (scheduleLiveRefresh), a machine's page (machine-engines.js), the
//   watch over a cell's start (remote-cells.js);
// - the on-demand groups (refreshOnDemand), between its readings of ON_DEMAND_BEAT_MS.
export const MONITOR_PACE = new PollPace(MONITOR_BEAT_MS);
export const TOPOLOGY_PACE = new PollPace(LIVE_REFRESH_MS);
export const ON_DEMAND_PACE = new PollPace(ON_DEMAND_BEAT_MS);

// Whether the controller answers what Routing asks of it, and since when it does not (issue #772): the panel under the board says so (pool-dock.js).
export const CONTROLLER_SILENCE = new ControllerSilence([TOPOLOGY_PACE, MONITOR_PACE, ON_DEMAND_PACE], { ask: () => liveAgain?.() });

/** What a failed reading says. Where nobody of the caravan answered (`api`: `data` is null) the page says that itself: the words of the browser and of a
 *  gateway are English, and name no caravan (issue #772). A refusal says its own. */
const missedWords = (err) => (err.data === null ? t("caravanSilent") : err.message);

/** A reading nobody pressed for failed, and the page says so in `words`, where nothing else is being said: the answer of a press stood there for a second
 *  before the words of a beat took its place (issue #772). The beat goes on, and its next failure says them. */
export function sayMissed(words) {
  if (!$("toast").classList.contains("show")) toast(words);
}

// The board's beat reads the topology alone. It read the header's checkout chip
// too, from /api/project-git, 17 times in 40 s on the live board (issue #84),
// though the controller's checkout changes only with a deploy: the chip comes
// with /api/state when the page opens and is read again when the page comes
// back into view (CheckoutChip). Before step 6.9 the beat fetched the whole
// /api/state for that chip: every 1.5 s per open tab the controller launched
// llama-server twice and ran a dozen git/systemctl/journalctl commands.
export async function refreshLiveState() {
  if (activeView !== "topology") return;
  try {
    await TOPOLOGY_PACE.poll(refreshTopology);
  } catch (err) {
    sayMissed(missedWords(err));
  }
}

// The header's chip names the controller's checkout — its branch, or the commit
// of its image — and that changes only with a deploy, after which the owner
// comes back to the tab: from the terminal (the window regains focus) or from
// another tab (the page is shown again). Either return reads the chip once; the
// two heard together are one reading, as a reading still on its way is.
export class CheckoutChip {
  constructor({ get = api, draw = () => VersionChip.show(), page = () => state, say = toast } = {}) {
    this.get = get;       // the read: GET of a path, its answer as a value
    this.draw = draw;     // the chip drawn again from the page's state
    this.page = page;     // the page's state, or null before /api/state came
    this.say = say;       // a refusal, in words
    this.reading = false;
  }

  // A page whose state never came has no chip of its own to draw (its header
  // says the build /health names, utils.js): nothing is read for it.
  async read() {
    const held = this.page();
    if (this.reading || !held) return;
    this.reading = true;
    try {
      held.projectGit = await this.get("/api/project-git");
      this.draw();
    } catch (err) {
      this.say(missedWords(err));
    } finally {
      this.reading = false;
    }
  }

  bind(doc, win) {
    doc.addEventListener("visibilitychange", () => { if (!doc.hidden) this.read(); });
    win.addEventListener("focus", () => this.read());
  }
}

export const CHECKOUT_CHIP = new CheckoutChip();

// Routing's beat: the topology alone, as the board's is (refreshLiveState). Its board is drawn from the topology and its cables from the monitor,
// and until 1.3.691 nothing read the topology again once the page was open: a row's "Serving now" and a cell's state held what the page opened
// with while the cables showed the requests moving on, after a row carried up or a limit reached alike (the owner, 2026-10-31: the words stay
// on the row until the page is reloaded). A reading that moves nothing the board draws redraws nothing (applyTopologyUpdate): 19 readings over
// 30 s on the live board, 129 ms each at the median, redrew it not once.
// That nobody answers the panel says, for as long as it is so (CONTROLLER_SILENCE): no word of the browser's passes by for it.
export async function refreshRoutingState() {
  try {
    await TOPOLOGY_PACE.poll(refreshTopology);
  } catch (err) {
    if (err.data !== null) sayMissed(err.message);
  }
}

// The next reading comes the picture's pace after this one: the beat after an answer, longer after a failure.
let liveAgain = null;   // sets the next reading for now, whatever wait it stands in
export function scheduleLiveRefresh(delay = LIVE_REFRESH_MS, read = refreshLiveState) {
  clearTimeout(liveRefreshTimer);
  liveAgain = () => scheduleLiveRefresh(0, read);
  liveRefreshTimer = setTimeout(async () => {
    await read();
    scheduleLiveRefresh(TOPOLOGY_PACE.delay(), read);
  }, delay);
}

export async function loadState() {
  // Read both in parallel. An unknown membership would briefly offer a stopped member an ordinary Start.
  const [state] = await Promise.all([api("/api/state"), BOARD_VIEW.isMachine ? refreshOnDemand() : null]);
  setState(state);
  dirtyOptionalToggles.clear();
  renderAll();
  scheduleLiveRefresh();
}


export const monitorState = {};
export const monitorInflight = {};
export let systemMonitorTimer = null;
let onDemandInflight = null;
export let topologyMonitorTimer = null;

export function monitorTarget(kind) {
  return kind === "nvidia-smi" ? $("monitorNvidia") : null;
}

export function monitorIntervalInput(kind) {
  return kind === "nvidia-smi" ? $("monitorIntervalNvidia") : null;
}

export function monitorStorageKey(kind) {
  return `llamacpp-monitor-interval-${kind}`;
}

export function monitorIntervalMs(kind) {
  const input = monitorIntervalInput(kind);
  const value = Math.max(Number(input?.value || 1), 1);
  return Math.min(value, 30) * 1000;
}

export function restoreMonitorInterval(kind) {
  const input = monitorIntervalInput(kind);
  if (!input) return;
  const saved = localStorage.getItem(monitorStorageKey(kind));
  if (!saved) return;
  const value = Math.max(Number(saved), 1);
  if (Number.isFinite(value)) input.value = String(Math.min(value, 30));
}

export function saveMonitorInterval(kind) {
  const input = monitorIntervalInput(kind);
  if (!input) return;
  const value = Math.max(Number(input.value || 1), 1);
  const normalized = Math.min(value, 30);
  input.value = String(normalized);
  localStorage.setItem(monitorStorageKey(kind), String(normalized));
}

export async function refreshMonitor(kind) {
  if (kind === "system") {
    await refreshSystemMonitor();
    return;
  }
  const target = monitorTarget(kind);
  if (!target || monitorInflight[kind]) return;
  monitorInflight[kind] = true;
  try {
    // nvidia-smi: route to selected source (local controller or remote client)
    const url = (kind === "nvidia-smi" && _nvidiaSmiSource !== "local")
      ? `/api/topology/client-monitor?hostId=${encodeURIComponent(_nvidiaSmiSource)}&kind=nvidia-smi`
      : `/api/monitor/${kind}`;
    const data = await api(url);
    const stamp = Dating.of(lang).clock(data.time || Date.now() / 1000);
    if (data.html) {
      target.innerHTML = `<span class="monitor-stamp">[${stamp}] ${data.source || kind}</span>\n\n${data.html}`;
    } else {
      target.textContent = `[${stamp}] ${data.source || kind}\n\n${data.output || "no output"}`;
    }
  } catch (err) {
    const previous = target.innerHTML;
    const hasSnapshot = target.textContent.trim() && target.textContent.trim() !== "hover to start";
    if (hasSnapshot) {
      const stamp = Dating.of(lang).clock(new Date());
      target.innerHTML = `<span class="monitor-stamp">[${stamp}] refresh failed: ${escapeHtml(err.message)}; keeping previous snapshot</span>\n\n${previous}`;
    } else {
      target.textContent = err.message;
    }
  } finally {
    monitorInflight[kind] = false;
  }
}

export function startMonitor(kind) {
  if (!kind) return;
  if (kind === "system") {
    startSystemMonitor();
    return;
  }
  clearInterval(monitorState[kind]);
  refreshMonitor(kind);
  monitorState[kind] = setInterval(() => refreshMonitor(kind), monitorIntervalMs(kind));
}

export function stopMonitor(kind) {
  if (kind === "system") {
    stopSystemMonitor();
    return;
  }
  clearInterval(monitorState[kind]);
  monitorState[kind] = null;
}

export function bindMonitorDrawer() {
  ["nvidia-smi"].forEach(restoreMonitorInterval);
  document.querySelectorAll("[data-monitor-kind]").forEach((tab) => {
    const kind = tab.dataset.monitorKind;
    tab.addEventListener("mouseenter", () => startMonitor(kind));
    tab.addEventListener("focusin", () => startMonitor(kind));
    tab.addEventListener("mouseleave", () => stopMonitor(kind));
    tab.addEventListener("focusout", () => stopMonitor(kind));
  });
  ["monitorIntervalNvidia"].forEach((id) => {
    $(id)?.addEventListener("change", () => {
      const kind = "nvidia-smi";
      saveMonitorInterval(kind);
      if (monitorState[kind]) startMonitor(kind);
    });
  });
  $("systemMonitorRetention")?.addEventListener("change", saveSystemMonitorRetention);
}

export function renderSystemMonitor(data) {
  ui.latestSystemMonitor = data;
  if (activeView === "topology" && topology) {
    refreshTopologyActivityState();
  }
}

// ── end Request History ────────────────────────────────────────────────────

// The monitor series, held here and topped up rather than refetched. The full
// payload is ~3.4 MB — ten minutes of samples plus the token-speed points — and
// the poll below runs once a SECOND, so every tick used to re-download the
// entire history to learn one new sample. Per open tab.
//
// Ask with ?since=<newest we hold>; the server marks such a reply `partial` and
// sends only what is newer. A reply without that flag is a whole series (first
// load, or a server that predates this) and replaces what we have.
let _monitorSince = 0;

// The machines with a scout, second by second (the payload's `hosts`, rows
// stamped by each scout's own clock): topped up per machine like the samples,
// and trimmed by that machine's own newest row.
export function mergeHostRows(old, add, retention = 600) {
  const out = { ...(old || {}) };
  for (const [id, rows] of Object.entries(add || {})) {
    const have = out[id] || [];
    const last = have.length ? have[have.length - 1].t : 0;
    const joined = have.concat((rows || []).filter((r) => r && r.t > last));
    const newest = joined.length ? joined[joined.length - 1].t : 0;
    const start = joined.findIndex((r) => r.t >= newest - retention);
    out[id] = start > 0 ? joined.slice(start) : joined;
  }
  return out;
}

// What the board holds of each machine — "id:t,id:t", the newest row of each.
// A machine it does not name comes back whole: one that appeared later keeps
// its ten minutes.
export function hostsHeld(hosts) {
  return Object.entries(hosts || {})
    .filter(([, rows]) => rows && rows.length)
    .map(([id, rows]) => `${id}:${rows[rows.length - 1].t}`)
    .join(",");
}

function mergeMonitor(payload) {
  const prev = ui.latestSystemMonitor;
  if (!payload?.partial || !prev) {
    _monitorSince = payload?.newestSample || 0;
    return payload;
  }
  const cutoff = (payload.time || 0) - (payload.retentionSeconds || 600);
  const join = (old, add) => {
    const out = (old || []).concat(add || []);
    // Trim by the server's own retention so the arrays cannot grow forever in a
    // tab left open for days — the server drops old samples, and if we did not
    // we would keep drawing points it has already forgotten.
    const start = out.findIndex((s) => (s?.time || 0) >= cutoff);
    return start > 0 ? out.slice(start) : out;
  };
  const incidentCutoff = (payload.time || 0) - (payload.incidentRetentionSeconds || 86400);
  const joinIncidents = (old, add) => {
    const out = (old || []).concat(add || []);
    const start = out.findIndex((s) => (s?.time || 0) >= incidentCutoff);
    return start > 0 ? out.slice(start) : out;
  };
  const merged = {
    ...payload,
    samples: join(prev.samples, payload.samples),
    // Incidents keep their own retention, which is far longer than the sample
    // window — trimming them on the sample cutoff would erase the log.
    incidents: joinIncidents(prev.incidents, payload.incidents),
    hosts: mergeHostRows(prev.hosts, payload.hosts),
  };
  _monitorSince = payload.newestSample || _monitorSince;
  return merged;
}

function monitorUrl() {
  if (!_monitorSince) return "/api/system-monitor";
  const held = hostsHeld(ui.latestSystemMonitor?.hosts);
  return `/api/system-monitor?since=${_monitorSince}${held ? `&hostsSince=${encodeURIComponent(held)}` : ""}`;
}

// A beat of the monitor, and of the groups with it; `draw` draws what the monitor said. A machine's page asks for its groups beside the monitor (issue #772):
// after its answer, the heavier one, they came up to 4 s late, and not at all while it did not come. Every mark of Routing is the groups' (issue #754): it draws
// the two at once, and asks beside a monitor that is late or waits after a failure; the topology's beat draws what came. How often the groups are asked stays
// their own pace's.
async function monitorBeat(draw) {
  if (BOARD_VIEW.isMachine || (window.ROUTER_STANDALONE && !MONITOR_PACE.due())) void refreshOnDemand();
  await MONITOR_PACE.poll(async () => {
    // Timeout matters: without it one hung request (e.g. during a service restart) leaves the pace's reading on its way for good and silently kills this poll
    // loop until the page is reloaded.
    ui.latestSystemMonitor = mergeMonitor(await api(monitorUrl(), { signal: AbortSignal.timeout(4000) }));
    if (!BOARD_VIEW.isMachine) await refreshOnDemand();
    draw();
  });
}

export async function refreshSystemMonitor() {
  try {
    await monitorBeat(() => renderSystemMonitor(ui.latestSystemMonitor));
  } catch (err) {
    const status = $("systemMonitor")?.querySelector(".system-monitor-status");
    if (status) status.textContent = `refresh failed: ${err.message}`;
  }
}

export function startSystemMonitor() {
  clearInterval(systemMonitorTimer);
  refreshSystemMonitor();
  systemMonitorTimer = setInterval(refreshSystemMonitor, MONITOR_BEAT_MS);
}

// One reader on the existing monitor beat. Opening and gestures share a preview in flight.
// A write always needs a later read, even if the panel has since closed.
class GroupRead {
  constructor(extended) {
    this.extended = extended;
    this.host = BOARD_VIEW.machine;
  }

  static start(force) {
    const machine = BOARD_VIEW.isMachine;
    if (!machine && !window.ROUTER_STANDALONE) return;
    const previous = onDemandInflight;
    const extended = machine && !!(force || document.querySelector?.("#machine-edge-builds[data-open]"));
    if (previous && force !== true && previous.host === BOARD_VIEW.machine && (!extended || previous.extended)) return previous.done;
    if (!force && !ON_DEMAND_PACE.due()) return;
    if (!force && ui.latestOnDemand && Date.now() - ui.latestOnDemand.at < ON_DEMAND_BEAT_MS) return;
    const next = onDemandInflight = new GroupRead(extended);
    next.done = next.read(previous, force);
    return next.done;
  }

  // A plain reading has no process reports. Keep uncertainty for the same membership
  // until the scout reports again, without retaining a transfer decision or revision.
  retain(answer, held, seen) {
    if (this.extended || !this.host || !held?.answer || (seen && seen > (held.seen || 0))) return;
    const previous = new Map(held.answer.groups.filter(g => g?.id).map(g => [g.id, g]));
    for (const group of answer.groups) {
      const before = previous.get(group?.id);
      if (!before || before.hostId !== group.hostId || !Array.isArray(before.cells) || !Array.isArray(group.cells)) continue;
      const runs = new Map(before.cells.filter(c => !c?.gone && c?.run).map(c => [c.cellId, c.run]));
      for (const cell of group.cells) {
        const run = runs.get(cell?.cellId);
        if (!cell || cell.gone || cell.run || !run) continue;
        if (["unknown", "leaving", "failed", "stopped"].includes(run.state)) cell.run = { state: run.state, card: run.card, error: run.error };
      }
    }
  }

  // Reject unusable replies inside the pace, before the page recovers its last picture.
  async fetch() {
    const path = "/api/on-demand/groups" + (this.extended ? "?hostId=" + encodeURIComponent(this.host) + "&transfers=1" : "");
    const answer = await api(path, { signal: AbortSignal.timeout(4000) });
    if (!Array.isArray(answer?.groups) || answer.ok === false) throw new Error(t("machineBuildsUnknown"));
    return answer;
  }

  async read(previous, force) {
    if (previous) await previous.done;
    if (onDemandInflight !== this) return false;
    const held = ui.latestOnDemand;
    let result;
    try {
      // A gesture or a write waits for the previous request, but skips the automatic retry delay.
      const answer = force ? await this.fetch() : await ON_DEMAND_PACE.poll(() => this.fetch());
      if (force) ON_DEMAND_PACE.answered();
      const seen = topology?.nodes?.find(node => node.id === this.host)?.lastSeen;
      this.retain(answer, held, seen);
      result = { answer, seen, extended: this.extended };
    } catch (err) {
      result = { ...held, answer: held?.answer || null, error: String(err?.message || err) };
    }
    if (onDemandInflight !== this) return false;
    onDemandInflight = null;
    if (ui.latestOnDemand !== held || this.host !== BOARD_VIEW.machine) return false;
    ui.latestOnDemand = { ...result, at: Date.now() };
    if (BOARD_VIEW.isMachine) {
      // What a press holds in the block, written anew, would be another button, and its click would not come: the block waits with the board (issue #764).
      if (pressHeld()) applyTopologyUpdate(); else patchMachinePage();
      // What becomes of a message to an assembly is the groups' to say, and the block the conversation stands in may be the very same as before.
      CELL_CHAT.page.mounted(document);
    }
    return !result.error;
  }
}

export async function refreshOnDemand(force = false) {
  return GroupRead.start(force);
}

export function stopSystemMonitor() {
  clearInterval(systemMonitorTimer);
  systemMonitorTimer = null;
}

export async function refreshTopologyMonitor() {
  if (activeView !== "topology" || systemMonitorTimer) return;
  // Of a controller that does not answer nothing comes to draw the page by: it says so by its own beat.
  if (window.ROUTER_STANDALONE && CONTROLLER_SILENCE.since !== null) refreshTopologyActivityState();
  try {
    await monitorBeat(() => { if (topology) refreshTopologyActivityState(); });
  } catch (err) {
    // Topology can keep the last telemetry snapshot; the drawer shows monitor errors.
  }
}

export function startTopologyMonitor() {
  clearInterval(topologyMonitorTimer);
  refreshTopologyMonitor();
  topologyMonitorTimer = setInterval(refreshTopologyMonitor, 1000);
}

export function stopTopologyMonitor() {
  clearInterval(topologyMonitorTimer);
  topologyMonitorTimer = null;
}

export async function saveSystemMonitorRetention() {
  const input = $("systemMonitorRetention");
  if (!input) return;
  const value = Math.max(60, Math.min(Number(input.value || 600), 3600));
  input.value = String(value);
  try {
    const data = await api("/api/system-monitor/settings", {
      method: "POST",
      body: JSON.stringify({ retentionSeconds: value }),
    });
    renderSystemMonitor(data.monitor);
  } catch (err) {
    toast(err.message);
  }
}


