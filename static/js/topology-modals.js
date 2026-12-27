// A row of the request log in words (history.js), the thresholds of the queue (topology-activity.js) and a client's own name.
import { appPrompt } from "./dialogs.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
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

