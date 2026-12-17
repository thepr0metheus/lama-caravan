import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
// Canvas chart rendering: metric charts, GPU/token history, chart modals.
import { RackFace } from "./rack-face.js";
import { CardFigures } from "./card-figures.js";
import { CellSpeed } from "./cell-speed.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { formatTps } from "./polling.js";
import { state, topology, ui } from "./state.js";
import {
  sortedLaneCards,
  topologyIncidentCause,
  topologyIncidentForItem,
  topologyIsQueuedItem,
} from "./topology-activity.js";
import { ConsumerCards } from "./consumers.js";
import { OutputCells } from "./output-cells.js";
import { agentIsIdle, canvasBoardClients, feedsRouters, isEntryClient } from "./topology-proxies.js";
import { $, escapeHtml } from "./utils.js";
export function formatRate(bytesPerSecond) {
  const n = Number(bytesPerSecond || 0);
  if (!Number.isFinite(n)) return "0 B/s";
  if (n >= 1024 ** 3) return `${(n / (1024 ** 3)).toFixed(2)} ${MachineSize.pageUnit}/s`;
  if (n >= 1024 ** 2) return `${(n / (1024 ** 2)).toFixed(2)} ${MachineSize.smallUnit}/s`;
  if (n >= 1024) return `${(n / 1024).toFixed(1)} KB/s`;
  return `${Math.round(n)} B/s`;
}

export function systemSamples(data) {
  return Array.isArray(data?.samples) ? data.samples : [];
}

/**
 * How much of the time line a sample of the monitor stands for (issue #105): one of the monitor's own seconds; the ten seconds a point
 * of the history kept on disk stands for (`covers`); or a stretch nobody recorded while the controller was down or ended without
 * saving (`lost`, as long as it was). The charts lay their samples out by it: an hour kept at a point per ten seconds is drawn an hour
 * wide, not squeezed into six minutes, and a stretch nobody recorded is drawn empty and said in words, not joined over as if the
 * history never broke.
 */
export class SampleSpan {
  /** How many of the monitor's seconds `sample` stands for. */
  static units(sample) {
    const covers = Number(sample?.covers);
    return Number.isFinite(covers) && covers >= 1 ? Math.round(covers) : 1;
  }

  /** Whether `sample` is a stretch nobody recorded. */
  static lost(sample) {
    return typeof sample?.lost === "string";
  }

  /** The newest samples that stand for `units` seconds together: what `slice(-units)` meant while every sample stood for one. A stretch
   *  nobody recorded is cut to what the window has left for it. */
  static last(samples, units) {
    const out = [];
    let total = 0;
    for (let at = samples.length - 1; at >= 0 && total < units; at -= 1) {
      const sample = samples[at];
      const span = SampleSpan.units(sample);
      out.push(SampleSpan.lost(sample) && total + span > units ? { ...sample, covers: units - total } : sample);
      total += span;
    }
    return out.reverse();
  }

  /** The samples dealt into at most `columns` buckets by the time each stands for: a point wider than a bucket stands in every bucket it
   *  covers, and a bucket holds the samples whose time falls in it. Each bucket's stretches nobody recorded are left out of it: a bucket
   *  of nothing else is empty, and a chart draws nothing there. `lost` lists each run of such buckets, with the stretch that made it. */
  static buckets(samples, columns) {
    const total = samples.reduce((sum, sample) => sum + SampleSpan.units(sample), 0);
    const per = Math.max(1, Math.ceil(total / Math.max(1, columns)));
    const buckets = Array.from({ length: Math.ceil(total / per) }, () => []);
    const lost = [];
    let at = 0;
    for (const sample of samples) {
      const span = SampleSpan.units(sample);
      const first = Math.floor(at / per), end = Math.floor((at + span - 1) / per);
      if (SampleSpan.lost(sample)) lost.push({ first, end, sample });
      else for (let index = first; index <= end; index += 1) buckets[index]?.push(sample);
      at += span;
    }
    return { buckets, lost };
  }

  /** What a stretch nobody recorded says over its run: from when to when, and why. */
  static lostWords(sample) {
    const time = (seconds) => Dating.of(lang).time(Number(seconds));
    const key = sample?.lost === "crash" ? "monitorLostCrash" : "monitorLostRestart";
    return t(key, { from: time(sample?.from), to: time(sample?.time) });
  }

  /** Each run of `lost` (from `buckets`) shaded over the plot and, when it is wide enough, said in its words: an empty stretch with no
   *  words would read as a quiet one. */
  static drawLost(ctx, lost, { left, top, height, barW, fontSize }) {
    for (const run of lost) {
      const x = left + run.first * barW, width = (run.end - run.first + 1) * barW;
      ctx.fillStyle = "rgba(160, 180, 185, 0.07)";
      ctx.fillRect(x, top, width, height);
      if (width < fontSize * 8) continue;
      let words = SampleSpan.lostWords(run.sample);
      // Too long for the stretch: cut at a word, or by letters where a language writes none apart; each cut is shorter by two at least.
      while (words.length > 12 && ctx.measureText(words).width > width - 8) {
        const space = words.lastIndexOf(" ", words.length - 3);
        words = `${words.slice(0, space > 8 ? space : words.length - 3)}…`;
      }
      ctx.save();
      ctx.beginPath();
      ctx.rect(x, top, width, height);
      ctx.clip();
      ctx.fillStyle = "rgba(220, 233, 233, 0.62)";
      ctx.textAlign = "center";
      ctx.fillText(words, x + width / 2, top + height / 2);
      ctx.restore();
    }
  }
}

// `minHeight` is the floor of the drawing's height in device pixels. A strip of rows sets its own
// height on the page and needs no floor: with the floor of 120 a strip of two clients (43 px at
// dpr 2 = 86) was drawn 120 high and squeezed into 43 — its rows and names flattened.
export function chartSize(canvas, { minHeight = 120 } = {}) {
  const rect = canvas.getBoundingClientRect();
  const dpr = window.devicePixelRatio || 1;
  const width = Math.max(320, Math.round(rect.width * dpr));
  const height = Math.max(minHeight, Math.round(rect.height * dpr));
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
  return { width, height, dpr };
}

export function drawMetricChart(canvas, samples, series, options = {}) {
  if (!canvas) return;
  const ctx = canvas.getContext("2d");
  const { width, height } = chartSize(canvas);
  const hasGridLabels = !!options.gridLabels;
  const max = options.max || Math.max(1, ...samples.flatMap((sample) => series.map((row) => Number(row.value(sample) || 0))));
  const fontSize = Math.max(10, Math.round(width / 96));
  ctx.font = `${fontSize}px ui-monospace, Menlo, monospace`;

  // Y-axis grid labels (e.g. the Power chart). Compute them before the gutter
  // so the gutter can be sized to the widest label: the font scales with the
  // canvas width, so a fixed gutter clipped the leading digits in the wide
  // expanded modal ("30W" rendered as "0W").
  const gridDivisions = options.gridDivisions || 4;
  const gridSuffix = options.gridLabelSuffix || "";
  const fmtAxis = (val, suffix) => (val >= 1000 ? `${(val / 1000).toFixed(1)}k` : `${Math.round(val)}`) + suffix;
  const gridLabel = (i) => fmtAxis(max * (gridDivisions - i) / gridDivisions, gridSuffix);
  // Optional second Y axis on the right edge: the Token Speed chart plots two
  // series at independent scales (prompt left, gen right), so each edge shows
  // its own series' scale instead of one shared — and misleading — axis.
  const hasRightLabels = !!options.rightLabels;
  const rightMax = options.rightMax || max;
  const rightSuffix = options.rightLabelSuffix || "";
  const rightLabel = (i) => fmtAxis(rightMax * (gridDivisions - i) / gridDivisions, rightSuffix);
  const widestLabel = (fn) => {
    let w = 0;
    for (let i = 0; i <= gridDivisions; i += 1) w = Math.max(w, ctx.measureText(fn(i)).width);
    return Math.ceil(w) + 10;  // 5px breathing room on each side
  };
  const pad = {
    left: hasGridLabels ? widestLabel(gridLabel) : 10,
    right: hasRightLabels ? widestLabel(rightLabel) : 10,
    top: 14, bottom: 18,
  };
  const plotW = width - pad.left - pad.right;
  const plotH = height - pad.top - pad.bottom;
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = "#050607";
  ctx.fillRect(0, 0, width, height);

  // Grid lines + optional Y-axis labels (left, and an optional right axis)
  ctx.strokeStyle = "rgba(160, 180, 185, 0.13)";
  ctx.lineWidth = 1;
  for (let i = 0; i <= gridDivisions; i += 1) {
    const y = pad.top + (plotH * i / gridDivisions);
    ctx.beginPath();
    ctx.moveTo(pad.left, y);
    ctx.lineTo(width - pad.right, y);
    ctx.stroke();
    const edgeColor = i === 0 || i === gridDivisions
      ? "rgba(220, 233, 233, 0.45)" : "rgba(220, 233, 233, 0.30)";
    if (hasGridLabels) {
      ctx.fillStyle = options.gridLabelColor || edgeColor;
      ctx.textAlign = "right";
      ctx.fillText(gridLabel(i), pad.left - 5, y + fontSize * 0.35);
    }
    // Skip the bottom label on the right axis so it can't collide with "now".
    if (hasRightLabels && i !== gridDivisions) {
      ctx.fillStyle = options.rightLabelColor || edgeColor;
      ctx.textAlign = "right";
      ctx.fillText(rightLabel(i), width - 5, y + fontSize * 0.35);
    }
  }

  ctx.fillStyle = "rgba(220, 233, 233, 0.58)";
  ctx.textAlign = "right";
  // Top-anchor the max label so it can't clip off the top edge when the font
  // scales up in the wide expanded modal (a fixed baseline y=12 was < ascent).
  if (options.maxLabel && !hasGridLabels) {
    ctx.textBaseline = "top";
    ctx.fillText(options.maxLabel, width - 10, 4);
    ctx.textBaseline = "alphabetic";
  }
  ctx.fillText("now", width - 10, height - 5);
  ctx.textAlign = "left";

  if (!samples.length) return;
  // Laid out by the time each sample stands for (SampleSpan): a stretch nobody recorded leaves its buckets empty, and they are drawn so.
  const { buckets: visible, lost } = SampleSpan.buckets(samples, Math.max(1, Math.floor(plotW)));
  const barW = Math.max(1, plotW / Math.max(1, visible.length));
  // A bucket's figures for `row`. With `gaps` a sample that measured nothing (null) is left out, and a bucket of nothing else is a gap:
  // the line breaks there and no bar stands (issue #137: the Server card drew a memory nobody read as 0 % used). Without it a missing
  // figure counts as 0.
  const figures = (row, bucket) => (options.gaps
    ? bucket.map((sample) => row.value(sample)).filter((v) => v != null && Number.isFinite(Number(v))).map(Number)
    : bucket.map((sample) => Number(row.value(sample) || 0)));
  series.forEach((row, rowIndex) => {
    ctx.fillStyle = row.color;
    ctx.strokeStyle = row.color;
    const offset = series.length > 1 ? (barW / series.length) * rowIndex : 0;
    const actualBarW = Math.max(1, (barW / series.length) - 1);
    if (row.mode === "line") {
      // Per-series scale: a row may carry its own max so e.g. prompt-processing
      // (~700 t/s) and generation (~100 t/s) each use the full chart height
      // instead of sharing one axis that flattens the slower line.
      const smax = row.max || max;
      ctx.beginPath();
      const pts = [];
      let connected = false;
      visible.forEach((bucket, index) => {
        const measured = figures(row, bucket);
        if (!measured.length) { connected = false; return; }
        const avg = measured.reduce((sum, v) => sum + v, 0) / measured.length;
        const value = Math.max(0, Math.min(smax, avg));
        const x = pad.left + index * barW + barW / 2;
        const y = pad.top + plotH - (value / smax) * plotH;
        pts.push([x, y]);
        if (!connected) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
        connected = true;
      });
      ctx.lineWidth = 2;
      ctx.stroke();
      // Optional dots at each vertex — makes discrete points (e.g. one per
      // completed request on the token chart) visible instead of a flat line.
      if (options.markers && pts.length <= 240) {
        pts.forEach(([x, y]) => {
          ctx.beginPath();
          ctx.arc(x, y, 2.4, 0, Math.PI * 2);
          ctx.fill();
        });
      }
      return;
    }
    visible.forEach((bucket, index) => {
      const measured = figures(row, bucket);
      if (!measured.length) return;
      const value = Math.max(0, Math.min(max, Math.max(...measured)));
      const x = pad.left + index * barW + offset;
      const h = Math.max(value > 0 ? 2 : 0, (value / max) * plotH);
      const y = pad.top + plotH - h;
      ctx.fillRect(x, y, actualBarW, h);
    });
  });
  SampleSpan.drawLost(ctx, lost, { left: pad.left, top: pad.top, height: plotH, barW, fontSize });
}

export function drawTopologyGpuHistoryOnCanvas(samples, canvas) {
  if (!canvas) return;
  const ctx = canvas.getContext("2d");
  const { width, height } = chartSize(canvas);
  const pad = { left: 8, right: 8, top: 12, bottom: 14 };
  const plotW = width - pad.left - pad.right;
  const plotH = height - pad.top - pad.bottom;
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = "#050607";
  ctx.fillRect(0, 0, width, height);
  ctx.strokeStyle = "rgba(160, 180, 185, 0.12)";
  ctx.lineWidth = 1;
  [0.25, 0.5, 0.75, 1].forEach((pct) => {
    const y = pad.top + plotH - plotH * pct;
    ctx.beginPath();
    ctx.moveTo(pad.left, y);
    ctx.lineTo(width - pad.right, y);
    ctx.stroke();
  });
  ctx.fillStyle = "rgba(220, 233, 233, 0.58)";
  ctx.font = `${Math.max(9, Math.round(width / 120))}px ui-monospace, Menlo, monospace`;
  ctx.textAlign = "right";
  // Top-anchor "100%" so it isn't clipped at the top edge when the font scales
  // up in the wide expanded modal (a fixed baseline y=10 was < the ascent).
  ctx.textBaseline = "top";
  ctx.fillText("100%", width - 8, 4);
  ctx.textBaseline = "alphabetic";
  ctx.fillText("now", width - 8, height - 4);
  if (!samples.length) return;
  const columns = Math.max(1, Math.min(Math.floor(plotW), 600));
  const { buckets, lost } = SampleSpan.buckets(samples, columns);
  const barW = Math.max(1, plotW / Math.max(1, buckets.length));
  SampleSpan.drawLost(ctx, lost, { left: pad.left, top: pad.top, height: plotH, barW, fontSize: Math.max(9, Math.round(width / 120)) });
  buckets.forEach((bucket, index) => {
    if (!bucket.length) return;
    const gpuValue = Math.max(...bucket.map((sample) => Number(sample.gpu?.utilPct || 0)));
    const x = pad.left + index * barW;
    const h = Math.max(gpuValue > 0 ? 2 : 0, (Math.min(gpuValue, 100) / 100) * plotH);
    const y = pad.top + plotH - h;
    ctx.fillStyle = "rgba(105, 208, 144, 0.72)";
    ctx.fillRect(x, y, Math.max(1, barW - 1), h);
  });
}

// The board's charts, redrawn on every monitor sample: the open chart and
// route-activity modals, the Server stats panel (the controller's own
// machine), the incidents list and every node's telemetry. The controller's
// own GPU/token/VRAM/power widget went with its cells in step 6.9: its machine
// is a node like any other, with the same telemetry rows.
export function drawTopologyGpuHistory() {
  const samples = SampleSpan.last(systemSamples(ui.latestSystemMonitor), 600);
  drawRouteActivityModal();
  drawChartModal();
  drawTopologyServerStats(samples);
  renderTopologyIncidents(samples);
  drawNodeTelemetry();
  drawClientActivity();
}

// Per-node telemetry — built with the SAME markup + classes + canvases as the
// controller's widget (so it looks/behaves identically: collapsed rows with a
// sparkline, hover reveals the chart, click opens it fullscreen via the shared
// modal). Canvases are driven by drawNodeTelemetry(); data-open-chart carries a
// "node:<id>:<key>" token the modal understands.
// Proxy-route labels that actually drive THIS node's GPU — i.e. routes whose
// llama upstream points at one of the node's llama-server endpoints. (Grouping
// by "agents hosted here" was misleading: an agent's route can go to the cloud
// or another GPU. This view matches the node's GPU/Token panels.)
// The node's own serving endpoints: host:port of its cells that run. A cell holds a
// port only while it runs (its scout leases one at the start, 2026-11-07) — one that
// stands serves nothing, its port is null, and it has no endpoint: never "host:null",
// never a port 0. The cells of the
// controller's own machine are reachable both by LAN IP and 127.0.0.1 — the
// proxy on that machine reaches them over loopback, and requests log that.
// (It was the controller's own node that had them; since step 6.9 its machine
// is its scout's node, marked controllerMachine.)
export function nodeEndpointSet(node) {
  const endpoints = new Set();
  (node?.servers || []).forEach((s) => {
    const host = s.clientIp || node.ip;
    if (host && Number.isInteger(s.port) && s.port > 0) {
      endpoints.add(`${host}:${s.port}`);
      if (node.controllerMachine) endpoints.add(`127.0.0.1:${s.port}`);
    }
  });
  // The models of its entry (1.3.506): a request to one stands in the model's own queue,
  // "host:port/model" — the address of the machine's scout serves them all.
  (topology?.routers || []).forEach((r) => (r.outputs || []).forEach((o) => {
    if (String(o.upstreamType || "") === "machine" && String(o.hostId || "") === String(node?.id || "")) {
      endpoints.add(OutputCells.upstream(o));
    }
  }));
  return endpoints;
}

// Per-node sample filter for Route Activity: attribute a request to the node
// that ACTUALLY served it (item.upstream), not to every node its route can
// reach — a request handled on a client GPU must not light the controller.
export function nodeActivityFilter(nodeId) {
  const node = (topology?.nodes || []).find((n) => String(n.id) === String(nodeId));
  if (!node) return null;
  return { endpoints: nodeEndpointSet(node) };
}

// Route rows in the order the board lists its clients: routes that carried a
// request within the idle window first, the quiet ones after, by name inside
// each group — the traffic strip and the lane read the same way. One row per
// distinct label; an empty label has no row.
// Row order of the traffic strip and the Route-activity modal: the CLIENT CARDS
// of the board, card by card, each card followed by its own ports in role order.
//
// It used to sort the route LABELS by the same live-first-then-name rule the
// lane uses for cards — the same rule on a different key, which is not the same
// order at all: a card named "hotel" holds a port labelled "sierra Hemi proxy",
// so the strip put it under "s" while the lane had it under "h". Two pictures of
// one fleet, and the eye cannot carry a row from one to the other. The card
// order is the reference, and it comes from the same function Routing uses
// (canvasBoardClients), not from a copy of its rule.
//
// A port no card names is not dropped — it follows, ordered among its own kind
// the way it always was. Silently hiding a routed port is exactly absence
// rendered as normality (docs/why.md).
export function orderedRouteLabels(proxies) {
  const out = [];
  const push = (label) => { const name = String(label || "").trim(); if (name && !out.includes(name)) out.push(name); };
  const { rows, unclaimed } = canvasBoardClients(proxies || []);
  rows.forEach((row) => (row.proxies || []).forEach((p) => push(p.label)));
  const rest = unclaimed.map((p) => ({ name: String(p.label || "").trim(), live: !agentIsIdle([{ proxyId: p.id }]) }));
  sortedLaneCards(rest).forEach((c) => push(c.name));
  return out;
}

// The client activity chart's rows (the owner, 2026-10-11, missing "the chart where the clients'
// recent activity was seen"): the clients of the entry as their cards stand (ConsumerCards.of — the
// operator's order, then by name), then the routes of the older clients in their cards' order: the
// rows of the window opened whole, ⤢.
export function clientActivityLabels(top = topology) {
  const out = [];
  const push = (label) => { const name = String(label || "").trim(); if (name && !out.includes(name)) out.push(name); };
  ConsumerCards.of(top).forEach((p) => push(p.label));
  orderedRouteLabels((top?.proxies || []).filter((p) => feedsRouters(p) && !isEntryClient(p))).forEach(push);
  return out;
}

// Each client's requests over the monitor's window, the cloud's too, on its own card (consumers.js
// activityHtml; the owner, 2026-10-12: the strip under the clients moved onto them) — one row, its
// name already the card's head, drawn the way the strip was: a mark per moment a request ran, on the
// dark ground (the owner, the same day: the grey bar on the card's own ground said nothing). A row
// with no mark says so in words, with the window's length: an empty strip read as nothing at all.
// A machine's chart shows only what its own cells served. Returns how many cards were drawn.
export function drawClientActivity(root = document) {
  const canvases = [...(root?.querySelectorAll?.("canvas[data-consumer-activity]") || [])];
  if (!canvases.length) return 0;
  const samples = SampleSpan.last(systemSamples(ui.latestSystemMonitor), 600);
  const span = samples.length > 1 ? Number(samples.at(-1).time || 0) - Number(samples[0].time || 0) : 0;
  const idle = t("consumerActivityNone", { min: String(Math.max(1, Math.round(span / 60))) });
  for (const canvas of canvases) {
    const { buckets, barW } = _routeBuckets(samples, canvas);
    drawTopologyRouteHistory(samples, buckets, barW, canvas,
      { routes: [canvas.dataset.consumerActivity], rowH: 10, rowGap: 0, pad: 3, labels: false, idle,
        title: t("consumerActivityTitle") });
  }
  return canvases.length;
}

export function nodeRouteLabels(nodeId) {
  const node = (topology?.nodes || []).find((n) => String(n.id) === String(nodeId));
  if (!node) return [];
  const endpoints = nodeEndpointSet(node);
  // Routers whose router outputs are this node's models (its entry's queues, nodeEndpointSet): their routes can
  // land here even when the route's STATIC upstream says otherwise (the graph
  // resolves per request) — this is what makes client cards show traffic.
  const routersTouching = new Set();
  (topology?.routers || []).forEach((r) => {
    if ((r.outputs || []).some((o) => endpoints.has(OutputCells.upstream(o)))) {
      routersTouching.add(String(r.id));
    }
  });
  const hits = (topology?.proxies || []).filter((p) => {
    if (String(p.upstreamType || "llama") === "cloud") return false;      // cloud routes don't use a GPU
    const direct = endpoints.has(`${p.upstreamHost}:${p.upstreamPort}`);
    const viaGraph = p.routerId && routersTouching.has(String(p.routerId));
    return direct || viaGraph;
  });
  return orderedRouteLabels(hits);
}

// Time-bucket samples to a canvas width (mirrors the controller's bucketing).
export function _routeBuckets(samples, canvas) {
  const cssW = canvas.offsetWidth || canvas.width || 320;
  const dpr = window.devicePixelRatio || 1;
  const columns = Math.max(1, Math.min(600, Math.floor(cssW)));
  // By the time each sample stands for (SampleSpan): a stretch nobody recorded is a run of empty buckets.
  const { buckets } = SampleSpan.buckets(samples, columns);
  const barW = Math.max(1, (cssW * dpr - 16) / Math.max(1, buckets.length));
  return { buckets, barW };
}

// `cards: false` — a machine's own page, whose rack says each card's figures on its row: here only what is the machine's as a whole.
export function nodeTelemetryRowsHtml(n, { cards: cardRows = true } = {}) {
  const g0 = cardRows ? (n.gpus || [])[0] : null;
  const speeds = NodeTokenTelemetry.drawn(n);
  const id = String(n.id);
  const hasRoutes = nodeRouteLabels(id).length > 0;
  if (!g0 && !speeds && !hasRoutes) return "";
  const oc = (key) => `data-open-chart="${escapeHtml(`node:${id}:${key}`)}"`;
  const spark = (key) => `<span class="gpu-metric-spark" data-node-metric-spark="${escapeHtml(`${id}:${key}`)}"></span>`;
  const val = (key) => `<span class="topology-history-meta" data-node-metric-val="${escapeHtml(`${id}:${key}`)}">—</span>`;
  const cv = (key, cls, h) => `<canvas class="${cls}" ${oc(key)} data-node-canvas="${escapeHtml(`${id}:${key}`)}" width="320" height="${h}"></canvas>`;
  // The descriptor ("Util", "used / total") is the row's hover word too: the main board's glance lays a
  // metric on one line and shows only its name, value and sparkline (topology-board.css).
  // A machine of two cards or more: under each GPU metric's combined line, a line per card — its own value and its
  // own sparkline, always shown (2026-10-17, the owner: "the combined chart, and a chart for each of the cards").
  const cards = n.gpus || [];
  const perCard = (key) => cards.length < 2 ? "" : `
      <div class="gpu-metric-cards" data-t="node-gpu-cards" data-t-id="${escapeHtml(`${id}:${key}`)}">${cards.map((c, i) => {
        const index = NodeGpuTelemetry.index(c, i);
        const at = escapeHtml(`${id}:${key}:${index}`);
        const name = String(c.name || "").trim();
        return `<div class="gpu-metric-card" data-t="node-gpu-card" data-t-id="${at}" title="${escapeHtml(`GPU ${index}${name ? ` · ${name}` : ""}`)}">`
          + `<span class="gmc-label">GPU ${escapeHtml(String(index))}</span>`
          + `<span class="topology-history-meta gmc-val" data-node-metric-val="${at}">—</span>`
          + `<span class="gmc-spark" data-node-metric-spark="${at}"></span></div>`;
      }).join("")}</div>`;
  const metric = (key, label, descriptor, chartCls, h, withCards = false) => `
    <div class="gpu-metric" title="${escapeHtml(`${label} · ${descriptor}`)}">
      <div class="topology-history-subhead topology-history-subhead--expand" ${oc(key)}>${escapeHtml(label)} <span class="topology-expand-hint">${CaravanIcon.html("expand")}</span></div>
      <div class="topology-card-head compact">
        <span class="topology-history-meta">${escapeHtml(descriptor)}</span>
        ${val(key)}${spark(key)}
      </div>
      ${cv(key, chartCls, h)}${withCards ? perCard(key) : ""}
    </div>`;
  const routeBlock = hasRoutes ? `
    <div class="topology-history-subhead topology-history-subhead--expand" data-open-route-activity data-route-node="${escapeHtml(id)}">${escapeHtml(t("topologyRouteActivity"))} <span class="topology-expand-hint">${CaravanIcon.html("expand")}</span></div>
    <canvas class="topology-route-history-chart" data-node-route-canvas="${escapeHtml(id)}" data-open-route-activity data-route-node="${escapeHtml(id)}" width="320" height="74"></canvas>` : "";
  return `<div class="node-ctrl-gpu-telemetry node-telemetry">
    ${g0 ? metric("gpu", t("topologyGpuHistoryHead"), t("util"), "topology-gpu-history-chart", 86, true) : ""}
    ${speeds ? metric("tokens", t("topologyTokenSpeedHead"), t("topologyPromptGen"), "topology-token-speed-chart", 74) : ""}
    ${g0 ? metric("vram", t("vram"), t("topologyUsedTotal"), "topology-stat-chart", 56, true) : ""}
    ${g0 ? metric("power", t("power"), t("topologyGpuPowerDraw"), "topology-stat-chart topology-power-chart", 160, true) : ""}
    ${routeBlock}
  </div>`;
}

// Tiny inline sparkline for the COLLAPSED GPU metric rows (shown only when the
// row isn't hovered; CSS hides them in the expanded/full-chart state). Same
// idea as the old node-header sparklines we removed.
export function miniSparklineSvg(values, color, max) {
  const pts = (values || []).map(Number).filter((v) => Number.isFinite(v));
  if (pts.length < 2) return "";
  const w = 72, h = 14;
  const hi = max || Math.max(...pts, 1);
  const step = w / (pts.length - 1);
  const d = pts.map((v, i) => `${(i * step).toFixed(1)},${(h - Math.min(Math.max(v, 0), hi) / hi * h).toFixed(1)}`).join(" ");
  return `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"><polyline points="${d}" fill="none" stroke="${color}" stroke-width="1.5"/></svg>`;
}

// Per-node pseudo-samples shaped like the system-monitor samples the chart
// renderers expect, so client nodes reuse the EXACT same canvas renderers (and
// modal) as the controller — guaranteeing identical look + behaviour.
//
// A machine whose scout samples it second by second (2.8+) is drawn from those
// rows (the monitor's `hosts`), a second apart and ten minutes deep, like this
// controller's own machine. An older scout's machine keeps the coarse history
// its reports built.
export function _nodeGpuSamples(node) {
  return new NodeGpuTelemetry(node).samples();
}

// The machine's GPU numbers belong to the whole machine, as its token numbers do (NodeTokenTelemetry below). Two
// cards are one pool of VRAM and one power draw, and the busiest card sets the utilisation: a 3090 idle at
// 0.0 / 24.0 GB stood for a machine whose 5090 held 4.8 GB, because every figure was card 0's alone (2026-10-17).
// The current values, the history, the collapsed sparklines and the expanded chart share this one aggregation;
// a figure no card reported stays unknown — undefined in a sample, null in `current()` — and is never a zero.
export class NodeGpuTelemetry {
  constructor(node, rows = ui.latestSystemMonitor?.hosts?.[String(node?.id)] || []) {
    this.cards = node?.gpus || [];
    this.rows = rows;
  }

  static number(value) { return NodeTokenTelemetry.number(value); }

  static sum(values) { return NodeTokenTelemetry.sum(values); }

  static max(values) {
    const measured = values.map(NodeGpuTelemetry.number).filter((v) => v != null);
    return measured.length ? Math.max(...measured) : null;
  }

  /** The card's number on its own machine: what the scout's rows call it. */
  static index(card, position) { return card.index ?? position; }

  get totalMiB() { return NodeGpuTelemetry.sum(this.cards.map((c) => c.memoryTotalMiB)) ?? 0; }

  /** One card's own figures now, a missing reading staying missing (null), not 0. */
  cardCurrent(position) {
    const c = this.cards[position] || {};
    return { utilPct: NodeGpuTelemetry.number(c.utilizationGpuPct), usedMiB: NodeGpuTelemetry.number(c.memoryUsedMiB),
             totalMiB: Number(c.memoryTotalMiB || 0), powerW: NodeGpuTelemetry.number(c.powerDrawW) };
  }

  /** One card's own samples, the shape of samples(): from the scout's rows when it samples second by second, else from
   *  the history of the card's own reports. */
  cardSamples(position) {
    const card = this.cards[position] || {};
    const index = NodeGpuTelemetry.index(card, position);
    const total = Number(card.memoryTotalMiB || 0);
    if (this.rows.length) {
      return this.rows.map((row) => {
        const g = (row.gpus || []).find((x) => x.index === index) || {};
        return { time: row.t, gpu: this.sample(NodeGpuTelemetry.number(g.utilPct), NodeGpuTelemetry.number(g.memUsedMiB),
                                               g.memTotalMiB || total, NodeGpuTelemetry.number(g.powerW)) };
      });
    }
    return (card.history || []).map((r) => ({ gpu: this.sample(r[2], r[1], total, r[3]) }));
  }

  current() {
    return {
      utilPct: NodeGpuTelemetry.max(this.cards.map((c) => c.utilizationGpuPct)),
      usedMiB: NodeGpuTelemetry.sum(this.cards.map((c) => c.memoryUsedMiB)),
      totalMiB: this.totalMiB,
      powerW: NodeGpuTelemetry.sum(this.cards.map((c) => c.powerDrawW)),
    };
  }

  /** Each card's own figure for the hover of a value, "" on a machine of one card (nothing to tell apart). */
  breakdown(key) {
    if (this.cards.length < 2) return "";
    const gb = (mib) => (Number(mib || 0) / 1024).toFixed(1);
    const part = {
      gpu: (c) => (NodeGpuTelemetry.number(c.utilizationGpuPct) == null ? "—" : `${Math.round(Number(c.utilizationGpuPct))}%`),
      vram: (c) => `${NodeGpuTelemetry.number(c.memoryUsedMiB) == null ? "—" : gb(c.memoryUsedMiB)} / ${gb(c.memoryTotalMiB)} ${MachineSize.pageUnit}`,
      power: (c) => (NodeGpuTelemetry.number(c.powerDrawW) == null ? "—" : `${Number(c.powerDrawW).toFixed(1)} W`),
    }[key];
    return part ? this.cards.map((c, i) => `GPU${NodeGpuTelemetry.index(c, i)} ${part(c)}`).join(" · ") : "";
  }

  /** The chart samples, {time?, gpu: {utilPct, memoryUsedMiB, memoryTotalMiB, memoryPct, powerW}}: a machine whose scout
   *  samples it second by second (2.8+) is drawn from those rows (the monitor's `hosts`), a second apart and ten minutes
   *  deep, like this controller's own machine; an older scout's machine keeps the coarse history its reports built. */
  samples() {
    return this.rows.length ? this.rows.map((r) => this.fromRow(r)) : this.fromHistories();
  }

  sample(util, used, total, power) {
    // The share of a memory nobody measured is missing, not 0 % (issue #150): the charts draw it as a gap.
    return { utilPct: util ?? undefined, memoryUsedMiB: used ?? undefined, memoryTotalMiB: total,
             memoryPct: total && used != null ? (used / total * 100) : undefined, powerW: power ?? undefined };
  }

  fromRow(row) {
    const found = this.cards.map((c, i) => (row.gpus || []).find((x) => x.index === NodeGpuTelemetry.index(c, i)) || {});
    const total = NodeGpuTelemetry.sum(found.map((g, i) => g.memTotalMiB || this.cards[i].memoryTotalMiB)) ?? 0;
    return { time: row.t, gpu: this.sample(NodeGpuTelemetry.max(found.map((g) => g.utilPct)),
      NodeGpuTelemetry.sum(found.map((g) => g.memUsedMiB)), total, NodeGpuTelemetry.sum(found.map((g) => g.powerW))) };
  }

  fromHistories() {
    // One card keeps the rows of its report as they are. Several are laid over each other by the time of the row
    // (r[0]): memory and power add up, the busiest card sets the utilisation, and the total is the machine's.
    if (this.cards.length <= 1) {
      const card = this.cards[0] || {};
      const total = Number(card.memoryTotalMiB || 0);
      return (card.history || []).map((r) => ({ gpu: this.sample(r[2], r[1], total, r[3]) }));
    }
    const at = new Map();
    this.cards.forEach((c) => (c.history || []).forEach((r) => {
      if (!at.has(r[0])) at.set(r[0], { util: [], used: [], power: [] });
      const point = at.get(r[0]);
      point.util.push(r[2]);
      point.used.push(r[1]);
      point.power.push(r[3]);
    }));
    return [...at.values()].map((p) => ({ gpu: this.sample(NodeGpuTelemetry.max(p.util), NodeGpuTelemetry.sum(p.used),
      this.totalMiB, NodeGpuTelemetry.sum(p.power)) }));
  }
}
// The Compute panel belongs to the whole machine. Picking its first port made
// a CPU embedding cell hide a later GPU LLM's speed. Current values, history,
// collapsed sparklines and the expanded chart share this one aggregation rule.
export class NodeTokenTelemetry {
  constructor(node) { this.servers = node?.servers || []; }

  // Whether a machine has a token speed chart — its row (nodeTelemetryRowsHtml) and its drawing (drawNodeTelemetry) ask this
  // one question: any cell of it. A stopped cell's history outlives its run (samples), and a cell holds a port only while it
  // runs, so a port is no sign of a cell: asked by its port, a machine whose cells all stand lost its chart and their history.
  static drawn(node) {
    return (node?.servers || []).length > 0;
  }

  static number(value) {
    if (value == null || value === "" || typeof value === "boolean") return null;
    const n = Number(value);
    return Number.isFinite(n) && n >= 0 ? n : null;
  }

  static sum(values) {
    const measured = values.map(NodeTokenTelemetry.number).filter((v) => v != null);
    return measured.length ? measured.reduce((sum, v) => sum + v, 0) : null;
  }

  static format(value) { return value == null ? "—" : formatTps(value); }

  // `held`: the figures are the last ones, kept while no request runs (see held()) — `last` stands before them.
  static label(prompt, gen, held = false) {
    const words = `prompt ${NodeTokenTelemetry.format(prompt)} / gen ${NodeTokenTelemetry.format(gen)} t/s`;
    return held ? `${t("tpsLastLabel")} ${words}` : words;
  }

  running() {
    return this.servers.filter((s) => {
      const phase = s.phase || s.status?.phase;
      return phase ? phase === "running" : s.running !== false;
    });
  }

  // The running cells that answer a request now. cell-speed.js decides who works, as on the cells' lines.
  working() {
    return this.running().filter((s) => new CellSpeed(s, true).working);
  }

  // What the machine generates now. While any cell works the figures are theirs alone: a cell that only holds the last request's rate (the
  // scouts keep it while a cell is idle) adds nothing to what the machine does. With none working the figures are the held ones, summed
  // over the running cells — and held() says so.
  current() {
    const working = this.working();
    const counted = working.length ? working : this.running();
    return {
      promptTps: NodeTokenTelemetry.sum(counted.map((s) => s.promptTps)),
      genTps: NodeTokenTelemetry.sum(counted.map((s) => s.genTps)),
    };
  }

  // The machine's figures are only held when a running cell has a speed above 0 and no running cell answers a request now.
  held() {
    const { promptTps, genTps } = this.current();
    return (promptTps > 0 || genTps > 0) && !this.working().length;
  }

  samples() {
    const times = new Map();
    this.servers.forEach((s) => {
      // Histories outlive a stopped cell; retain its earlier work, but never
      // carry an old sample forward into another cell's timestamp.
      const rows = new Map((s.tpsHistory || []).filter((r) => NodeTokenTelemetry.number(r[0]) != null)
        .map((r) => [Number(r[0]), r]));
      rows.forEach((r, time) => {
        if (!times.has(time)) times.set(time, { prompt: [], gen: [] });
        const point = times.get(time);
        point.prompt.push(r[1]);
        point.gen.push(r[2]);
      });
    });
    return [...times].sort(([a], [b]) => a - b).map(([time, point]) => ({ time, tokens: {
      promptTokensPerSecond: NodeTokenTelemetry.sum(point.prompt),
      predictedTokensPerSecond: NodeTokenTelemetry.sum(point.gen),
    } }));
  }
}

// A facade kept for the chart modal; aggregation lives in NodeTokenTelemetry.
export function _nodeTokenSamples(node) {
  return new NodeTokenTelemetry(node).samples();
}

// Draw the per-node telemetry canvases (client nodes) with the shared renderers
// + fill value labels and the collapsed-row sparklines. Runs each monitor tick.
export function drawNodeTelemetry() {
  (topology?.nodes || []).forEach((n) => {
    const id = String(n.id);
    const cv = (key) => document.querySelector(`[data-node-canvas="${CSS.escape(`${id}:${key}`)}"]`);
    const setVal = (key, txt, title = "", rack = null) => {
      const e = document.querySelector(`[data-node-metric-val="${CSS.escape(`${id}:${key}`)}"]`);
      if (e) RackFace.writeMetric(e, txt, title, rack);
    };
    const setSpark = (key, values, color, max) => {
      const e = document.querySelector(`[data-node-metric-spark="${CSS.escape(`${id}:${key}`)}"]`);
      if (e) e.innerHTML = miniSparklineSvg(values, color, max);
    };
    const gpuT = new NodeGpuTelemetry(n);
    if (gpuT.cards.length) {
      const gpuS = gpuT.samples();
      drawTopologyGpuHistoryOnCanvas(gpuS, cv("gpu"));
      drawTopologyVramHistory(gpuS, cv("vram"));
      drawTopologyPowerHistory(gpuS, cv("power"));
      const now = gpuT.current();
      const gb = (mib) => (Number(mib || 0) / 1024).toFixed(1);
      setVal("gpu", now.utilPct == null ? "—" : `${Math.round(now.utilPct)}%`, gpuT.breakdown("gpu"));
      setSpark("gpu", gpuS.map((s) => s.gpu.utilPct), "rgba(105, 208, 144, 0.9)", 100);
      setVal("vram", `${now.usedMiB == null ? "—" : gb(now.usedMiB)} / ${gb(now.totalMiB)} ${MachineSize.pageUnit}`, gpuT.breakdown("vram"));
      setSpark("vram", gpuS.map((s) => s.gpu.memoryUsedMiB), "rgba(125, 211, 252, 0.9)", now.totalMiB || 1);
      const pw = gpuS.map((s) => s.gpu.powerW);
      setVal("power", now.powerW == null ? "—" : `${now.powerW.toFixed(1)} W`, gpuT.breakdown("power"));
      setSpark("power", pw, "rgba(45, 212, 191, 0.9)", Math.max(50, ...pw));
      // The cards one by one: under the combined lines on the board's card (nodeTelemetryRowsHtml draws their rows for two cards or
      // more), on each card's own row on the machine's page (`mem`: the share of the card's memory that is used, CardFigures.memory). Whichever is drawn takes its keys.
      gpuT.cards.forEach((c, i) => {
        const index = NodeGpuTelemetry.index(c, i);
        const own = gpuT.cardSamples(i);
        const one = gpuT.cardCurrent(i);
        const memory = own.map((x) => x.gpu.memoryUsedMiB);
        setVal(`gpu:${index}`, CardFigures.load(one.utilPct), "", RackFace.percent(one.utilPct));
        setSpark(`gpu:${index}`, own.map((x) => x.gpu.utilPct), "rgba(105, 208, 144, 0.9)", 100);
        setVal(`vram:${index}`, `${one.usedMiB == null ? "—" : gb(one.usedMiB)} / ${gb(one.totalMiB)} ${MachineSize.pageUnit}`);
        setSpark(`vram:${index}`, memory, "rgba(125, 211, 252, 0.9)", one.totalMiB || 1);
        setVal(`mem:${index}`, present => CardFigures.memory(one.usedMiB, one.totalMiB, present));
        setSpark(`mem:${index}`, memory, "rgba(125, 211, 252, 0.9)", one.totalMiB || 1);
        const watts = own.map((x) => x.gpu.powerW).filter((v) => Number.isFinite(v));
        setVal(`power:${index}`, CardFigures.power(one.powerW), "", RackFace.power(one.powerW));
        setSpark(`power:${index}`, own.map((x) => x.gpu.powerW), "rgba(45, 212, 191, 0.9)", Math.max(50, ...watts));
      });
    }
    // The RAM's row on the machine's page: the processor's load and what is used, as the scout samples them second by second.
    const host = ui.latestSystemMonitor?.hosts?.[id] || [];
    const said = NodeGpuTelemetry.number;
    setVal("cpu", CardFigures.load(said(n.cpu?.loadPct)), "", RackFace.percent(said(n.cpu?.loadPct)));
    setSpark("cpu", host.map((row) => said(row.cpuPct)).filter((v) => v != null), "rgba(105, 208, 144, 0.9)", 100);
    setVal("ram", present => CardFigures.memory(said(n.cpu?.ram?.usedGb), said(n.cpu?.ram?.totalGb), present));
    setSpark("ram", host.map((row) => said(row.ram?.usedGb)).filter((v) => v != null), "rgba(125, 211, 252, 0.9)", said(n.cpu?.ram?.totalGb) || 1);
    if (NodeTokenTelemetry.drawn(n)) {
      const telemetry = new NodeTokenTelemetry(n);
      const tokS = telemetry.samples();
      const current = telemetry.current();
      drawTopologyTokenSpeedHistory(tokS, cv("tokens"));
      const held = telemetry.held();
      setVal("tokens", NodeTokenTelemetry.label(current.promptTps, current.genTps, held), held ? t("tpsLastHelp") : "");
      setSpark("tokens", tokS.map((s) => s.tokens.predictedTokensPerSecond).filter((v) => v != null), "rgba(105, 208, 144, 0.95)",
        Math.max(10, ...tokS.map((s) => s.tokens.predictedTokensPerSecond)));
    }
    const routeCv = document.querySelector(`[data-node-route-canvas="${CSS.escape(id)}"]`);
    if (routeCv) {
      const labels = nodeRouteLabels(id);
      const sm = SampleSpan.last(systemSamples(ui.latestSystemMonitor), 600);
      const { buckets, barW } = _routeBuckets(sm, routeCv);
      drawTopologyRouteHistory(sm, buckets, barW, routeCv, { routes: labels, filter: nodeActivityFilter(id) });
    }
  });
}

// A token-speed chart point: {tokens: {promptTokensPerSecond,
// predictedTokensPerSecond}}, as _nodeTokenSamples builds it from a cell's
// tpsHistory. (A monitor sample of the controller's own single server was read
// the same way, its last request's timings first; that server went with the
// controller's cells in step 6.9.)
export function topologyPromptTps(sample) {
  return NodeTokenTelemetry.number(sample?.tokens?.promptTokensPerSecond);
}

export function topologyEvalTps(sample) {
  return NodeTokenTelemetry.number(sample?.tokens?.predictedTokensPerSecond);
}

// Shared floating tooltip for chart point hover.
export function ensureChartHoverTip() {
  let tip = document.getElementById("chartHoverTip");
  if (!tip) {
    tip = document.createElement("div");
    tip.id = "chartHoverTip";
    tip.style.cssText = "position:fixed;z-index:9999;display:none;pointer-events:none;"
      + "background:rgba(10,12,14,0.96);border:1px solid rgba(140,160,165,0.3);"
      + "border-radius:6px;padding:6px 8px;font:11px ui-monospace,Menlo,monospace;"
      + "color:#dce9e9;white-space:nowrap;box-shadow:0 4px 14px rgba(0,0,0,0.5)";
    document.body.appendChild(tip);
  }
  return tip;
}

export function _fmtMs(ms) {
  ms = Number(ms || 0);
  return ms >= 1000 ? `${(ms / 1000).toFixed(1)}s` : `${Math.round(ms)}ms`;
}

// Default accessor for a token chart's {time, tokens:{...}} samples.
export function _mainTokenInfo(s) {
  const tk = s.tokens || {};
  return { genTps: tk.predictedTokensPerSecond, genTokens: tk.genTokens, genMs: tk.genMs,
           promptTps: tk.promptTokensPerSecond, promptTokens: tk.promptTokens, promptMs: tk.promptMs,
           cacheTokens: tk.cacheTokens, time: s.time };
}

// Per-request hover tooltip for a token chart: maps cursor X to the nearest
// recorded request and shows its real throughput, size, duration and cache
// reuse. getInfo adapts different sample shapes to a common field set.
export function attachTokenChartHover(canvas, samples, getInfo) {
  canvas._tokenSamples = samples;
  canvas._tokenGetInfo = getInfo || _mainTokenInfo;
  if (canvas._tokenHoverBound) return;
  canvas._tokenHoverBound = true;
  const tip = ensureChartHoverTip();
  canvas.addEventListener("mousemove", (e) => {
    const arr = canvas._tokenSamples || [];
    if (!arr.length) { tip.style.display = "none"; return; }
    const frac = Math.max(0, Math.min(1, e.offsetX / (canvas.offsetWidth || 1)));
    const s = arr[Math.round(frac * (arr.length - 1))];
    if (!s) { tip.style.display = "none"; return; }
    const info = (canvas._tokenGetInfo || _mainTokenInfo)(s);
    const finishLine = info.finish
      ? (info.finish === "length"
          ? `<span style="color:rgba(245,170,90,0.95)">finish: length (cut at max_tokens)</span>`
          : `<span style="opacity:0.6">finish: ${escapeHtml(String(info.finish))}</span>`)
      : "";
    tip.innerHTML = [
      `<b style="color:rgba(105,208,144,0.95)">gen</b> ${NodeTokenTelemetry.format(info.genTps)} t/s · ${info.genTokens || 0} tok · ${_fmtMs(info.genMs)}`,
      `<b style="color:rgba(96,165,250,0.95)">prompt</b> ${NodeTokenTelemetry.format(info.promptTps)} t/s · ${info.promptTokens || 0} tok · ${_fmtMs(info.promptMs)}`,
      info.cacheTokens ? `<span style="opacity:0.6">cache ${info.cacheTokens} tok reused</span>` : "",
      finishLine,
      info.time ? `<span style="opacity:0.6">${Dating.of(lang).clock(info.time)}</span>` : "",
    ].filter(Boolean).join("<br>");
    tip.style.display = "block";
    // Keep the tooltip on-screen: flip to the other side of the cursor when it
    // would overflow the right/bottom edge (it was clipped near the modal edge).
    const margin = 8;
    let left = e.clientX + 12;
    let top = e.clientY + 12;
    if (left + tip.offsetWidth > window.innerWidth - margin) left = e.clientX - 12 - tip.offsetWidth;
    if (top + tip.offsetHeight > window.innerHeight - margin) top = e.clientY - 12 - tip.offsetHeight;
    tip.style.left = `${Math.max(margin, left)}px`;
    tip.style.top = `${Math.max(margin, top)}px`;
  });
  canvas.addEventListener("mouseleave", () => { tip.style.display = "none"; });
}

export function drawTopologyTokenSpeedHistory(samples, overrideCanvas) {
  const canvas = overrideCanvas || $("topologyTokenSpeedChart");
  if (!canvas) return;
  const meta = overrideCanvas ? null : $("topologyTokenSpeedMeta");
  const legend = overrideCanvas ? null : $("topologyTokenSpeedLegend");
  // Independent scales: prompt-processing (~hundreds t/s) and generation
  // (~tens t/s) each get their own max so neither line is flattened.
  const roundMax = (vals) => Math.max(10, Math.ceil(Math.max(...vals, 0) / 10) * 10);
  const promptMax = roundMax(samples.map(topologyPromptTps).filter((v) => v > 0));
  const genMax = roundMax(samples.map(topologyEvalTps).filter((v) => v > 0));
  drawMetricChart(canvas, samples, [
    { color: "rgba(96, 165, 250, 0.9)", mode: "line", value: topologyPromptTps, max: promptMax },
    { color: "rgba(105, 208, 144, 0.95)", mode: "line", value: topologyEvalTps, max: genMax },
  ], {
    max: promptMax, markers: true, gaps: true,
    // Dual axis: prompt (blue) scale on the left, gen (green) on the right,
    // each color-matched to its line. Suffix "" keeps ticks compact (the
    // legend already spells out the units).
    gridLabels: true, gridLabelColor: "rgba(96, 165, 250, 0.75)",
    rightLabels: true, rightMax: genMax, rightLabelColor: "rgba(105, 208, 144, 0.8)",
  });
  attachTokenChartHover(canvas, samples);
  const latest = samples[samples.length - 1] || {};
  const prompt = topologyPromptTps(latest);
  const evalSpeed = topologyEvalTps(latest);
  if (meta) meta.textContent = samples.length ? NodeTokenTelemetry.label(prompt, evalSpeed) : t("chartWaiting");
  if (legend) {
    legend.innerHTML = [
      `<span class="topology-history-route" style="--route-color: rgba(96, 165, 250, 0.95)">prompt ≤${promptMax}</span>`,
      `<span class="topology-history-route" style="--route-color: rgba(105, 208, 144, 0.95)">gen ≤${genMax}</span>`,
    ].join("");
  }
  canvas.title = "";
  // Returned so the expanded modal can show the per-series scale in its legend
  // (each line is normalized to its own max, so there is no single Y axis).
  return { promptMax, genMax };
}

export function drawTopologyVramHistory(samples, overrideCanvas) {
  const canvas = overrideCanvas || $("topologyVramChart");
  if (!canvas) return;
  const meta = overrideCanvas ? null : $("topologyVramMeta");
  drawMetricChart(canvas, samples, [
    { value: ServerFigures.vram, color: "rgba(125, 211, 252, 0.85)", mode: "line" },
  ], { max: 100, maxLabel: "100%", gaps: true });
  const latest = samples[samples.length - 1] || {};
  if (meta) {
    const used = latest.gpu?.memoryUsedMiB;
    const total = latest.gpu?.memoryTotalMiB;
    const pct = ServerFigures.vram(latest);
    meta.textContent = used != null ? `${MachineSize.pageMiB(used)} / ${MachineSize.pageMiB(total)}` : (pct != null ? `${pct}%` : "—");
  }
}

export function drawTopologyPowerHistory(samples, overrideCanvas) {
  const canvas = overrideCanvas || $("topologyPowerChart");
  if (!canvas) return;
  const meta = overrideCanvas ? null : $("topologyPowerMeta");
  // The scale stands on measured watts alone: a gap is not a 0 W reading, and a figure no card named is not a number (issue #150).
  const maxPower = Math.max(50, ...samples.map(ServerFigures.power).filter((v) => v != null));
  drawMetricChart(canvas, samples, [
    { value: ServerFigures.power, color: "rgba(45, 212, 191, 0.85)", mode: "line" },
  ], { max: maxPower, gridLabels: true, gridLabelSuffix: "W", gridDivisions: 6, gaps: true });
  const latest = samples[samples.length - 1] || {};
  const power = ServerFigures.power(latest);
  if (meta) meta.textContent = power == null ? "—" : `${power.toFixed(1)} W`;
}

/**
 * What a sample of a machine measured, for the board's figures (issues #137, #150): the figure, or null where nothing was measured —
 * a memory the controller could not read (`memory.ok` false) or whose total it does not know, a processor share or a rate that two
 * readings did not give (the first sample after a start; a Mac, which has no /proc), a card's VRAM share or watts that no card
 * reported (the scout's rows say null; a machine without cards reports none). The value over each chart and the chart's own line read
 * the figure here, and so they say one thing: the value said «—» while the line drew 0, an unmeasured machine drawn as an idle one.
 * A measured 0 stays 0; null is a gap in the chart and «—» in the value.
 */
export class ServerFigures {
  /** A figure the machine measured: a number of 0 or more, else null (the rule of NodeTokenTelemetry, one for the board's figures). */
  static number(value) { return NodeTokenTelemetry.number(value); }

  /** The processor's share busy, %. */
  static cpu(sample) { return ServerFigures.number(sample?.cpu?.total); }

  /** The memory's share used, %: none from a memory that was not read. */
  static memory(sample) { return sample?.memory?.ok ? ServerFigures.number(sample.memory.usedPct) : null; }

  /** The network's bytes a second in, and out. */
  static received(sample) { return ServerFigures.number(sample?.net?.rxBytesPerSec); }

  static sent(sample) { return ServerFigures.number(sample?.net?.txBytesPerSec); }

  /** The disks' bytes a second read, and written. */
  static read(sample) { return ServerFigures.number(sample?.disk?.readBytesPerSec); }

  static written(sample) { return ServerFigures.number(sample?.disk?.writeBytesPerSec); }

  /** The cards' share of VRAM used, %: `memoryPct`, or the older name `memoryUtilPct`; none where no card measured it (issue #150). */
  static vram(sample) { return ServerFigures.number(sample?.gpu?.memoryPct ?? sample?.gpu?.memoryUtilPct); }

  /** The cards' power draw, W: none where no card measured it (issue #150). */
  static power(sample) { return ServerFigures.number(sample?.gpu?.powerW); }

  /** A rate as its value says it: «—» where it was not measured. */
  static rateWords(value) { return value == null ? "—" : formatRate(value); }
}

export function drawTopologyServerStats(samples) {
  if (!samples.length) return;
  const latest = samples[samples.length - 1] || {};

  // CPU
  const cpuEl = $("topologyCpuValue");
  const cpu = ServerFigures.cpu(latest);
  if (cpuEl) cpuEl.textContent = cpu == null ? "—" : `${cpu}%`;
  drawMetricChart($("topologyCpuChart"), samples, [
    { value: ServerFigures.cpu, color: "rgba(244, 191, 79, 0.85)" },
  ], { max: 100, maxLabel: "100%", gaps: true });

  // RAM
  const memEl = $("topologyMemValue");
  const memory = ServerFigures.memory(latest);
  if (memEl) memEl.textContent = memory == null ? "—" : `${memory}% · ${MachineSize.pageMiB(latest.memory.availableMiB)} free`;
  drawMetricChart($("topologyMemChart"), samples, [
    { value: ServerFigures.memory, color: "rgba(251, 146, 60, 0.85)", mode: "line" },
  ], { max: 100, maxLabel: "100%", gaps: true });

  // Network
  const words = ServerFigures.rateWords;
  const netEl = $("topologyNetValue");
  if (netEl) netEl.textContent = `↓ ${words(ServerFigures.received(latest))} / ↑ ${words(ServerFigures.sent(latest))}`;
  const maxNet = Math.max(1024, ...samples.flatMap((s) => [ServerFigures.received(s), ServerFigures.sent(s)]).filter((v) => v != null));
  drawMetricChart($("topologyNetChart"), samples, [
    { value: ServerFigures.received, color: "rgba(139, 140, 246, 0.85)" },
    { value: ServerFigures.sent, color: "rgba(217, 133, 216, 0.85)" },
  ], { max: maxNet, maxLabel: formatRate(maxNet), gaps: true });

  // Disk
  const diskEl = $("topologyDiskValue");
  if (diskEl) diskEl.textContent = `R ${words(ServerFigures.read(latest))} / W ${words(ServerFigures.written(latest))}`;
  const maxDisk = Math.max(1024, ...samples.flatMap((s) => [ServerFigures.read(s), ServerFigures.written(s)]).filter((v) => v != null));
  drawMetricChart($("topologyDiskChart"), samples, [
    { value: ServerFigures.read, color: "rgba(163, 230, 53, 0.85)" },
    { value: ServerFigures.written, color: "rgba(255, 133, 133, 0.85)" },
  ], { max: maxDisk, maxLabel: formatRate(maxDisk), gaps: true });

  // Processes
  const procEl = $("topologyProcessValue");
  if (procEl) procEl.textContent = latest.processes?.[0]
    ? `${latest.processes[0].name} ${Number(latest.processes[0].cpuPct || 0).toFixed(1)}%`
    : "—";
  const procList = $("topologyProcesses");
  if (procList) {
    procList.innerHTML = (latest.processes || []).slice(0, 10).map((row) => `
      <div class="topology-process-row">
        <span>${escapeHtml(row.name || "")}</span>
        <code>${escapeHtml(String(row.pid || ""))}</code>
        <strong>${Number(row.cpuPct || 0).toFixed(1)}%</strong>
        <span>${MachineSize.pageMiB(row.rssMiB)}</span>
      </div>
    `).join("") || `<div class="topology-muted" style="padding:6px 0">${t("chNoData")}</div>`;
  }

  // Meta
  const metaEl = $("topologyServerStatsMeta");
  if (metaEl) metaEl.textContent = t("chSamples", { n: samples.length });
}


// The incidents panel's rows, the newest first and at most LIMIT of them: one row per incident the operator can tell
// apart (issue #78). A kept record comes under its key — the controller's log names each once — so a key seen twice is
// one incident however it came; requests the panel would draw alike (the same moment, words and way) are one row that
// says how many, "×2". The count on the board's button counts these rows.
export class IncidentRows {
  static LIMIT = 8;

  // The moment a row says: when its request ended, else when it began, else when the monitor kept it.
  static moment(item) {
    return Number(item.finishedAt || item.startedAt || item.time || 0);
  }

  // Omit the query string (it may carry a key). Old exits stay literal, even if a name starts with a cloud.
  static detailHtml(item) {
    const cloud = item.upstreamType === "cloud" && item.exit
      ? CaravanIcon.html("cloud") + `<span class="sr-only">${escapeHtml(t("tokensKindCloud"))}</span> ` : "";
    const at = IncidentRows.moment(item);
    const path = String(item.path || "").split("?")[0];
    return [
      at ? escapeHtml(Dating.of(lang).clock(at)) : "",
      escapeHtml(item.client || ""),
      item.method && path ? escapeHtml(`${item.method} ${path}`) : "",
      item.status ? escapeHtml(`status ${item.status}`) : "",
      item.exit ? `→ ${cloud}${escapeHtml(item.exit)}` : "",
      escapeHtml(item.correlation || ""),
    ].filter(Boolean).join(" · ");
  }

  // The rows of `items`, each with its `incident`: the newest first, a key once, rows drawn alike as one with `times`.
  static of(items) {
    const keys = new Set();
    const alike = new Map();
    const rows = [];
    for (const item of [...items].sort((a, b) => IncidentRows.moment(b) - IncidentRows.moment(a))) {
      if (item.key) {
        if (keys.has(item.key)) continue;
        keys.add(item.key);
      }
      const { kind, title, summary, cause } = item.incident;
      const face = JSON.stringify([kind, title, summary, cause || "", IncidentRows.detailHtml(item)]);
      const same = alike.get(face);
      if (same) {
        same.times += 1;
        continue;
      }
      const row = { ...item, times: 1 };
      alike.set(face, row);
      rows.push(row);
    }
    return rows.slice(0, IncidentRows.LIMIT);
  }
}

export function topologyIncidentItems(samples) {
  const persisted = Array.isArray(ui.latestSystemMonitor?.incidents) ? ui.latestSystemMonitor.incidents : [];
  if (persisted.length) {
    const cutoff = Date.now() / 1000 - 86400;
    return IncidentRows.of(persisted
      .filter((row) => row.kind !== "fallback_active" && (row.time || row.finishedAt || row.startedAt || 0) >= cutoff)
      .map((row) => ({
        ...row,
        incident: {
          kind: row.kind || "incident",
          title: row.title || "route incident",
          summary: row.summary || "",
          cause: row.cause || topologyIncidentCause(row, row.kind || "incident"),
        },
      })));
  }
  const items = [];
  const seen = new Set();
  const add = (item) => {
    const incident = topologyIncidentForItem(item);
    if (!incident) return;
    if (incident.kind === "fallback" || incident.kind === "fallback_active") return;
    const key = `${item.id || item.label}:${item.startedAt || ""}:${item.finishedAt || ""}:${incident.title}`;
    if (seen.has(key)) return;
    seen.add(key);
    items.push({ ...item, incident });
  };
  SampleSpan.last(samples, 600).forEach((sample) => {
    const correlated = sample.correlatedActivity || {};
    (correlated.activeRequests || []).forEach(add);
    (correlated.recentRequests || []).slice(0, 10).forEach(add);
  });
  return IncidentRows.of(items);
}

export function renderTopologyIncidents(samples = systemSamples(ui.latestSystemMonitor)) {
  const panel = $("topologyIncidents");
  const meta = $("topologyIncidentsMeta");
  if (!panel) return;
  const incidents = topologyIncidentItems(samples || []);
  if (meta) meta.textContent = incidents.length ? t("incidentsRecent", { n: incidents.length }) : t("incidentsClear");
  // Reflect the count on the board's incidents button (Pools header).
  document.querySelectorAll("[data-board-incidents-count]").forEach((el) => {
    el.textContent = String(incidents.length);
  });
  document.querySelectorAll("[data-board-incidents]").forEach((btn) => {
    btn.classList.toggle("has-incidents", incidents.length > 0);
  });
  if (!incidents.length) {
    panel.innerHTML = `<div class="topology-incident-empty">${escapeHtml(t("noIncidents"))}</div>`;
    return;
  }
  panel.innerHTML = incidents.map((item) => {
    const incident = item.incident;
    const times = item.times > 1 ? ` ×${item.times}` : "";
    return `
      <div class="topology-incident-row ${["failed", "upstream_timeout"].includes(incident.kind) ? "failed" : ""}">
        <strong>${escapeHtml(incident.title)}${times}</strong>
        <span>${escapeHtml(incident.summary)}</span>
        ${incident.cause ? `<span>${escapeHtml(`likely: ${incident.cause}`)}</span>` : ""}
        <small>${IncidentRows.detailHtml(item)}</small>
      </div>
    `;
  }).join("");
}

export let _routeActivityDrawState = null;

// Maps a route-activity state to an i18n key (resolved through t() at render).
export const ROUTE_ACTIVITY_STATE_LABELS = {
  active:             "ratActive",
  cloud_active:       "ratCloudActive",
  queued:             "ratQueued",
  recent:             "ratRecent",
  cloud_recent:       "ratCloudRecent",
  preempting:         "ratPreempting",
  slow:               "ratSlow",
  degraded:           "ratDegraded",
  client_disconnected:"ratClientLeft",
  failed:             "ratFailed",
};

export function initRouteActivityCanvasHover() {
  const canvas = $("routeActivityModalCanvas");
  const tooltip = $("routeActivityTooltip");
  if (!canvas || !tooltip) return;
  canvas.addEventListener("mousemove", (e) => {
    const s = _routeActivityDrawState;
    if (!s) { tooltip.hidden = true; return; }
    const rect = canvas.getBoundingClientRect();
    const cssX = e.clientX - rect.left;
    const cssY = e.clientY - rect.top;
    const rowIndex = Math.floor((cssY - s.padTop) / (s.rowH + s.rowGap));
    if (rowIndex < 0 || rowIndex >= s.routes.length) { tooltip.hidden = true; return; }
    const bucketIndex = Math.floor((cssX * s.dpr - 8) / s.barW);
    if (bucketIndex < 0 || bucketIndex >= s.buckets.length) { tooltip.hidden = true; return; }
    const route = s.routes[rowIndex];
    const bucket = s.buckets[bucketIndex];
    const state = topologyRouteActivityForBucket(bucket, route);
    const retentionSec = ui.latestSystemMonitor?.retentionSeconds || 600;
    const secsAgo = Math.round((s.buckets.length - 1 - bucketIndex) * retentionSec / s.buckets.length);
    const timeLabel = secsAgo < 5 ? t("ratNow") : secsAgo < 60 ? t("ratSecsAgo", { s: secsAgo }) : t("ratMinsAgo", { m: Math.round(secsAgo / 60) });
    const color = state ? topologyRouteActivityColor(null, state) : "rgba(150,162,168,0.2)";
    const border = "";
    const stateLabel = t(ROUTE_ACTIVITY_STATE_LABELS[state] || "topologyNoActivity");
    tooltip.innerHTML =
      `<span class="rat-route">${escapeHtml(route)}</span>` +
      `<span class="rat-state"><i style="background:${color}${border}"></i>${state === "cloud_active" || state === "cloud_recent" ? CaravanIcon.html("cloud") + " " : ""}${escapeHtml(stateLabel)}</span>` +
      `<span class="rat-time">${escapeHtml(timeLabel)}</span>`;
    tooltip.hidden = false;
    const tx = Math.min(e.clientX + 16, window.innerWidth - 210);
    const ty = Math.max(8, Math.min(e.clientY - 12, window.innerHeight - 90));
    tooltip.style.left = `${tx}px`;
    tooltip.style.top = `${ty}px`;
  });
  canvas.addEventListener("mouseleave", () => { tooltip.hidden = true; });
}

export function buildRouteActivityLegendHtml() {
  const items = [
    { color: "rgba(37,99,235,0.92)",   label: t("ralRunLocal") },
    { color: "rgba(186,230,253,0.92)", icon: "cloud", label: t("ralCloudActive") },
    { color: "rgba(96,165,250,0.60)",  label: t("ralQueued") },
    { color: "rgba(52,211,153,0.75)",  label: t("ralDoneOk") },
    { color: "rgba(99,102,241,0.82)",  icon: "cloud", label: t("ralCloudDone") },
    { color: "rgba(45,212,191,0.82)",  label: t("ralSlowOk") },
    { color: "rgba(167,139,250,0.88)", label: t("ralPreempted") },
    { color: "rgba(228,173,83,0.88)",  label: t("ralIncident") },
    { color: "rgba(250,204,21,0.82)",  label: t("ralClientGone") },
    { color: "rgba(255,120,120,0.90)", label: t("ralError") },
  ];
  return items.map(({ color, label, border, icon }) =>
    `<span class="ral-item"><i style="background:${color}${border ? `;outline:${border}` : ""}"></i>${icon ? CaravanIcon.html(icon) + " " : ""}${escapeHtml(label)}</span>`
  ).join("");
}

export const CHART_EXPAND_CONFIGS = {
  gpu:    { titleKey: "chartGpuHistory", height: 200 },
  tokens: { titleKey: "chartTokenSpeed", height: 200 },
  vram:   { titleKey: "chartVram",       height: 180 },
  power:  { titleKey: "chartPower",      height: 260 },
};

export let _chartExpandType = null;

export function openChartModal(type) {
  _chartExpandType = type;
  const overlay = $("chartExpandOverlay");
  if (!overlay) return;
  let config = CHART_EXPAND_CONFIGS[type] || {};
  if (String(type).startsWith("node:")) {
    const [, id, key] = String(type).split(":");
    const node = (topology?.nodes || []).find((nd) => String(nd.id) === id);
    const base = CHART_EXPAND_CONFIGS[key] || {};
    config = { title: `${node?.name || id} · ${base.titleKey ? t(base.titleKey) : key}`, height: base.height || 200 };
  }
  const titleEl = $("chartExpandTitle");
  if (titleEl) titleEl.textContent = config.title || (config.titleKey ? t(config.titleKey) : type);
  const canvas = $("chartExpandCanvas");
  if (canvas) canvas.style.height = `${config.height || 200}px`;
  overlay.hidden = false;
  drawChartModal();
}

export function closeChartModal() {
  const overlay = $("chartExpandOverlay");
  if (overlay) overlay.hidden = true;
  _chartExpandType = null;
}

export function drawChartModal() {
  const overlay = $("chartExpandOverlay");
  if (!overlay || overlay.hidden) return;
  const canvas = $("chartExpandCanvas");
  if (!canvas) return;
  const legendEl = $("chartExpandLegend");
  // Per-node chart: draw the node's own history instead of the controller's.
  if (String(_chartExpandType).startsWith("node:")) {
    const [, id, key] = String(_chartExpandType).split(":");
    const node = (topology?.nodes || []).find((nd) => String(nd.id) === id);
    if (!node) return;
    if (key === "gpu") drawTopologyGpuHistoryOnCanvas(_nodeGpuSamples(node), canvas);
    else if (key === "vram") drawTopologyVramHistory(_nodeGpuSamples(node), canvas);
    else if (key === "power") drawTopologyPowerHistory(_nodeGpuSamples(node), canvas);
    else if (key === "tokens") {
      const tmax = drawTopologyTokenSpeedHistory(_nodeTokenSamples(node), canvas) || {};
      if (legendEl) legendEl.innerHTML = [
        `<span class="ral-item"><i style="background:rgba(96,165,250,0.95)"></i>prompt ≤${tmax.promptMax ?? "—"} t/s</span>`,
        `<span class="ral-item"><i style="background:rgba(105,208,144,0.95)"></i>gen ≤${tmax.genMax ?? "—"} t/s</span>`,
      ].join("");
      return;
    }
    if (legendEl) legendEl.innerHTML = "";
    return;
  }
  // Only a node's chart opens here: the controller's own chart widget went
  // with its cells in step 6.9.
}

export let _routeActivityHoverBound = false;
export let _routeActivityNode = null;  // when set, the modal shows only this node's routes
export function openRouteActivityModal(nodeId) {
  _routeActivityNode = (typeof nodeId === "string" && nodeId) ? nodeId : null;
  const overlay = $("routeActivityOverlay");
  if (!overlay) return;
  const titleEl = overlay.querySelector(".modal-head-row strong");
  if (titleEl) {
    // Opened whole, it is the clients' chart (the board's strip under the clients); from a machine's
    // card, the routes its cells served.
    const node = (topology?.nodes || []).find((nd) => String(nd.id) === _routeActivityNode);
    titleEl.textContent = node ? `${t("routeActivity")} · ${node.name || node.id}` : t("clientActivity");
  }
  overlay.hidden = false;
  if (!_routeActivityHoverBound) { _routeActivityHoverBound = true; initRouteActivityCanvasHover(); }
  drawRouteActivityModal();
}

export function closeRouteActivityModal() {
  const overlay = $("routeActivityOverlay");
  if (overlay) overlay.hidden = true;
  const tt = $("routeActivityTooltip");
  if (tt) tt.hidden = true;
}

export function drawRouteActivityModal() {
  const overlay = $("routeActivityOverlay");
  if (!overlay || overlay.hidden) return;
  const canvas = $("routeActivityModalCanvas");
  if (!canvas) return;
  const samples = SampleSpan.last(systemSamples(ui.latestSystemMonitor), 600);
  const cssW = canvas.offsetWidth || 800;
  const dpr = window.devicePixelRatio || 1;
  const columns = Math.max(1, Math.min(600, Math.floor(cssW)));
  const bucketSize = Math.max(1, Math.ceil((samples.length || 1) / columns));
  const buckets = [];
  for (let i = 0; i < samples.length; i += bucketSize) buckets.push(samples.slice(i, i + bucketSize));
  const plotW = cssW * dpr - 16;
  const barW = Math.max(1, plotW / Math.max(1, buckets.length));
  drawTopologyRouteHistory(samples, buckets, barW, canvas, {
    rowH: 28, rowGap: 5, hover: true,
    routes: _routeActivityNode ? nodeRouteLabels(_routeActivityNode) : clientActivityLabels(),
    filter: _routeActivityNode ? nodeActivityFilter(_routeActivityNode) : null,
  });
  const legendEl = $("routeActivityLegend");
  if (legendEl) legendEl.innerHTML = buildRouteActivityLegendHtml();
}

export function drawTopologyRouteHistory(samples, buckets, barW, overrideCanvas, opts = {}) {
  const canvas = overrideCanvas || $("topologyRouteHistoryChart");
  const legend = overrideCanvas ? null : $("topologyGpuHistoryLegend");
  if (!canvas) return;
  // Row order = the board's client order (live first, then by name), so the
  // strip, the modal and the lane agree on who is where.
  const routes = [];
  if (Array.isArray(opts.routes)) {
    // Caller restricted the rows (e.g. a per-node Route Activity).
    opts.routes.forEach((name) => { if (name && !routes.includes(name)) routes.push(name); });
  } else {
    orderedRouteLabels(topology?.proxies || []).forEach((name) => routes.push(name));
  }
  if (!routes.length && !Array.isArray(opts.routes)) {
    // Fallback to any observed routes if proxies aren't loaded yet.
    const seen = new Map();
    samples.forEach((sample) => {
      topologyRouteActivityForSample(sample).forEach((_state, route) => {
        if (route && !seen.has(route)) seen.set(route, true);
      });
    });
    seen.forEach((_v, route) => routes.push(route));
  }
  // Resize canvas vertically so every row has a readable height.
  const rowH = opts.rowH ?? 14;
  const rowGap = opts.rowGap ?? 3;
  const padTop = opts.pad ?? 6;
  const padBottom = opts.pad ?? 6;
  if (routes.length) {
    const targetCssH = padTop + padBottom + routes.length * rowH + Math.max(0, routes.length - 1) * rowGap;
    canvas.style.height = `${targetCssH}px`;
  }
  const ctx = canvas.getContext("2d");
  const { width, height, dpr } = chartSize(canvas, { minHeight: 1 });
  const pad = { left: 8, right: 8, top: padTop * dpr, bottom: padBottom * dpr };
  const plotW = width - pad.left - pad.right;
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = "#050607";
  ctx.fillRect(0, 0, width, height);
  if (!routes.length) {
    ctx.fillStyle = "rgba(220, 233, 233, 0.5)";
    ctx.font = `${11 * dpr}px system-ui, sans-serif`;
    ctx.fillText("no route activity samples", pad.left, Math.round(height / 2));
    if (legend) legend.innerHTML = "";
    return;
  }
  // Rows and not one sample: the monitor has not answered yet. Empty rows would read as quiet clients.
  if (!samples.length) {
    ctx.fillStyle = "rgba(220, 233, 233, 0.5)";
    ctx.font = `${11 * dpr}px system-ui, sans-serif`;
    ctx.fillText(t("chNoData"), pad.left, Math.round(height / 2));
    if (opts.hover) _routeActivityDrawState = null;
    return;
  }
  const rowHpx = rowH * dpr;
  const rowGapPx = rowGap * dpr;
  let marks = 0;
  routes.forEach((route, rowIndex) => {
    const y = pad.top + rowIndex * (rowHpx + rowGapPx);
    ctx.fillStyle = "rgba(160, 180, 185, 0.08)";
    ctx.fillRect(pad.left, y, plotW, rowHpx);
    buckets.forEach((bucket, index) => {
      const state = topologyRouteActivityForBucket(bucket, route, opts.filter || null);
      if (!state) return;
      const x = pad.left + index * barW;
      ctx.fillStyle = topologyRouteActivityColor(route, state);
      ctx.fillRect(x, y, Math.max(1, barW - 1), rowHpx);
      marks += 1;
    });
  });
  // No request in the window, and the caller has words for it (a client's own row): said, not left
  // as an empty row that reads as nothing.
  if (!marks && opts.idle) {
    ctx.fillStyle = "rgba(220, 233, 233, 0.5)";
    ctx.font = `${9 * dpr}px system-ui, sans-serif`;
    ctx.textBaseline = "middle";
    ctx.fillText(opts.idle, pad.left + 4 * dpr, Math.round(height / 2));
  }
  // Row labels on top of bars, with a dark halo for contrast against colored fills. A row on a
  // client's own card has its name in the card's head: none here (`labels: false`).
  ctx.font = `${10 * dpr}px ui-monospace, Menlo, monospace`;
  ctx.textBaseline = "middle";
  ctx.textAlign = "left";
  if (opts.labels !== false) {
    routes.forEach((route, rowIndex) => {
      const y = pad.top + rowIndex * (rowHpx + rowGapPx) + rowHpx / 2;
      ctx.shadowColor = "rgba(0,0,0,0.85)";
      ctx.shadowBlur = 3 * dpr;
      ctx.fillStyle = "rgba(232, 240, 240, 0.92)";
      ctx.fillText(route, pad.left + 6 * dpr, y);
    });
  }
  ctx.shadowColor = "transparent";
  ctx.shadowBlur = 0;
  const latest = samples[samples.length - 1] || {};
  const latestRoutes = [...topologyRouteActivityForSample(latest, opts.filter || null).keys()];
  if (legend) legend.innerHTML = "";
  // Native title only on the small chart; modal uses the custom hover tooltip
  if (!overrideCanvas) {
    canvas.title = latestRoutes.length
      ? `routes now: ${latestRoutes.join(", ")}`
      : `recent routes: ${routes.join(", ")}`;
  } else if (opts.title !== undefined) {
    canvas.title = opts.title;   // a client's own row keeps what a click on it does
  } else {
    canvas.title = "";
    // The window's hover reads where its own rows and columns are. The strips are drawn after it on
    // every sample (a machine's, the clients'), and each one took this over: the window's tooltip
    // named another chart's rows.
    if (opts.hover) _routeActivityDrawState = { routes, buckets, barW, rowH, rowGap, padTop, dpr };
  }
}

export function topologyRouteActivityPriority(state) {
  return { failed: 8, client_disconnected: 7, preempting: 6, degraded: 5, active: 4, cloud_active: 4, slow: 3, recent: 2, cloud_recent: 2, queued: 1 }[state] || 0;
}

export function topologyRouteActivitySet(map, route, state) {
  if (!route) return;
  const current = map.get(route);
  if (!current || topologyRouteActivityPriority(state) > topologyRouteActivityPriority(current)) {
    map.set(route, state);
  }
}

export function topologyRouteActivityForSample(sample, filter = null) {
  const activity = new Map();
  const correlated = sample?.correlatedActivity || {};
  const sampleTime = Number(sample?.time || 0);
  // Skip items the filtered node did not serve: cloud requests use no local
  // GPU, and an upstream that isn't one of the node's cells means another
  // host handled it. Items without an upstream yet (queued) stay visible.
  const skipItem = (item) => {
    if (!filter) return false;
    if (item.isCloud) return true;
    const up = String(item.upstream || "").trim();
    return !!up && !filter.endpoints.has(up);
  };
  // The monitor's correlations name every local route with a request in
  // flight, whichever machine serves it — the fleet-wide picture only. A
  // node's picture is what its own cells served (skipItem above): the
  // controller's node used to take the correlations as its own, and lit
  // routes another machine was serving.
  if (!filter) {
    (correlated.gpu?.activeRoutes || []).forEach((route) => topologyRouteActivitySet(activity, route, "active"));
    if (!filter) (correlated.gpu?.cloudActiveRoutes || []).forEach((route) => topologyRouteActivitySet(activity, route, "cloud_active"));
    (correlated.llamaServer?.activeRoutes || []).forEach((route) => topologyRouteActivitySet(activity, route, "active"));
  }
  (correlated.activeRequests || []).forEach((item) => {
    if (skipItem(item)) return;
    const incident = topologyIncidentForItem(item);
    const isQueued = topologyIsQueuedItem(item);
    const isPreempting = String(item.phase || "") === "preempting";
    let state;
    if (incident?.kind === "failed" || incident?.kind === "upstream_timeout") state = "failed";
    else if (incident?.kind === "client_disconnected") state = "client_disconnected";
    else if (isPreempting) state = "preempting";
    else if (isQueued) state = "queued";
    else state = item.isCloud ? "cloud_active" : "active";
    topologyRouteActivitySet(activity, item.label, state);
  });
  (correlated.recentRequests || []).forEach((item) => {
    if (skipItem(item)) return;
    const eventTime = Number(item.finishedAt || item.startedAt || 0);
    if (!sampleTime || !eventTime || Math.abs(sampleTime - eventTime) > 3) return;
    const incident = topologyIncidentForItem(item);
    let state;
    if (incident?.kind === "failed" || incident?.kind === "upstream_timeout") state = "failed";
    else if (incident?.kind === "client_disconnected") state = "client_disconnected";
    else if (incident?.kind === "slow") state = "slow";
    else if (incident) state = "degraded";
    else state = item.isCloud ? "cloud_recent" : "recent";
    topologyRouteActivitySet(activity, item.label, state);
  });
  return activity;
}

export function topologyRouteActivityForBucket(bucket, route, filter = null) {
  let state = "";
  bucket.forEach((sample) => {
    const next = topologyRouteActivityForSample(sample, filter).get(route);
    if (next && topologyRouteActivityPriority(next) > topologyRouteActivityPriority(state)) {
      state = next;
    }
  });
  return state;
}

export function topologyRouteActivityColor(_route, state) {
  if (state === "failed")             return "rgba(255, 120, 120, 0.90)"; // red — hard error / timeout
  if (state === "client_disconnected") return "rgba(250, 204,  21, 0.82)"; // yellow — client left on its own
  if (state === "preempting")         return "rgba(167, 139, 250, 0.88)"; // purple — being preempted
  if (state === "slow")               return "rgba( 45, 212, 191, 0.82)"; // teal — slow, but succeeded
  if (state === "degraded")           return "rgba(228, 173,  83, 0.88)"; // orange — incident (non-fatal)
  if (state === "active")             return "rgba( 37,  99, 235, 0.92)"; // dark blue — running locally
  if (state === "cloud_active")       return "rgba(186, 230, 253, 0.92)"; // light cloud blue — being handled by the cloud
  if (state === "recent")             return "rgba( 52, 211, 153, 0.75)"; // green — just finished normally
  if (state === "cloud_recent")       return "rgba( 99, 102, 241, 0.82)"; // indigo — cloud finished normally
  if (state === "queued")             return "rgba( 96, 165, 250, 0.60)"; // light blue — waiting in queue
  return "rgba(150, 162, 168, 0.48)";
}

export function latestSample(samples) {
  return samples.length ? samples[samples.length - 1] : {};
}

export function formatEventTime(value) {
  if (!value) return "";
  if (typeof value === "number") {
    return Dating.of(lang).dateTime(value);
  }
  return String(value);
}
