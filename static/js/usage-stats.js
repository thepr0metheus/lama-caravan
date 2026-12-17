import { CaravanIcon } from "./caravan-icons.js";
// Usage & spend statistics modal, pricing edits, provider cost fetches.
import { renderTopologyCloudProviders } from "./cloud.js";
import { lang, t } from "./i18n.js";
import { Counting, Dating } from "./i18n-data.js";
import { Money } from "./money.js";
import { topology, ui } from "./state.js";
import { renderTopology } from "./topology-render.js";
import { $, api, escapeHtml, toast } from "./utils.js";
// (proxy squares + proxy detail popover removed — the proxy now lives on the client
// route row and is managed via the Proxy Ports registry modal.)

// Cache: accountId → { data, fetchedAt, loading, error }
// Good data has no TTL — it is fetched once on first render, then again only by the
// ↻ button, a spent reset or a return to the tab (refreshUsageReading). A FAILURE is
// different: it must expire, or the panel it feeds is gone for the life of the tab.
export const subscriptionUsageCache = new Map();
// How long a failed fetch is remembered before another attempt is allowed. These
// fetchers run from the RENDER path, so retrying with no cooldown would turn a
// down endpoint into a request per repaint.
const FETCH_RETRY_MS = 60000;

/** Should we (re)fetch for this account? Skip while one is in flight and while we
 *  hold good data — unless `force`d by a refresh; retry a failure once the cooldown
 *  has passed.
 *
 *  The bug this replaces: `if (cached) return` treated a stored FAILURE as a
 *  completed fetch. One transient error — a controller restart, a dropped
 *  connection — poisoned the cache permanently, and since the renderer draws
 *  nothing when data is missing, a whole panel vanished from the card with no
 *  message and no way back short of reloading the page. */
// Who draws again when a reading lands: the main board's cloud lane, and whoever else asked —
// Routing's board (pool-board.js), which has no such lane. One call where each reading ends
// (and where a reading starts again by hand, to show it being read); a read the guard below
// skips calls nothing, so a drawing that asks for a reading cannot loop on itself.
export const READING_LANDED = new Set();
export function readingLanded() {
  renderTopologyCloudProviders();
  for (const drawAgain of READING_LANDED) {
    try { drawAgain(); } catch { /* a listener's own failure is not the reading's */ }
  }
}

function _shouldFetch(cache, accountId, force = false) {
  const c = cache.get(accountId);
  if (!c) return true;
  if (c.loading) return false;
  if (force) return true;
  if (c.data) return false;                       // have it; a refresh forces
  return Date.now() - (c.fetchedAt || 0) >= FETCH_RETRY_MS;
}
// API providers: official spend via /v1/organization/costs (needs api.usage.read scope).
export const apiCostsCache = new Map();
// OpenRouter: key info + daily token limit + request rate limit.
export const openrouterLimitsCache = new Map();
// DeepSeek: what is left on the balance its tokens are paid from.
export const deepseekBalanceCache = new Map();
// One reading of what a key's provider says of the key, kept in its cache. Already retried on error, but with no cooldown a
// persistently dead endpoint got a request per repaint: the guard is here, for all of them.
async function readKeyReport(cache, accountId, route, force) {
  if (!_shouldFetch(cache, accountId, force)) return;
  cache.set(accountId, { ...(cache.get(accountId) || {}), loading: true });
  try {
    const res = await api(`/api/cloud-accounts/${route}?id=${encodeURIComponent(accountId)}`);
    cache.set(accountId, { data: res, fetchedAt: Date.now(), loading: false });
  } catch (e) {
    cache.set(accountId, { data: null, error: String(e), fetchedAt: Date.now(), loading: false });
  }
  readingLanded();
}
export function fetchApiCosts(accountId, { force = false } = {}) {
  return readKeyReport(apiCostsCache, accountId, "api-costs", force);
}
export function fetchOpenRouterLimits(accountId, { force = false } = {}) {
  return readKeyReport(openrouterLimitsCache, accountId, "openrouter-limits", force);
}
export function fetchDeepseekBalance(accountId, { force = false } = {}) {
  return readKeyReport(deepseekBalanceCache, accountId, "deepseek-balance", force);
}
// QwenCloud's cabinet: the plan's credits as the provider's own pages state them — never the caravan's token counts,
// which know nothing of the plan's credits. The session they are read with is the owner's browser sign-in (cloud.js).
export const cabinetCreditsCache = new Map();
export function fetchCabinetCredits(accountId, { force = false } = {}) {
  return readKeyReport(cabinetCreditsCache, accountId, "cabinet-credits", force);
}
// Local spend-meter: $ spent through the proxy (our token counts × pricing). One fetch
// returns every account; cached briefly.
export let proxySpendData = null, proxySpendFetchedAt = 0, proxySpendLoading = false;
export async function fetchProxySpend() {
  if (proxySpendLoading) return;
  if (proxySpendData && Date.now() - proxySpendFetchedAt < 30000) return;  // 30s TTL
  proxySpendLoading = true;
  try {
    const res = await api("/api/cloud-accounts/proxy-spend");
    proxySpendData = res.spend || {};
  } catch { proxySpendData = proxySpendData || {}; }
  proxySpendFetchedAt = Date.now();
  proxySpendLoading = false;
  readingLanded();
}
// The meter read again now, whatever its age: an account's credit was just typed, and a reading made before it counts nothing
// from it (credit-left.js takes no figure from a reading made for another one).
// A read already under way started before the figure was typed, so it is waited out (a few seconds at most) and the meter read after it.
export async function refreshProxySpend() {
  for (let waited = 0; proxySpendLoading && waited < 50; waited += 1) await new Promise((resolve) => setTimeout(resolve, 100));
  proxySpendFetchedAt = 0;
  return fetchProxySpend();
}
// Data-plane cloud failures (routed traffic that came back 4xx/5xx or died),
// aggregated per account over 24h — the runtime twin of the API-issues panel.
export let upstreamErrData = null, upstreamErrFetchedAt = 0, upstreamErrLoading = false;
export async function fetchUpstreamErrors() {
  if (upstreamErrLoading) return;
  if (upstreamErrData && Date.now() - upstreamErrFetchedAt < 60000) return;  // 60s TTL
  upstreamErrLoading = true;
  try {
    const res = await api("/api/cloud-upstream-errors");
    upstreamErrData = res.byAccount || {};
  } catch { upstreamErrData = upstreamErrData || {}; }
  upstreamErrFetchedAt = Date.now();
  upstreamErrLoading = false;
  readingLanded();
}
// The 24h block is compact and unfolds on click (the owner, issue #9, 2026-11-12: "эти вот блоки с ошибками - сделать
// разворачиваемыми, компактными. Можно помечать желтым если были ошибки. Чтобы я разворачивал и смотрел. если ошибок
// нет - то пусть как сейчас зеленые"): one short line by default, the list under it once unfolded. Which accounts are
// unfolded lives in ui.upstreamErrorsOpen, so a redraw of the card keeps what the person opened.
export function toggleUpstreamErrors(accountId) {
  if (ui.upstreamErrorsOpen.has(accountId)) ui.upstreamErrorsOpen.delete(accountId);
  else ui.upstreamErrorsOpen.add(accountId);
  return ui.upstreamErrorsOpen.has(accountId);
}
// The red plan-limit banner is compact by default and unfolds on click (issue #24, the owner: "это бы красное сообещние
// сделать бы разворачиваемым, а не как сейчас такое большое"): one short line, the keeps and the provider's own words under
// it once unfolded. Which accounts are unfolded lives in ui.subBannerOpen, so a redraw of the card keeps what was opened.
export function toggleSubBanner(accountId) {
  if (ui.subBannerOpen.has(accountId)) ui.subBannerOpen.delete(accountId);
  else ui.subBannerOpen.add(accountId);
  return ui.subBannerOpen.has(accountId);
}
export function upstreamErrorsHtml(accountId) {
  const rows = (upstreamErrData || {})[accountId] || [];
  if (!rows.length) return "";
  const hhmm = (ts) => Dating.of(lang).time(ts);
  // Every row on this card is over as often as not, so it has to say WHEN and
  // WHETHER, not just how many. A single stamp next to a 24h count read as
  // "25 failures at 15:34" when it was 25 spread across two and a half hours.
  const recovered = rows.every((r) => (r.okSince || 0) > 0);
  const total = rows.reduce((n, r) => n + (Number(r.count) || 0), 0);
  const open = ui.upstreamErrorsOpen.has(accountId);
  const items = rows.map((r) => {
    const when = r.lastAt
      ? (r.firstAt && r.lastAt - r.firstAt > 90 ? `${hhmm(r.firstAt)}–${hhmm(r.lastAt)}` : hhmm(r.lastAt))
      : "";
    const reason = (r.error || r.kind || "").slice(0, 60);
    return `<div class="cloud-api-issue${(r.okSince || 0) > 0 ? " is-resolved" : ""}">
      <span class="cloud-api-issue-name">${escapeHtml(r.model)}</span>
      <span class="cloud-api-issue-state">${escapeHtml(r.code)} ×${escapeHtml(String(r.count))}</span>
      <span class="cloud-api-issue-err" title="${escapeHtml(r.error || r.kind || "")}">${escapeHtml(reason)}${when ? ` · ${escapeHtml(when)}` : ""}</span>
    </div>`;
  }).join("");
  const okRow = recovered && rows[0]?.okSince
    ? `<div class="cloud-api-issue is-resolved-note">${CaravanIcon.html("done")} ${escapeHtml(t("cloudUpstreamRecovered", { n: rows[0].okSince }))}</div>`
    : "";
  // The line says how many failures the 24h hold; yellow while any is still unrecovered, green with a ✓ once all are
  // (issue #9). The list stands under it only while unfolded — the button's aria-expanded says which it is.
  const head = `${recovered ? CaravanIcon.html("done") : CaravanIcon.html("warn")} ${escapeHtml(t("cloudUpstreamErrorsTitle"))}: ${total}${recovered ? ` · ${escapeHtml(t("cloudUpstreamRecoveredShort"))}` : ""}`;
  return `<div class="cloud-api-issues upstream${recovered ? " all-resolved" : ""}">`
    + `<button class="cloud-api-issues-title" type="button" data-upstream-fold="${escapeHtml(accountId)}" aria-expanded="${open}"><span class="cloud-api-issues-caret">${open ? CaravanIcon.html("down") : CaravanIcon.html("right")}</span>${head}</button>`
    + (open ? items + okRow : "")
    + `</div>`;
}

// ── The proxy's own measure of a cloud model's speed (issue #30, the owner: «хотел получать реальную скорость
// получения токенов, к примеру от qwen4 или openai») ──
// One fetch answers every model: the median tok/s and time to first token over the window, from the proxy's
// completed-request history (token_history.rs, group=model). Cached briefly like the spend and the error readings;
// the card's own render cycle asks for it — no timer of its own per model.
export const MODEL_SPEED_WINDOW_H = 24;
export let modelSpeedData = null, modelSpeedFetchedAt = 0, modelSpeedLoading = false;
export async function fetchModelSpeeds() {
  if (modelSpeedLoading) return;
  if (modelSpeedData && Date.now() - modelSpeedFetchedAt < 60000) return;  // 60s TTL
  modelSpeedLoading = true;
  try {
    const res = await api(`/api/token-history?group=model&range=${MODEL_SPEED_WINDOW_H}h`);
    modelSpeedData = res.models || [];
  } catch { modelSpeedData = modelSpeedData || []; }
  modelSpeedFetchedAt = Date.now();
  modelSpeedLoading = false;
  readingLanded();
}

/** One model's measured speed, or null: the proxy measured none for it, or nothing was read yet. Absence is
 *  named — a model nobody measured says nothing, never "0 tok/s", which would read as a model that answers
 *  nothing (patterns, absence drawn as a fact). */
export function modelSpeedOf(model) {
  const key = String(model || "");
  return (modelSpeedData || []).find((m) => m.model === key && Number(m.evalTps) > 0) || null;
}

/** The quiet line under a cloud model: «≈42.5 tok/s · first token 380 ms» — the proxy's own measure, the median
 *  over the window. No measure yet — no line. The first token is said only when it was measured: a model whose
 *  rows state no first byte keeps its speed and says nothing of a time it does not have. */
export function modelSpeedHtml(model) {
  const m = modelSpeedOf(model);
  if (!m) return "";
  const tps = Number(m.evalTps).toFixed(1);
  const ttft = Number(m.ttftMs) > 0 ? t("cloudSpeedTtft", { ms: String(Math.round(Number(m.ttftMs))) }) : "";
  const line = ttft ? `${t("cloudSpeedTps", { tps })} · ${ttft}` : t("cloudSpeedTps", { tps });
  const title = t("cloudSpeedTitle", { hours: String(MODEL_SPEED_WINDOW_H), n: String(Number(m.requests) || 0) });
  return `<span class="cloud-model-speed" data-t="cloud-model-speed" title="${escapeHtml(title)}">${escapeHtml(line)}</span>`;
}

// A count said short and the same in every language: 359627986 → "360M".
export function compactCount(n) {
  const v = Number(n) || 0;
  const [div, unit] = v >= 1e9 ? [1e9, "B"] : v >= 1e6 ? [1e6, "M"] : v >= 1e3 ? [1e3, "K"] : [1, ""];
  if (!unit) return String(Math.round(v));
  const short = v / div;
  return `${short >= 100 ? Math.round(short) : Number(short.toFixed(1))}${unit}`;
}

// What the proxy's traffic to this account would cost at API prices over the
// window — one line, the models behind it on a click. It stood as a block of
// rows under a bare "$698.73" (2026-09-27, the operator: "it confuses"); for a
// subscription the figure is not a bill, and the line says whose price it is.
// "30 days via the caravan": one line, the account's total. Each step's model
// has its share in the step's head (cloud.js, cloudStepSpend). On a
// subscription the line says whose price it is: the subscription covers it.
// The sum is Money's (money.js): cents below a hundred dollars, and "<$0.01" for what cents cannot show — the line said "≈ $0" for $0.07 until 1.3.585.
export function spendCost(s) { return Money.dollars(s?.total); }

// What a spend line says of the cost (issue #79): the sum at API prices — and the models the price table has no price for,
// named, never added in as $0. A month that went only to such a model (QwenCloud's qwen4-max-preview, 1.9B tokens) said
// "≈ $0 at API prices". The controller says how many requests of each model had no price (`byModel[].unpriced`); an
// answer that names no model says how many requests.
export class SpendCost {
  // The models with requests that had no price, as the controller names them.
  static unpricedModels(s) {
    return (s?.byModel || []).filter((m) => Number(m?.unpriced) > 0).map((m) => String(m.model || "?"));
  }

  // `{ text, state, title }`: state "priced" — every request had its price; "partly" — the sum leaves some out; "unknown" — none had one.
  static of(s) {
    const unpriced = Number(s?.unpriced) || 0;
    if (unpriced <= 0) return { text: t("spendAtApiPrices", { cost: spendCost(s) }), state: "priced", title: "" };
    const named = SpendCost.unpricedModels(s);
    const models = named.length ? named.join(", ") : t("spendUnpricedReq", { n: compactCount(unpriced) });
    const title = t("spendNoPriceTitle", { n: String(unpriced) });
    if (unpriced >= (Number(s?.requests) || 0)) return { text: t("spendPriceUnknown", { models }), state: "unknown", title };
    return { text: t("spendWithoutPrice", { cost: spendCost(s), models }), state: "partly", title };
  }
}

export function proxySpendHtml(accountId, { subscription = false, zero = false } = {}) {
  const s = (proxySpendData || {})[accountId];
  // `zero`: a place where the line is all there is (Routing's account details) says a month
  // without traffic as such once the spend is read — nothing there would read as "not known".
  if (zero && proxySpendData && (!s || (!s.total && !s.requests))) {
    return `<div class="sub-usage-panel spend-panel"><div class="spend-line">`
      + `<span class="spend-line-what">${CaravanIcon.html("spending")} ${escapeHtml(t("spendWindow", { days: String(s?.windowDays || 30) }))}</span>`
      + `<span class="spend-line-count">${escapeHtml(t("spendReqTok", { req: "0", tok: "0" }))}</span></div></div>`;
  }
  if (!s || (!s.total && !s.requests)) return "";
  const tokens = (Number(s.promptTokens) || 0) + (Number(s.completionTokens) || 0);
  const cost = SpendCost.of(s);
  const title = [t("spendEstimateTitle"), subscription ? t("spendSubscriptionNote") : "", cost.title].filter(Boolean).join(" ");
  return `<div class="sub-usage-panel spend-panel"><div class="spend-line" title="${escapeHtml(title)}">`
    + `<span class="spend-line-what">${CaravanIcon.html("spending")} ${escapeHtml(t("spendWindow", { days: String(s.windowDays || 30) }))}</span>`
    + `<span class="spend-line-count">${escapeHtml(t("spendReqTok", { req: compactCount(s.requests), tok: compactCount(tokens) }))}</span>`
    + `<strong class="spend-line-cost${cost.state === "priced" ? "" : " unpriced"}" data-t="spend-cost" data-t-state="${cost.state}">${escapeHtml(cost.text)}</strong>`
    + `</div></div>`;
}

// The account's 30-day spend record, or null — what the models' rows read.
export function proxySpendOf(accountId) {
  return (proxySpendData || {})[accountId] || null;
}
// ── Usage & spend statistics modal (cloud $ spent + local tokens × manual rate) ──
export let usageStatsData = null, usageStatsLoading = false;
export let usageStatsApiPriceEdit = {};   // model -> {inputPer1M, outputPer1M} while editing
export async function fetchUsageStats() {
  usageStatsLoading = true;
  renderTopology();
  try {
    usageStatsData = await api(`/api/usage-stats?days=${ui.usageStatsDays}`);
  } catch { usageStatsData = usageStatsData || { ok: false }; }
  usageStatsLoading = false;
  ui.usageStatsRateEdit = null;  // adopt freshly returned rate
  usageStatsApiPriceEdit = {};
  renderTopology();
}
export function openUsageStatsModal() {
  ui.usageStatsModalOpen = true;
  usageStatsData = null;
  ui.usageStatsScope = "overview";
  ui.usageStatsExpanded = "";
  usageStatsApiPriceEdit = {};
  renderTopology();
  fetchUsageStats();
}
export async function saveApiPrice(model) {
  const e = usageStatsApiPriceEdit[model] || {};
  try {
    await api("/api/api-pricing", {
      method: "POST",
      body: JSON.stringify({
        model,
        inputPer1M: Number(e.inputPer1M) || 0,
        outputPer1M: Number(e.outputPer1M) || 0,
      }),
    });
  } catch {}
  delete usageStatsApiPriceEdit[model];
  await fetchUsageStats();
}
export async function saveLocalPricing() {
  const r = ui.usageStatsRateEdit || (usageStatsData && usageStatsData.rate) || {};
  try {
    await api("/api/local-pricing", {
      method: "POST",
      body: JSON.stringify({
        inputPer1M: Number(r.inputPer1M) || 0,
        outputPer1M: Number(r.outputPer1M) || 0,
      }),
    });
  } catch {}
  await fetchUsageStats();
}
// Compact money formatter: more precision for sub-dollar amounts.
export function usMoney(v) {
  const n = Number(v) || 0;
  return n > 0 && n < 1 ? n.toFixed(3) : n.toFixed(2);
}
export function usTok(n) { return Counting.of(lang).figure(Number(n) || 0); }
// Expandable per-model table. kind: "cloud" → $ cost; "local" → would-cost.
export function usageStatsModelTable(rows, kind) {
  if (!rows || !rows.length) return `<div class="us-empty muted">${t("usageStatsNoData")}</div>`;
  return `<div class="us-table">` + rows.map((m) => {
    const key = `${kind}:${m.model}`;
    const open = ui.usageStatsExpanded === key;
    const tok = (m.promptTokens || 0) + (m.completionTokens || 0);
    const right = kind === "cloud" ? `$${usMoney(m.cost)}` : `$${usMoney(m.wouldCost)}`;
    const perReq = m.requests ? Math.round(tok / m.requests) : 0;
    // For cloud models, the expanded row lets you set the API $/1M price (override or
    // fill in a missing one — e.g. subscription-only slugs) so the estimate is meaningful.
    let priceEditor = "";
    if (open && kind === "cloud") {
      const e = usageStatsApiPriceEdit[m.model] || {};
      const pin = e.inputPer1M ?? (Number(m.priceIn) || 0);
      const pout = e.outputPer1M ?? (Number(m.priceOut) || 0);
      const hint = m.hasPrice ? "" : `<span class="us-price-hint">${t("usageStatsNoPublicPrice")}</span>`;
      priceEditor = `<div class="us-row-price" data-us-price-row>
          <span class="muted">${t("usageStatsApiPrice")}</span>
          <label>$<input type="number" min="0" step="0.01" value="${pin}" data-us-apiprice="inputPer1M" data-us-apiprice-model="${escapeHtml(m.model)}"> /1M ${t("usageStatsIn")}</label>
          <label>$<input type="number" min="0" step="0.01" value="${pout}" data-us-apiprice="outputPer1M" data-us-apiprice-model="${escapeHtml(m.model)}"> /1M ${t("usageStatsOut")}</label>
          <button class="icon-action compact" type="button" data-us-apiprice-save="${escapeHtml(m.model)}">${t("usageStatsRateSave")}</button>
          ${hint}
        </div>`;
    }
    const detail = open ? `<div class="us-row-detail">
        <span><b>${usTok(m.promptTokens)}</b> ${t("usageStatsIn")}</span>
        <span><b>${usTok(m.completionTokens)}</b> ${t("usageStatsOut")}</span>
        <span><b>${usTok(m.requests)}</b> req</span>
        <span><b>${usTok(perReq)}</b> tok/req</span>
      </div>${priceEditor}` : "";
    return `<div class="us-row${open ? " open" : ""}" data-usage-stats-model="${escapeHtml(key)}" role="button" tabindex="0">
        <span class="us-row-caret">${open ? CaravanIcon.html("down") : CaravanIcon.html("right")}</span>
        <span class="us-row-name" title="${escapeHtml(m.model)}">${escapeHtml(m.model)}</span>
        <span class="us-row-tok muted">${usTok(tok)} tok</span>
        <span class="us-row-val">${right}</span>
      </div>${detail}`;
  }).join("") + `</div>`;
}
export function usageStatsScopeChips(s) {
  const accts = Object.values((s.cloud && s.cloud.byAccount) || {});
  const chips = [["overview", t("usageStatsScopeOverview"), "statistics"]];
  accts.forEach((a) => chips.push([a.id, a.name || a.id, "cloud"]));
  chips.push(["local", t("usageStatsScopeLocal"), "local"]);
  return `<div class="usage-stats-scopes">` + chips.map(([k, label, icon]) =>
    `<button class="usage-stats-scope${ui.usageStatsScope === k ? " active" : ""}" type="button" data-usage-stats-scope="${escapeHtml(k)}">${CaravanIcon.html(icon)} ${escapeHtml(label)}</button>`
  ).join("") + `</div>`;
}
export function usageStatsOverview(s) {
  const c = s.cloud || {}, l = s.local || {};
  const cloudTok = (c.promptTokens || 0) + (c.completionTokens || 0);
  const localTok = (l.promptTokens || 0) + (l.completionTokens || 0);
  const cloudMini = (c.byModel || []).slice(0, 3).map((m) =>
    `<div class="us-mini-row"><span>${escapeHtml(m.model)}</span><span>$${usMoney(m.cost)}</span></div>`).join("")
    || `<div class="us-mini-row muted"><span>${t("usageStatsNoData")}</span></div>`;
  const localMini = (l.byModel || []).slice(0, 3).map((m) =>
    `<div class="us-mini-row"><span>${escapeHtml(m.model)}</span><span>${usTok((m.promptTokens || 0) + (m.completionTokens || 0))} tok</span></div>`).join("")
    || `<div class="us-mini-row muted"><span>${t("usageStatsNoData")}</span></div>`;
  return `<div class="us-overview">
    <div class="us-card us-card-cloud">
      <div class="us-card-label">${t("usageStatsCloudHead")}</div>
      <div class="us-bignum">$${usMoney(c.total)}</div>
      <div class="us-card-sub muted">${usTok(c.requests)} req · ${usTok(cloudTok)} tok</div>
      <div class="us-mini">${cloudMini}</div>
    </div>
    <div class="us-card us-card-local">
      <div class="us-card-label">${t("usageStatsLocalHead")}</div>
      <div class="us-bignum">${usTok(localTok)} <span class="us-bignum-unit">tok</span></div>
      <div class="us-card-sub muted">≈ $${usMoney(l.wouldCost)} ${t("usageStatsInCloud")} · ${usTok(l.requests)} req</div>
      <div class="us-mini">${localMini}</div>
    </div>
  </div>`;
}
export function usageStatsAccountDetail(s, acctId) {
  const a = ((s.cloud && s.cloud.byAccount) || {})[acctId];
  if (!a) return usageStatsOverview(s);
  const tok = (a.promptTokens || 0) + (a.completionTokens || 0);
  // Subscriptions (ChatGPT Plus) are flat-rate — the $ figure is a hypothetical
  // "what it would cost at API prices", not actual billing. Label it as such.
  const bignum = a.subscription ? `≈ $${usMoney(a.total)}` : `$${usMoney(a.total)}`;
  const tag = a.subscription
    ? `<div class="us-detail-tag">${t("usageStatsSubscriptionNote")}</div>` : "";
  return `<div class="us-detail">
    <div class="us-detail-head">
      <div class="us-detail-title">${CaravanIcon.html("cloud")} ${escapeHtml(a.name || a.id)}</div>
      <div class="us-bignum">${bignum}</div>
    </div>
    ${tag}
    <div class="us-detail-sub muted">${usTok(a.requests)} req · ${usTok(tok)} tok (${usTok(a.promptTokens)} ${t("usageStatsIn")} / ${usTok(a.completionTokens)} ${t("usageStatsOut")})</div>
    ${usageStatsModelTable(a.byModel, "cloud")}
  </div>`;
}
export function usageStatsLocalDetail(s) {
  const l = s.local || {};
  const tok = (l.promptTokens || 0) + (l.completionTokens || 0);
  const rate = ui.usageStatsRateEdit || s.rate || {};
  return `<div class="us-detail">
    <div class="us-detail-head">
      <div class="us-detail-title">${CaravanIcon.html("local")} ${t("usageStatsLocalHead")}</div>
      <div class="us-bignum">${usTok(tok)} <span class="us-bignum-unit">tok</span></div>
    </div>
    <div class="us-detail-sub muted">${usTok(l.requests)} req · ${t("usageStatsWouldCost")}: <b>$${usMoney(l.wouldCost)}</b></div>
    <div class="usage-stats-rate">
      <span class="muted">${t("usageStatsRateLabel")}</span>
      <label>$<input type="number" min="0" step="0.01" value="${Number(rate.inputPer1M) || 0}" data-usage-stats-rate="inputPer1M"> /1M in</label>
      <label>$<input type="number" min="0" step="0.01" value="${Number(rate.outputPer1M) || 0}" data-usage-stats-rate="outputPer1M"> /1M out</label>
      <button class="icon-action compact" type="button" data-usage-stats-rate-save>${t("usageStatsRateSave")}</button>
    </div>
    ${usageStatsModelTable(l.byModel, "local")}
  </div>`;
}
export function renderUsageStatsModal() {
  if (!ui.usageStatsModalOpen) return "";
  const periods = [[1, "day"], [7, "week"], [30, "month"]];
  const periodBtns = periods.map(([d, key]) =>
    `<button class="usage-stats-period${ui.usageStatsDays === d ? " active" : ""}" type="button" data-usage-stats-days="${d}">${t("usageStatsPeriod_" + key)}</button>`
  ).join("");
  const s = usageStatsData;
  let chipsHtml = "", bodyHtml;
  if (usageStatsLoading && !s) {
    bodyHtml = `<div class="us-empty muted">${t("usageStatsLoading")}</div>`;
  } else if (!s || !s.ok) {
    bodyHtml = `<div class="us-empty muted">${escapeHtml((s && s.error) || t("usageStatsUnavailable"))}</div>`;
  } else {
    chipsHtml = usageStatsScopeChips(s);
    const accounts = (s.cloud && s.cloud.byAccount) || {};
    if (ui.usageStatsScope === "overview") bodyHtml = usageStatsOverview(s);
    else if (ui.usageStatsScope === "local") bodyHtml = usageStatsLocalDetail(s);
    else if (accounts[ui.usageStatsScope]) bodyHtml = usageStatsAccountDetail(s, ui.usageStatsScope);
    else bodyHtml = usageStatsOverview(s);  // stale scope → fall back
  }
  return `
    <div class="topology-policy-overlay" data-usage-stats-overlay>
      <div class="topology-policy-modal usage-stats-modal" role="dialog" aria-modal="true" aria-label="${t("usageStatsTitle")}">
        <div class="topology-card-head">
          <strong>${CaravanIcon.html("statistics")} ${t("usageStatsTitle")}</strong>
          <button class="icon-action compact" type="button" data-usage-stats-close aria-label="Close" title="Close">${CaravanIcon.html("close")}</button>
        </div>
        <div class="usage-stats-periods">${periodBtns}</div>
        ${chipsHtml}
        <div class="usage-stats-body">${bodyHtml}</div>
      </div>
    </div>
  `;
}
export function apiCostsHtml(accountId) {
  const c = apiCostsCache.get(accountId);
  const refresh = `<button class="sub-usage-refresh icon-action compact${c?.loading ? " spinning" : ""}" type="button" data-api-costs-refresh="${escapeHtml(accountId)}" title="${escapeHtml(t("usTitleRefreshSpend"))}" ${c?.loading ? "disabled" : ""}>${CaravanIcon.html("refresh")}</button>`;
  if (!c || c.loading) return `<div class="sub-usage-panel"><div class="sub-usage-head">${refresh}</div><div class="sub-usage-row"><span class="muted">${t("usLoadingSpend")}</span></div></div>`;
  const d = c.data;
  if (!d || !d.ok) return `<div class="sub-usage-panel"><div class="sub-usage-head">${refresh}</div><div class="sub-usage-row"><span class="muted">spend: ${escapeHtml(d?.error || c.error || "unavailable")}</span></div></div>`;
  return `<div class="sub-usage-panel"><div class="sub-usage-head">${refresh}</div><div class="sub-usage-credits"><span>Spent · last ${d.windowDays}d</span><strong>$${Number(d.total || 0).toFixed(2)}</strong></div></div>`;
}

export function openRouterLimitsHtml(accountId) {
  const c = openrouterLimitsCache.get(accountId);
  const isLoading = c?.loading;
  const refreshBtn = `<button class="sub-usage-refresh icon-action compact${isLoading ? " spinning" : ""}" type="button" data-or-limits-refresh="${escapeHtml(accountId)}" title="${escapeHtml(t("usTitleRefreshLimits"))}" ${isLoading ? "disabled" : ""}>${CaravanIcon.html("refresh")}</button>`;
  if (!c || (c.loading && !c.data)) return `<div class="sub-usage-panel"><div class="sub-usage-head">${refreshBtn}</div><div class="sub-usage-row"><span class="muted">${t("usLoadingLimits")}</span></div></div>`;
  const d = c.data;
  if (!d?.ok) {
    const isAuth = d?.authError;
    const errHtml = isAuth
      ? `<span class="or-key-invalid">${CaravanIcon.html("warn")} key invalid</span>`
      : `<span class="muted">${escapeHtml(d?.error || c.error || "unavailable")}</span>`;
    return `<div class="sub-usage-panel"><div class="sub-usage-head">${refreshBtn}</div><div class="sub-usage-row">${errHtml}</div></div>`;
  }
  let rows = "";
  if (d.limit != null) {
    const used = d.usage || 0;
    const remainPct = Math.max(0, Math.min(100, Math.round((1 - used / d.limit) * 100)));
    const color = remainPct > 50 ? "#22c55e" : remainPct > 15 ? "#f59e0b" : "#ef4444";
    rows += `<div class="sub-usage-row">
      <div class="sub-usage-meta"><span class="sub-usage-label">Daily tokens</span><span class="sub-usage-pct" style="color:${color}">${remainPct}% left</span></div>
      <div class="sub-usage-bar"><i style="width:${remainPct}%;background:${color}"></i></div>
      <span class="sub-usage-resets">${Counting.of(lang).figure(used || 0)} / ${Counting.of(lang).figure(d.limit)} used</span>
    </div>`;
  } else if (d.usage != null) {
    rows += `<div class="sub-usage-row"><div class="sub-usage-meta"><span class="sub-usage-label">Used today</span><span class="sub-usage-pct">${Counting.of(lang).figure(d.usage)} tok</span></div></div>`;
  }
  if (d.rateLimit?.requests && d.rateLimit?.interval) {
    rows += `<div class="sub-usage-row"><span class="muted">${d.rateLimit.requests} req / ${d.rateLimit.interval}</span></div>`;
  }
  const tierBadge = d.isFreeTier ? `<span class="sub-usage-label" style="color:#4ade80;margin-left:4px">${t("usFreeTier")}</span>` : "";
  return `<div class="sub-usage-panel"><div class="sub-usage-head">${refreshBtn}${tierBadge}</div>${rows}</div>`;
}

// DeepSeek's word on its key: each currency's balance and what it is made of, as DeepSeek writes them. A balance it did not
// name is said to be not named, never drawn as zero; `available: false` is its own word that requests will fail.
export function deepseekBalanceHtml(accountId) {
  const c = deepseekBalanceCache.get(accountId);
  const isLoading = c?.loading;
  const refreshBtn = `<button class="sub-usage-refresh icon-action compact${isLoading ? " spinning" : ""}" type="button" data-ds-balance-refresh="${escapeHtml(accountId)}" title="${escapeHtml(t("usTitleRefreshBalance"))}" ${isLoading ? "disabled" : ""}>${CaravanIcon.html("refresh")}</button>`;
  const panel = (rows) => `<div class="sub-usage-panel" data-t="cloud-deepseek-balance"><div class="sub-usage-head">${refreshBtn}</div>${rows}</div>`;
  const row = (html) => `<div class="sub-usage-row">${html}</div>`;
  if (!c || (c.loading && !c.data)) return panel(row(`<span class="muted">${escapeHtml(t("usLoadingBalance"))}</span>`));
  const d = c.data;
  if (!d?.ok) {
    return panel(row(d?.authError ? `<span class="or-key-invalid">${CaravanIcon.html("warn")} key invalid</span>` : `<span class="muted">${escapeHtml(d?.error || c.error || "unavailable")}</span>`));
  }
  const balances = (d.balances || []).map((b) => row(`<div class="sub-usage-meta"><span class="sub-usage-label">${escapeHtml(t("usDeepseekBalance"))}</span>`
    + `<span class="sub-usage-pct">${escapeHtml(`${b.total} ${b.currency}`.trim())}</span></div>`
    + `<span class="sub-usage-resets">${escapeHtml(t("usDeepseekParts", { granted: b.granted, toppedUp: b.toppedUp }))}</span>`)).join("");
  const empty = d.available === false ? row(`<span class="or-key-invalid">${CaravanIcon.html("warn")} ${escapeHtml(t("usDeepseekEmpty"))}</span>`) : "";
  return panel((balances || row(`<span class="muted">${escapeHtml(t("usDeepseekUnknown"))}</span>`)) + empty);
}

export async function fetchSubscriptionUsage(accountId, { force = false } = {}) {
  if (!_shouldFetch(subscriptionUsageCache, accountId, force)) return;
  const cached = subscriptionUsageCache.get(accountId);
  subscriptionUsageCache.set(accountId, { data: cached?.data || null, fetchedAt: cached?.fetchedAt || 0, loading: true });
  try {
    const res = await api(`/api/cloud-accounts/subscription-usage?id=${encodeURIComponent(accountId)}`);
    subscriptionUsageCache.set(accountId, { data: res, fetchedAt: Date.now(), loading: false });
  } catch (e) {
    subscriptionUsageCache.set(accountId, { data: null, fetchedAt: Date.now(), loading: false, error: String(e) });
  }
  readingLanded();
}

/** What a reading says while it has no limits to show — the first read under way (a line: nothing at all read as "no
 *  limits", the operator, 2026-10-11) or a failed one (said, with the retry coming: a failed read is not "no subscription",
 *  and a bar that vanished with no clue why stayed gone). A reading with limits: null, for the caller to draw them. A read
 *  that is neither under way nor failed, and has nothing: "" — nothing read, nothing to say. */
function readingNote(cached) {
  if (cached.loading && !cached.data?.ok) {
    return `<div class="sub-usage-panel sub-usage-loading" aria-busy="true" data-t="sub-usage-loading">`
      + `<div class="sub-usage-row"><span class="muted"><i class="sub-usage-spinner" aria-hidden="true"></i>${escapeHtml(t("usLoadingLimits"))}</span></div></div>`;
  }
  if (cached.data?.ok) return null;
  if (!cached.error) return "";
  return `<div class="sub-usage-panel sub-usage-failed" title="${escapeHtml(cached.error)}">`
    + `<div class="sub-usage-row"><span class="muted">${CaravanIcon.html("warn")} ${escapeHtml(t("subUsageUnavailable"))}</span></div></div>`;
}

function creditsLineHtml(credits) {
  return credits != null ? `<div class="sub-usage-credits"><span>${t("usCredits")}</span><strong>${credits}</strong></div>` : "";
}

/** The panel's opening tag. A read again keeps the bars as last read — the card does not collapse under the pointer — and
 *  marks them as being read: a light runs along them until the answer lands. */
function panelOpen(cached, more = "") {
  return cached.loading
    ? `class="sub-usage-panel${more} refreshing" aria-busy="true" title="${escapeHtml(t("usLoadingLimits"))}"` : `class="sub-usage-panel${more}"`;
}

// `dated`: false where the card's own status already says until when OpenAI refuses (the main board's account row, issue #80):
// the banner over the bars then says who refuses and folds out what carries requests, and does not say the moment again.
export function subscriptionUsageHtml(accountId, { refresh = true, step = null, dated = true } = {}) {
  const cached = subscriptionUsageCache.get(accountId);
  if (!cached) return "";
  const note = readingNote(cached);
  if (note !== null) return note;
  const { limits = [], credits } = cached.data;
  if (!limits.length && credits == null) return "";
  const rows = limits.map((lim) => subscriptionLimitRowHtml(accountId, lim, step)).join("");
  // What the two handles mean, once under the bars that carry them.
  const legend = step?.switchMax && limits.some((l) => Number(l.windowSeconds) > 0)
    ? `<div class="sub-usage-legend" data-t="pool-levels-legend">${levelsLegendHtml()}</div>` : "";
  // A card that keeps the refresh button elsewhere (a pool rung puts it in its head) asks for none here.
  const head = refresh ? `<div class="sub-usage-head">${subscriptionRefreshHtml(accountId)}</div>` : "";
  return `<div ${panelOpen(cached)}>${subscriptionBannerHtml(cached.data, step, accountId, { dated })}${head}${rows}${legend}${creditsLineHtml(credits)}</div>`;
}

// Whether a subscription's requests can go now, as its last reading says (issue #80): OpenAI's own verdict (`limitReached`)
// and the moment it lifts — the reset of the first window its counter has spent, a reserve allowance aside. One answer for
// the account's status and for the banner over its bars: the status said "Connected" under a red "refuses requests (429)
// until 17 Nov". Nothing read yet is its own answer (`known: false`), not "can go".
export class SubscriptionVerdict {
  static reserve(lim) {
    return /reserve|base-model/i.test(String(lim?.name || ""));
  }

  // The windows the counter has spent, a reserve allowance aside: a window that says no share is not spent.
  static spent(limits) {
    return (limits || []).filter((l) => Number(l.remainingPct ?? 100) <= 0 && !SubscriptionVerdict.reserve(l));
  }

  static of(data) {
    if (!data?.ok) return { known: false, refused: false, until: "" };
    if (!data.limitReached) return { known: true, refused: false, until: "" };
    return { known: true, refused: true, until: SubscriptionVerdict.spent(data.limits)[0]?.resetsAt || "" };
  }
}

// The verdict of an account's last reading, as the cache holds it.
export function subscriptionVerdict(accountId) {
  return SubscriptionVerdict.of(subscriptionUsageCache.get(accountId)?.data);
}

/** The same limits drawn small, for a card with no room for tall bars — Routing's account card (the owner, 2026-10-14: the
 *  Models column was to be as designed): each window one line, "5H ▬▬▬▬ 49%", two to a row. A red tick on a bar is where
 *  a model of the card stops: `stops` is the levels by the window's length in seconds (`{"18000": [10, 20]}`), each once;
 *  a window the reading does not name by length gets none, as no handle in subscriptionLimitRowHtml (a level on an
 *  unnamed one would be a setting that does nothing). The windows' reset times are in each meter's hover, and under the
 *  bars of the strip below. The provider's banner and the credits stand as on the tall panel.
 *
 *  Another reading's cache draws through the same meters: the QwenCloud cabinet's credits (`cache`, `head` for its own ↻,
 *  `banner: false` — the banner above is OpenAI's own word, `single` — its figures need the whole width). */
export function subscriptionMetersHtml(accountId, { stops = {}, cache = subscriptionUsageCache, head = "", banner = true, single = false } = {}) {
  const cached = cache.get(accountId);
  if (!cached) return "";
  const note = readingNote(cached);
  if (note !== null) return note;
  const { limits = [], credits } = cached.data;
  if (!limits.length && credits == null) return "";
  const meters = limits.map((lim) => limitMeterHtml(lim, stops)).join("");
  const grid = meters ? `<div class="sub-meters${single || limits.length === 1 ? " single" : ""}" data-t="sub-meters">${meters}</div>` : "";
  const bannerHtml = banner ? subscriptionBannerHtml(cached.data, null, accountId) : "";
  return `<div ${panelOpen(cached, " sub-meters-panel")}>${bannerHtml}${head}${grid}${creditsLineHtml(credits)}</div>`;
}

/** One window as a meter: its label, its bar, what is left. What is left is the reading's `remainingPct`; a reading that
 *  does not say it draws a dash and an empty bar, never a 0% that reads as "nothing left". A reading that names both the
 *  credits left and their total (the QwenCloud cabinet's) says the figures in the percentage's place — the percentage
 *  stays in the hover — and the meter takes the credit-meter's wider words. */
function limitMeterHtml(lim, stops) {
  const share = limitShare(lim);
  const seconds = Number(lim.windowSeconds || 0);
  const ticks = (seconds > 0 ? stops?.[String(seconds)] || [] : []).map((level) => `<i class="sub-meter-stop" data-t="sub-meter-stop"`
    + ` style="left:${level}%" title="${escapeHtml(t("poolStopMark", { pct: String(level) }))}"></i>`).join("");
  const label = String(lim.label || "");
  const absolute = lim.remaining != null && lim.total != null && Number(lim.total) > 0;
  const figures = absolute ? `${Counting.of(lang).figure(Number(lim.remaining))} / ${Counting.of(lang).figure(Number(lim.total))}` : "";
  // The meter keeps its short number; its hover and its reader say the number is what is left (issue #81).
  const shareSaid = share.known ? t("usLimitLeft", { pct: String(share.pct) }) : "—";
  const said = [`${label} ${shareSaid}`, figures, lim.resetsAt ? formatSubUsageReset(lim.resetsAt) : ""].filter(Boolean).join(" · ");
  // A reader that does not see the bar hears the window and what is left of it; one with no number hears that it is not known.
  const aria = share.known ? ` role="meter" aria-label="${escapeHtml(said)}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${share.pct}"`
    : ` role="img" aria-label="${escapeHtml(`${label}: ${t("unknown")}`)}"`;
  const right = absolute ? escapeHtml(figures) : share.known ? `${share.pct}%` : "—";
  return `<div class="sub-meter${absolute ? " credit-meter" : ""}" data-t="sub-meter" data-t-id="${escapeHtml(label)}" data-t-state="${share.known ? "known" : "unknown"}" title="${escapeHtml(said)}"${aria}>`
    + `<span class="sub-meter-label">${escapeHtml(label)}</span>`
    + `<span class="sub-meter-bar">${share.known ? `<i class="sub-meter-fill" style="width:${share.pct}%;background:${limitTone(share.pct)}"></i>` : ""}${ticks}</span>`
    + `<span class="sub-meter-pct">${right}</span></div>`;
}

/** What is left of a window, as the reading says it: `{known, pct}` with the share clamped to 0..100; a reading with no
 *  number — not 0, which would say "nothing left" — is not known. */
function limitShare(lim) {
  const raw = lim?.remainingPct;
  const known = raw !== null && raw !== undefined && raw !== "" && Number.isFinite(Number(raw));
  return { known, pct: known ? Math.max(0, Math.min(100, Number(raw))) : 0 };
}

/** The colour of a share left: green above half, amber above 15%, red at and under it — the tall bars' and the meters', and a
 *  key account's credit left (credit-left.js). */
export function limitTone(pct) {
  return pct > 50 ? "#22c55e" : pct > 15 ? "#f59e0b" : "#ef4444";
}

/** The button that re-reads a reading, spinning while the read is under way. One button for every reading: `attr` names
 *  which one it is, `ready` says whether there is anything to re-read. It has its own function so that a card can put it
 *  where it wants: in the head of the limit panel by default, in the head of a pool rung. */
function usageRefreshButton(cached, ready, attr, titleKey) {
  if (!cached || !ready) return "";
  const isLoading = cached.loading;
  const title = escapeHtml(t(titleKey));
  return `<button class="sub-usage-refresh icon-action compact${isLoading ? " spinning" : ""}" type="button" ${attr} title="${title}" aria-label="${title}" ${isLoading ? "disabled" : ""}>${CaravanIcon.html("refresh")}</button>`;
}

/** The subscription's ↻. Nothing has been read — nothing to read again. */
export function subscriptionRefreshHtml(accountId) {
  const cached = subscriptionUsageCache.get(accountId);
  return usageRefreshButton(cached, !!cached?.data?.ok || !!cached?.error, `data-usage-refresh="${escapeHtml(accountId)}"`, "usTitleRereadLimits");
}

/** The cabinet's ↻. Any answer is worth re-reading — a sign-in asked for is read again once the owner has signed in. */
export function cabinetRefreshHtml(accountId) {
  const cached = cabinetCreditsCache.get(accountId);
  return usageRefreshButton(cached, !!cached?.data || !!cached?.error, `data-cabinet-refresh="${escapeHtml(accountId)}"`, "usTitleRereadCredits");
}

/** The plan's credits as the cabinet states them: the windows with what is left of each, or the sign-in the reading asks
 *  for. An expired session is said as such — the night discounts (qwenNightHtml) stand regardless, they need no session. */
export function cabinetCreditsHtml(accountId) {
  const cached = cabinetCreditsCache.get(accountId);
  if (!cached) return "";
  const head = `<div class="sub-usage-head">${cabinetRefreshHtml(accountId)}</div>`;
  const d = cached.data;
  if (d?.needLogin) {
    const words = t(d.sessionExpired ? "cabinetSessionExpired" : "cabinetNeedLogin");
    return `<div class="sub-usage-panel" data-t="cabinet-credits" data-t-state="${d.sessionExpired ? "expired" : "signed-out"}">${head}`
      + `<div class="sub-usage-row"><span class="muted">${escapeHtml(words)}</span></div></div>`;
  }
  if (d?.ok && !(d.limits || []).length) {
    return `<div class="sub-usage-panel" data-t="cabinet-credits" data-t-state="empty">${head}`
      + `<div class="sub-usage-row"><span class="muted">${escapeHtml(t("cabinetNoData"))}</span></div></div>`;
  }
  return subscriptionMetersHtml(accountId, { cache: cabinetCreditsCache, head, banner: false, single: true });
}

// ── The QwenCloud night discounts: which models cost less at night, by how much each, and when ──

// The listing is public — it needs no session, so the discounts outlive an expired sign-in. The controller caches it six
// hours and serves the last reading marked stale when the provider cannot be reached; the browser asks at most once a
// minute (a failed ask waits the same minute — a down controller must not get a request per repaint) and draws the
// countdowns itself from the windows, on the browser's own clock.
export let qwenNightData = null, qwenNightFetchedAt = 0, qwenNightLoading = false;
export async function fetchQwenNight() {
  if (qwenNightLoading) return;
  if (qwenNightFetchedAt && Date.now() - qwenNightFetchedAt < 60000) return;
  qwenNightLoading = true;
  try {
    qwenNightData = await api("/api/cloud-accounts/qwen-night");
  } catch { qwenNightData = qwenNightData || null; }
  qwenNightFetchedAt = Date.now();
  qwenNightLoading = false;
  readingLanded();
}

/** What a night window says at `now`: whether the discount stands, and the seconds until it ends (active) or begins (not).
 *  The window is minutes of the provider's day, `tzOffsetHours` its shift from UTC; a window that wraps midnight
 *  (22:00–08:00) stands across it. Pure on purpose: the countdowns are pinned by value in scripts/test_js_cabinet.py. */
export function nightCountdown(window, tzOffsetHours, now = new Date()) {
  const start = Number(window?.start), end = Number(window?.end);
  if (!Number.isFinite(start) || !Number.isFinite(end)) return null;
  const day = 86400;
  const seconds = (now.getUTCHours() * 3600 + now.getUTCMinutes() * 60 + now.getUTCSeconds() + Math.round(Number(tzOffsetHours || 0) * 3600) + day) % day;
  const from = start * 60, to = end * 60;
  const active = from <= to ? seconds >= from && seconds < to : seconds >= from || seconds < to;
  const until = active ? (to - seconds + day) % day : (from - seconds + day) % day;
  return { active, seconds: until > 0 ? until : day };
}

/** A countdown's length: "H:MM:SS" from an hour up, "M:SS" below it. */
export function nightDuration(seconds) {
  const whole = Math.max(0, Math.floor(Number(seconds) || 0));
  const h = Math.floor(whole / 3600), m = Math.floor((whole % 3600) / 60), s = whole % 60;
  const mm = String(m).padStart(2, "0"), ss = String(s).padStart(2, "0");
  return h > 0 ? `${h}:${mm}:${ss}` : `${m}:${ss}`;
}

/** The discounts: each model its own row — its own percent, its window in the provider's time, and how long until the
 *  discount ends (it stands now) or begins (it does not). No averaging: the models' percents differ. A stale reading is
 *  said to be stale, never drawn as fresh. */
export function qwenNightHtml() {
  const d = qwenNightData;
  if (!d) {
    return qwenNightLoading
      ? `<div class="sub-usage-panel night-panel" data-t="qwen-night"><div class="sub-usage-row"><span class="muted"><i class="sub-usage-spinner" aria-hidden="true"></i>${escapeHtml(t("nightLoading"))}</span></div></div>`
      : "";
  }
  if (!d.ok) return "";
  const offset = Number(d.tzOffsetHours) || 0;
  const tz = `UTC${offset >= 0 ? "+" : ""}${offset}`;
  const head = `<div class="night-head"><span class="night-title">${CaravanIcon.html("night")} ${escapeHtml(t("nightTitle"))}</span><span class="night-tz">${escapeHtml(t("nightTz", { tz }))}</span></div>`;
  const stale = d.stale ? `<div class="night-stale" title="${escapeHtml(d.error || "")}">${CaravanIcon.html("warn")} ${escapeHtml(t("nightStale"))}</div>` : "";
  const models = d.models || [];
  if (!models.length) {
    return `<div class="sub-usage-panel night-panel" data-t="qwen-night">${head}${stale}<div class="sub-usage-row"><span class="muted">${escapeHtml(t("nightNone"))}</span></div></div>`;
  }
  const now = new Date();
  const rows = models.map((model) => nightModelHtml(model, offset, now)).join("");
  startNightTicker();
  return `<div class="sub-usage-panel night-panel" data-t="qwen-night">${head}${stale}<div class="night-rows">${rows}</div></div>`;
}

/** One model's row: its name, its percent, its window and its countdown — or "all day" for a discount with no window. */
function nightModelHtml(model, tzOffsetHours, now) {
  const pct = `−${model.percent}%`;
  const name = escapeHtml(model.name || model.id);
  if (model.allDay || !model.window) {
    return `<div class="night-row all-day" data-t="night-model"><span class="night-model-name">${name}</span><span class="night-model-pct">${pct}</span><span class="night-model-when">${escapeHtml(t("nightAllDay"))}</span></div>`;
  }
  const w = model.window;
  const hhmm = (minutes) => `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;
  const said = nightCountdown(w, tzOffsetHours, now);
  const countdown = said ? t(said.active ? "nightActiveEndsIn" : "nightStartsIn", { time: nightDuration(said.seconds) }) : "";
  return `<div class="night-row${said?.active ? " active" : ""}" data-t="night-model">`
    + `<span class="night-model-name">${name}</span><span class="night-model-pct">${pct}</span>`
    + `<span class="night-model-window">${hhmm(w.start)}–${hhmm(w.end)}</span>`
    + `<span class="night-countdown${said?.active ? " active" : ""}" data-night-countdown data-start="${w.start}" data-end="${w.end}" data-tz="${tzOffsetHours}">${escapeHtml(countdown)}</span></div>`;
}

// The countdowns tick once a second, on their own nodes only: a lane redrawn each second would take the tooltip from
// under the pointer. The ticker stops when no countdown stands.
let nightTicker = null;
export function startNightTicker() {
  if (nightTicker) return;
  nightTicker = setInterval(() => {
    const nodes = typeof document === "undefined" ? [] : document.querySelectorAll("[data-night-countdown]");
    if (!nodes.length) { clearInterval(nightTicker); nightTicker = null; return; }
    const now = new Date();
    for (const node of nodes) {
      const said = nightCountdown({ start: Number(node.dataset.start), end: Number(node.dataset.end) }, Number(node.dataset.tz), now);
      if (!said) continue;
      node.textContent = t(said.active ? "nightActiveEndsIn" : "nightStartsIn", { time: nightDuration(said.seconds) });
      node.classList.toggle("active", said.active);
      node.closest(".night-row")?.classList.toggle("active", said.active);
    }
  }, 1000);
}

/** One limit bar of a subscription, with a pool step's two levels on it (rust/crates/rules/src/usage_limits.rs,
 *  rust/crates/proxy/src/pool_steps/mod.rs; the operator, 2026-10-11).
 *
 *  ▲ STOP, red, under the bar: the share of the window the step never spends — once the window is
 *  down to it, the step does not serve, and with no other step the caravan answers "limit reached".
 *  ▼ SWITCH, yellow, over the bar, never below the stop: from that share on, the pool sends requests to its
 *  next steps first, and the step still serves when none of them can. The share under the stop is
 *  hatched red, the one between the stop and the switch amber, and each level is named right of its
 *  handle, on the handle's side of the bar. Each step has its own levels — the same subscription may
 *  stand in two pools. A bar
 *  without a step gets no handles, and neither does a window the reading does not name by length:
 *  the proxy knows windows by length, and a level on an unnamed one would be a setting that does
 *  nothing. Neither without the server's ceiling — the handles' range is the server's rule, not a
 *  copy of it. Each handle spans that ceiling's share of the bar, so it stands where its hatching
 *  ends: stretched over the whole bar, a 20% level sat at 22%. */
export function subscriptionLimitRowHtml(accountId, lim, step = null) {
  const share = limitShare(lim);
  const pct = share.pct;
  const color = limitTone(pct);
  // A reading with no number draws a dash and an empty bar: a 0% in red reads as "nothing left". The number says that it is
  // what is LEFT (issue #81: "5h limit 100%" in green beside "Weekly limit 0%" in red did not say used or left); its colour
  // is that share's — green when much is left, red when little.
  const said = share.known
    ? `<span class="sub-usage-pct" style="color:${color}" title="${escapeHtml(t("usLimitLeftTitle"))}">${escapeHtml(t("usLimitLeft", { pct: String(pct) }))}</span>`
    : `<span class="sub-usage-pct">—</span>`;
  const fill = share.known ? `<i style="width:${pct}%;background:${color}"></i>` : "";
  const resetsLine = lim.resetsAt
    ? `<span class="sub-usage-resets">${escapeHtml(formatSubUsageReset(lim.resetsAt))}</span>` : "";
  const seconds = Number(lim.windowSeconds || 0);
  const max = Number(step?.switchMax || 0);
  const settable = !!step && seconds > 0 && max > 0;
  const levelOf = (levels) => Math.max(0, Math.min(max, Number((levels || {})[String(seconds)] || 0)));
  const stop = settable ? levelOf(step.stopAt) : 0;
  const next = settable ? Math.max(stop, levelOf(step.switchAt)) : 0;
  const marks = settable ? LEVEL_MARKS.html("switch", next, stop, max) + LEVEL_MARKS.html("stop", next, stop, max) : "";
  const zones = settable
    ? `<b class="sub-usage-zone stop" style="width:${stop}%"></b><b class="sub-usage-zone switch" style="left:${stop}%;width:${next - stop}%"></b>` : "";
  // Whose levels a handle sets: a model's, by its account and model (Routing's right column,
  // 1.3.486 — a model's levels hold in every pool that names it), or a pool's row, by the pool and
  // the row (the main board's pool card).
  const owner = step?.accountId && step?.model
    ? `data-level-account="${escapeHtml(step.accountId)}" data-level-model="${escapeHtml(step.model)}"`
    : `data-pool-switch="${escapeHtml(step?.poolId)}" data-step-id="${escapeHtml(step?.stepId)}"`;
  const handle = (level, value, off) => `<input class="sub-usage-switch ${level}${off ? " is-off" : ""}" type="range" min="0" max="${max}" step="1" value="${value}"`
    + ` style="width:${max}%" ${owner} data-window-seconds="${seconds}" data-level="${level}" data-t="${LEVEL_HANDLES[level].hook}"`
    + ` aria-label="${escapeHtml(t(LEVEL_HANDLES[level].label))}" title="${escapeHtml(t(LEVEL_HANDLES[level].label))}">`;
  const handles = settable ? handle("switch", next, !(next > stop)) + handle("stop", stop, !stop) : "";
  return `
      <div class="sub-usage-row">
        <div class="sub-usage-meta">
          <span class="sub-usage-label">${escapeHtml(lim.label)}</span>
          ${said}
        </div>
        <div class="sub-usage-track${settable ? " leveled" : ""}"><div class="sub-usage-bar">${fill}${zones}</div>${handles}${marks}</div>
        ${resetsLine}
      </div>`;
}

//: A level's handle by the level's name: its sign — the triangle the handle is in modals.css, pointing
//: at the bar from its side, and the legend's in every language (the owner, 2026-10-12: a red triangle
//: up for the stop, a yellow one down for the switch, in place of the emoji of 2026-10-11) — its
//: testability hook (docs/testability.md lists it from here, scripts/testability_names.py) and the
//: words of its hover.
export const LEVEL_HANDLES = {
  switch: { sign: CaravanIcon.html("threshold-switch"), hook: "pool-switch", label: "poolSwitchHandle" },
  stop: { sign: CaravanIcon.html("threshold-stop"), hook: "pool-stop", label: "poolStopHandle" },
};

//: The legend under the bars, its signs in their handles' colours: the words are the language's, the
//: signs LEVEL_HANDLES's — each wrapped where the words carry it (every language does: pinned).
export function levelsLegendHtml() {
  return Object.entries(LEVEL_HANDLES).reduce((html, [level, h]) =>
    html.split(h.sign).join(`<span class="sub-usage-sign ${level}" aria-hidden="true">${h.sign}</span>`), t("poolLevelsLegend", {}, true));
}

//: The names of a step's two levels, one rule for the first drawing and for the live preview while a
//: handle moves: the switch, said only above the stop (at the stop it changes nothing), the stop,
//: said only when there is one. Each name stands right of its handle, on the handle's side of the
//: bar — the handle is the sign, so the words go without it. They stood in a line of their own
//: beside the bar's label, and the owner asked for a compacter bar (2026-10-11).
const LEVEL_MARKS = {
  text(level, next, stop) {
    return level === "switch" ? t("poolSwitchMark", { pct: String(next) }) : t("poolStopMark", { pct: String(stop) });
  },
  shown(level, next, stop) {
    return level === "switch" ? next > stop : stop > 0;
  },
  //: Where a level's name stands: right of its handle, or — past the middle of the bar, where the
  //: name would run off the bar's end into the reset time — left of it. The handle's input spans
  //: `max`% of the track and its thumb (--level-thumb wide, modals.css) travels that width less its
  //: own: the thumb's left edge stands at value% − the thumb × value/max, its right edge a thumb
  //: further. The name keeps 3px from it.
  place(value, max) {
    const frac = max > 0 ? Math.max(0, Math.min(1, value / max)) : 0;
    if (value > 50) return { left: "", right: `calc(${100 - value}% + var(--level-thumb) * ${+frac.toFixed(3)} + 3px)` };
    return { left: `calc(${value}% + var(--level-thumb) * ${+(1 - frac).toFixed(3)} + 3px)`, right: "" };
  },
  html(level, next, stop, max) {
    const at = this.place(level === "switch" ? next : stop, max);
    return `<span class="sub-usage-level ${level}" data-level-mark="${level}" style="${at.left ? `left:${at.left}` : `right:${at.right}`}"`
      + `${this.shown(level, next, stop) ? "" : " hidden"}>${escapeHtml(this.text(level, next, stop))}</span>`;
  },
};

/** Whether a switch-level slider is being dragged: the cloud lane must not be
 *  rebuilt under the pointer, or the slider jumps back mid-gesture. Cleared on
 *  ANY release — a click that moves nothing fires no `change`, and a flag left
 *  up would keep the lane from ever rendering again. */
export const switchDrag = {
  active: false,
  deferred: false,
  begin(onEnd) {
    this.active = true;
    const end = () => {
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      this.active = false;
      if (this.deferred) {
        this.deferred = false;
        onEnd();
      }
    };
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  },
};

/** While dragging: the hatched share and the level's name follow the slider, nothing is saved. */
export function previewSwitchLevel(slider) {
  const row = slider.closest(".sub-usage-row");
  const stopEl = row?.querySelector(".sub-usage-switch.stop");
  const nextEl = row?.querySelector(".sub-usage-switch.switch");
  if (slider === nextEl && stopEl && Number(nextEl.value) < Number(stopEl.value)) {
    nextEl.value = stopEl.value;                 // the switch rests on the stop
  } else if (slider === stopEl && nextEl && Number(stopEl.value) > Number(nextEl.value)) {
    nextEl.value = stopEl.value;                 // a stop raised past the switch takes it along
  }
  const stop = Number(stopEl?.value || 0);
  const next = Math.max(stop, Number(nextEl?.value || 0));
  const zoneStop = row?.querySelector(".sub-usage-zone.stop");
  const zoneNext = row?.querySelector(".sub-usage-zone.switch");
  if (zoneStop) zoneStop.style.width = `${stop}%`;
  if (zoneNext) {
    zoneNext.style.left = `${stop}%`;
    zoneNext.style.width = `${next - stop}%`;
  }
  const max = Number(nextEl?.max || stopEl?.max || 0);
  for (const level of ["switch", "stop"]) {
    const mark = row?.querySelector(`[data-level-mark="${level}"]`);
    if (!mark) continue;
    mark.textContent = LEVEL_MARKS.text(level, next, stop);
    mark.hidden = !LEVEL_MARKS.shown(level, next, stop);
    const at = LEVEL_MARKS.place(level === "switch" ? next : stop, max);
    mark.style.left = at.left;
    mark.style.right = at.right;
  }
  nextEl?.classList.toggle("is-off", !(next > stop));
  stopEl?.classList.toggle("is-off", !stop);
}

/** On release: save the step's level on that window — the handle says which, switch or stop —
 *  then draw the board the server answers with: a stop that took the switch along is the
 *  server's rule too, so one save carries both. A failed save is said, and the redraw puts the
 *  handle back where the saved value is — a handle left at an unsaved mark would read as a
 *  level the pool keeps. */
export async function saveSwitchLevel(slider, apply = () => {}, failed = null) {
  const owner = slider.dataset.levelAccount
    ? { accountId: slider.dataset.levelAccount, model: slider.dataset.levelModel }
    : { poolId: slider.dataset.poolSwitch, stepId: slider.dataset.stepId };
  try {
    const res = await api("/api/pools/level", { method: "POST", body: JSON.stringify({
      ...owner, level: slider.dataset.level, windowSeconds: Number(slider.dataset.windowSeconds), pct: Number(slider.value || 0) }) });
    apply(res.topology);
  } catch (err) {
    toast(t("poolSwitchSaveFailed", { error: String(err?.message || err) }));
    // Put the slider back where the saved level is: the page that drew it draws it again.
    if (failed) { failed(); return; }
    ui._lastCloudProvidersKey = "";
    renderTopologyCloudProviders();
  }
}

// The moment itself, without the "resets" word: the banner says "until {moment}".
// `now` is a parameter: "today" read off the wall clock made the snapshot's
// "time only" pin fail whenever it ran a minute before midnight.
export function formatSubUsageMoment(resetsAt, now = new Date()) {
  try {
    const d = new Date(resetsAt);
    if (isNaN(d)) return resetsAt;
    const sameDay = d.toDateString() === now.toDateString();
    if (sameDay) return Dating.of(lang).time(d);
    return `${Dating.of(lang).day(d)} ${Dating.of(lang).time(d)}`;
  } catch { return resetsAt; }
}

export function formatSubUsageReset(resetsAt, now = new Date()) {
  const moment = formatSubUsageMoment(resetsAt, now);
  return moment === resetsAt && isNaN(new Date(resetsAt)) ? resetsAt : `resets ${moment}`;
}

// What keeps requests going — or nothing — said ABOVE the bars. A weekly bar
// at 0% beside a day of successful requests explained nothing: OpenAI's
// counter and its enforcement are two facts. `limitReached` is the provider's
// own verdict; credits and a reserve allowance (its "gpt-reserve" window) are
// the two things that carry requests past it; OpenAI's banner is quoted as it
// came, because it names the way out (a banked reset, a paid reset). Under it,
// the pool's own word for this step: its switch level is reached, and the pool
// uses its next step until the window resets. The refusal's line is one short line
// (issue #80: two subscriptions' banners took half the board); `dated: false` leaves
// the moment to the card's status, which says it.
export function subscriptionBannerHtml(data, step = null, accountId = "", { dated = true } = {}) {
  if (!data || !data.ok) return "";
  const limits = data.limits || [];
  const exhausted = SubscriptionVerdict.spent(limits);
  const reserve = limits.find((l) => SubscriptionVerdict.reserve(l) && Number(l.remainingPct ?? 0) > 0);
  const ci = data.creditsInfo || {};
  const verdict = SubscriptionVerdict.of(data);
  if (verdict.refused) {
    let keeps;
    if (ci.hasCredits) keeps = t("usBannerOnCredits", { balance: `$${data.credits ?? "?"}` });
    else if (reserve) keeps = t("usBannerOnReserve", { label: reserve.label, pct: String(reserve.remainingPct) });
    else keeps = t("usBannerNothingLeft");
    const own = data.upsell?.title || data.upsell?.description
      ? `<div class="sub-usage-banner-own">${escapeHtml([data.upsell.title, data.upsell.description].filter(Boolean).join(" — "))}</div>`
      : "";
    const open = ui.subBannerOpen.has(accountId);
    // A refusal with no moment said is said without one: "until " and nothing after it read as a broken line.
    const words = dated && verdict.until ? t("usBannerLimitReached", { reset: formatSubUsageMoment(verdict.until) }) : t("usBannerRefused");
    return `<div class="sub-usage-banner blocked" data-t="sub-usage-banner">`
      + `<button class="sub-usage-banner-title" type="button" data-sub-banner-fold="${escapeHtml(accountId)}" aria-expanded="${open}"><span class="sub-usage-banner-caret" aria-hidden="true">${open ? CaravanIcon.html("down") : CaravanIcon.html("right")}</span>${CaravanIcon.html("blocked")} ${escapeHtml(words)}</button>`
      + (open ? `<div class="sub-usage-banner-keeps">${escapeHtml(keeps)}</div>${own}` : "")
      + `</div>`;
  }
  // The pool's own move, said as its own: the step is at its stop — it does not serve — or below
  // its switch — the pool takes its next steps first. The stop first: at both, the step is
  // stopped. After the provider's verdict above — once OpenAI refuses, it is OpenAI's word.
  const own = step?.stopReached?.resetAt ? ["stop", step.stopReached, CaravanIcon.html("stop"), "poolBannerStopped"]
    : step?.switchReached?.resetAt ? ["reserve", step.switchReached, CaravanIcon.html("fallback"), "poolBannerSwitched"] : null;
  if (own) {
    const [look, kept, sign, key] = own;
    const lim = limits.find((l) => Number(l.windowSeconds || 0) === Number(kept.windowSeconds));
    const until = formatSubUsageMoment(new Date(Number(kept.resetAt) * 1000).toISOString());
    return `<div class="sub-usage-banner ${look}" data-t="sub-usage-banner">${sign} ${escapeHtml(t(key, {
      label: lim ? lim.label : "", remaining: String(kept.remainingPct), level: String(kept.reservePct), reset: until }))}</div>`;
  }
  if (exhausted.length) {
    return `<div class="sub-usage-banner warn" data-t="sub-usage-banner">${CaravanIcon.html("warn")} ${escapeHtml(t("usBannerCounterFull", { label: exhausted[0].label }))}</div>`;
  }
  return "";
}


// ── Re-reading a usage panel: on the ↻ button, and on coming back to the tab ──

//: The readings a cloud card can show, each with the cache that holds it
//: and the call that fills it. A table rather than an `if` per reading: the button
//: handler already carried the same two lines once per reading, and the tab-return
//: refresher below would have made another copy.
export const USAGE_READINGS = {
  subscription: { cache: subscriptionUsageCache, fetch: fetchSubscriptionUsage },
  apiCosts: { cache: apiCostsCache, fetch: fetchApiCosts },
  openrouter: { cache: openrouterLimitsCache, fetch: fetchOpenRouterLimits },
  deepseek: { cache: deepseekBalanceCache, fetch: fetchDeepseekBalance },
  cabinet: { cache: cabinetCreditsCache, fetch: fetchCabinetCredits },
};

//: How old a reading must be before RETURNING to the page re-reads it.
//: Not zero, and that is the whole point: a subscription reading costs a call
//: against the very budget the panel is showing, and switching tabs happens
//: dozens of times an hour. Refreshing on every return would spend the thing it
//: measures. A minute is short enough that coming back after real work always
//: re-reads, and long enough that flipping between two tabs does not.
export const RETURN_REFRESH_MIN_AGE_MS = 60000;

/** Which accounts in one cache are worth re-reading now. Pure on purpose: this
 *  is the DECISION, and it is checked by values in scripts/test_js_usage_stats.py
 *  — the same rule inside the event listener could only be checked by eye.
 *
 *  A reading already in flight is left alone; an account never read yet counts
 *  as stale, so a card that failed its first read recovers on the next return. */
export function staleReadings(cache, now, minAgeMs = RETURN_REFRESH_MIN_AGE_MS) {
  const out = [];
  for (const [accountId, entry] of cache) {
    if (entry?.loading) continue;
    if (now - (entry?.fetchedAt || 0) < minAgeMs) continue;
    out.push(accountId);
  }
  return out;
}

/** Ask for one reading again — exactly what the ↻ button does, because it is
 *  the same call. The reading held stays on the card while the new one is read,
 *  marked as being read; it is forced past `_shouldFetch`, which would refuse
 *  while good data is held, but never past one already in flight. Until
 *  1.3.463 the entry was forgotten first, and the bars vanished from the card
 *  until the answer came (the operator, 2026-10-11: show that it is updating).
 *  The lane is drawn at once, so the mark does not wait for the next tick. */
export function refreshUsageReading(kind, accountId) {
  const reading = USAGE_READINGS[kind];
  if (!reading || !accountId) return false;
  reading.fetch(accountId, { force: true });
  readingLanded();
  return true;
}

/** Re-read every panel that has gone stale, for the page the operator just came
 *  back to. Returns what it refreshed, as `kind → [accountId]`, so the snapshot
 *  can check the decision rather than the listener.
 *
 *  Why this exists: the numbers move while the tab is in the background — that
 *  is when the tokens are being spent — and the panel had no way to notice.
 *  Coming back to a card showing a five-minute-old percentage, with no sign it
 *  was old, is absence drawn as a fact. */
export function refreshUsageOnReturn(now = Date.now()) {
  const refreshed = {};
  for (const [kind, reading] of Object.entries(USAGE_READINGS)) {
    const ids = staleReadings(reading.cache, now);
    if (ids.length) refreshed[kind] = ids;
    ids.forEach((id) => refreshUsageReading(kind, id));
  }
  return refreshed;
}
