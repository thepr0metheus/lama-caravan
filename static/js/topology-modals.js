// A row of the request log in words (history.js), the thresholds of the queue (topology-activity.js) and a client's own name.
import { appPrompt } from "./dialogs.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { RequestReasoning } from "./request-reasoning.js";
import { setTopology, topology } from "./state.js";
import { refreshTopology, renderTopology } from "./topology-render.js";
import { api, escapeHtml, toast } from "./utils.js";
export let queueThresholds = null;           // the answer of /api/queue-thresholds/recalc

export function topologyLogSummary(row) {
  const item = row.item || {};
  const parts = [
    row.timeIso || (row.time ? Dating.of(lang).dateTime(row.time) : ""),
    row.event || "",
    row.route || item.route || "",
    item.status || row.status ? `status ${item.status || row.status}` : "",
    item.error || row.error || "",
  ].filter(Boolean);
  return parts.join(" · ");
}

export function renderTopologyLogDetail(row) {
  const item = row.item || {};
  const status = item.status || row.status || 0;
  const isError = status >= 400 || item.error || row.error;
  const sections = [];
  sections.push(RequestReasoning.details(item));

  // Error body from upstream (e.g. chatgpt.com 400 response)
  const errBody = row.upstreamErrorBody;
  if (errBody) {
    let parsed = null;
    try { parsed = JSON.parse(errBody); } catch (_) {}
    sections.push(`<div class="log-detail-section log-detail-error">
      <div class="log-detail-label">Upstream error body</div>
      <pre class="log-detail-pre">${escapeHtml(parsed ? JSON.stringify(parsed, null, 2) : errBody)}</pre>
    </div>`);
  }

  // Cloud request metadata
  const cm = row.cloudMeta;
  if (cm) {
    const pills = [
      cm.model ? `<span class="log-detail-pill">model: ${escapeHtml(cm.model)}</span>` : "",
      cm.toolCount != null ? `<span class="log-detail-pill">tools: ${cm.toolCount}</span>` : "",
      cm.inputCount != null ? `<span class="log-detail-pill">messages: ${cm.inputCount}</span>` : "",
    ].filter(Boolean).join("");
    if (pills) sections.push(`<div class="log-detail-section"><div class="log-detail-label">Cloud request</div><div class="log-detail-pills">${pills}</div></div>`);
  }

  // Error message
  const errMsg = item.error || row.error;
  if (errMsg && !errBody) {
    sections.push(`<div class="log-detail-section log-detail-error"><div class="log-detail-label">Error</div><div class="log-detail-value">${escapeHtml(errMsg)}</div></div>`);
  }

  // Core fields
  const fields = [
    item.durationMs != null && ["Duration", `${item.durationMs} ms`],
    item.bytes != null && ["Bytes out", item.bytes],
    item.firstByteMs != null && ["First byte", `${item.firstByteMs} ms`],
    item.method && ["Method", item.method],
    item.path && ["Path", item.path],
    item.client && ["Client", item.client],
    item.upstream && ["Upstream", item.upstream],
  ].filter(Boolean);
  if (fields.length) {
    const rows2 = fields.map(([k, v]) => `<tr><td class="log-detail-key">${escapeHtml(k)}</td><td>${escapeHtml(String(v))}</td></tr>`).join("");
    sections.push(`<div class="log-detail-section"><table class="log-detail-table">${rows2}</table></div>`);
  }

  // Stream summary
  const st = item.stream;
  if (st && st.events) {
    const sr = [
      st.events && ["Events", st.events],
      st.deltaTextChars && ["Text chars", st.deltaTextChars],
      st.finishReasons?.length && ["Finish", st.finishReasons.join(", ")],
      st.usage?.total_tokens && ["Tokens", st.usage.total_tokens],
    ].filter(Boolean);
    if (sr.length) {
      const rows2 = sr.map(([k, v]) => `<tr><td class="log-detail-key">${escapeHtml(k)}</td><td>${escapeHtml(String(v))}</td></tr>`).join("");
      sections.push(`<div class="log-detail-section"><div class="log-detail-label">Stream</div><table class="log-detail-table">${rows2}</table></div>`);
    }
  }

  // Queue info
  const q = item.queue || row.queue;
  if (q && q.queuedMs) {
    sections.push(`<div class="log-detail-section"><div class="log-detail-label">Queue</div><div class="log-detail-pills"><span class="log-detail-pill">waited: ${q.queuedMs} ms</span>${q.preempted ? `<span class="log-detail-pill">preempted: ${escapeHtml(q.preempted)}</span>` : ""}</div></div>`);
  }

  // Raw JSON fallback toggle
  sections.push(`<details class="log-detail-raw"><summary>Raw JSON</summary><pre>${escapeHtml(JSON.stringify(row, null, 2))}</pre></details>`);

  return sections.join("");
}

export async function stopTopologyProxy(proxyId) {
  const proxy = (topology?.proxies || []).find((row) => row.id === proxyId);
  if (!proxy) return;
  await api("/api/agent-proxies/stop", {
    method: "POST",
    body: JSON.stringify({ routeId: proxy.id }),
  });
  await refreshTopology();
  toast("stop requested");
}

export async function editTopologyClientAlias(hostId, currentName) {
  const name = await appPrompt(t("dlgClientName"), { value: currentName || hostId, confirmLabel: t("save") });
  if (name === null) return;
  const data = await api("/api/topology/client-alias", {
    method: "POST",
    body: JSON.stringify({ hostId, name: name.trim() }),
  });
  setTopology(data.topology);
  renderTopology();
  toast(name.trim() ? "client name saved" : "client name reset");
}

export async function recalcQueueThresholds() {
  try {
    const data = await api("/api/queue-thresholds/recalc", { method: "POST", body: "{}" });
    if (data?.thresholds) {
      queueThresholds = data.thresholds;
    }
  } catch (_) { /* non-critical */ }
}

