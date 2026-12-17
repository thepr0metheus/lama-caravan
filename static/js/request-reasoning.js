import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

/** One request's explicit controls, requested and forwarded. These do not assert that the model is currently thinking. */
export class RequestReasoning {
  static MODES = { on: "reasoningOn", off: "reasoningOff", auto: "reasoningAuto", default: "reasoningDefault",
    conflict: "reasoningConflict", specified: "reasoningSpecified", unknown: "reasoningUnknown" };

  static controls(item) {
    return item?.reasoning || { asked: item?.request?.reasoning ?? null, sent: null };
  }

  static words(value) {
    if (!value || typeof value !== "object") return t("reasoningUnknown");
    const mode = t(RequestReasoning.MODES[value.mode] || "reasoningUnknown");
    const effort = typeof value.effort === "string" && value.effort ? ` · ${value.effort}` : "";
    const budget = Number.isInteger(value.budgetTokens) && value.budgetTokens >= 0
      ? ` · ${t("reasoningBudget", { n: value.budgetTokens })}` : "";
    return mode + effort + budget;
  }

  static changed(asked, sent) {
    if (!asked || !sent) return false;
    return ["mode", "effort", "budgetTokens"].some((key) => asked[key] !== sent[key]);
  }

  static label(item) {
    const { asked, sent } = RequestReasoning.controls(item);
    return RequestReasoning.changed(asked, sent)
      ? `${RequestReasoning.words(asked)} → ${RequestReasoning.words(sent)}` : RequestReasoning.words(sent || asked);
  }

  static badge(item) {
    const { asked, sent } = RequestReasoning.controls(item);
    return `<span class="request-reasoning-badge" data-reasoning-mode="${escapeHtml((sent || asked)?.mode || "unknown")}" title="${escapeHtml(t("reasoningNote"))}">${escapeHtml(RequestReasoning.label(item))}</span>`;
  }

  static details(item) {
    const { asked, sent } = RequestReasoning.controls(item);
    const line = (label, value) => `<div><b>${escapeHtml(t(label))}</b> ${escapeHtml(RequestReasoning.words(value))}</div>`;
    const fields = { asked: asked?.fields ?? null, sent: sent?.fields ?? null };
    return `<div class="request-reasoning-details"><strong>${escapeHtml(t("reasoningControls"))}</strong>${line("reasoningAsked", asked)}${line("reasoningSent", sent)}`
      + `<p>${escapeHtml(t("reasoningNote"))}</p><pre>${escapeHtml(JSON.stringify(fields, null, 2))}</pre></div>`;
  }

  /** All parallel requests, keyed by request ID. A machine output identifies model traffic, not a particular serving copy. */
  static active(outputId, agents = {}) {
    if (!outputId) return [];
    const found = new Map();
    for (const [client, row] of Object.entries(agents)) {
      for (const item of Array.isArray(row?.active) ? row.active : []) {
        if (!item?.id || String(item.routedOutputId || "") !== String(outputId)) continue;
        found.set(String(item.id), { item, client: String(row.label || client) });
      }
    }
    return [...found.values()];
  }

  static requestsHtml(outputId, agents, working = false) {
    const rows = RequestReasoning.active(outputId, agents);
    if (!rows.length) return working ? `<p class="request-reasoning-empty">${escapeHtml(t("reasoningUnobserved"))}</p>` : "";
    return `<div class="request-reasoning-list"><small>${escapeHtml(t("reasoningModelTraffic"))}</small>${rows.map(({ item, client }) =>
      `<details class="request-reasoning-request" data-reasoning-request="${escapeHtml(item.id)}"><summary><span>${escapeHtml(client)}</span>${RequestReasoning.badge(item)}</summary>${RequestReasoning.details(item)}</details>`).join("")}</div>`;
  }
}
