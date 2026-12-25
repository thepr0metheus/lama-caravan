#!/usr/bin/env python3
"""Snapshot of static/js/usage-stats.js — the cost and token figures the operator reads.

The usage modal assembles HTML from a stats object; the values in it — money
and tokens — are exactly what the operator goes there for. VALUES are
pinned: rounding money, keeping token figures exact, prompt+completion sums,
the mini-list's three-row cap, escaping model names, an unsaved rate edit
taking priority over the saved one.

The module is loaded into node FOR REAL (scripts/_js_harness.mjs); i18n is real too.

Run: python3 scripts/test_js_usage_stats.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const m = await import(pathToFileURL(process.env.JS_ROOT + "/usage-stats.js").href);
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
const i18n = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
const S = {
  cloud: { total: 12.3456, requests: 7, promptTokens: 1000, completionTokens: 500,
           byModel: [{model: "gpt-x", cost: 12.3456}, {model: "<b>evil</b>", cost: 0.5},
                     {model: "third", cost: 0.25}, {model: "fourth", cost: 0.1}, {model: "fifth", cost: 0.05}] },
  local: { requests: 3, promptTokens: 20000, completionTokens: 5000, wouldCost: 0.0123,
           byModel: [{model: "gemma", promptTokens: 20000, completionTokens: 5000}] },
  rate: { inputPer1M: 2, outputPer1M: 8 },
};
const out = {
  money: [0, 0.5, 1, 12.345, null, NaN, -3, "abc"].map(m.usMoney),
  tok: [1234567, 0, null, "12"].map(m.usTok),
  overview: m.usageStatsOverview(S),
  overviewEmpty: m.usageStatsOverview({}),
  table_empty: m.usageStatsModelTable([], "cloud"),
  table_cloud: m.usageStatsModelTable(S.cloud.byModel.slice(0, 2), "cloud"),
  table_local: m.usageStatsModelTable(S.local.byModel, "local"),
  detail_saved: m.usageStatsLocalDetail(S),
};
st.ui.usageStatsRateEdit = { inputPer1M: 3.5, outputPer1M: "junk" };
out.detail_edit = m.usageStatsLocalDetail(S);
out.reset_bad = m.formatSubUsageReset("nonsense");
// "Today" is the given clock's day, local time — not the wall clock's.
const CLOCK = new Date(2031, 0, 10, 12, 0, 0);
out.reset_today = m.formatSubUsageReset(new Date(2031, 0, 10, 23, 30).toISOString(), CLOCK);
out.reset_far = m.formatSubUsageReset("2031-03-15T10:20:00Z", CLOCK);
out.reset_midnight = m.formatSubUsageReset(new Date(2031, 0, 11, 0, 0, 30).toISOString(), new Date(2031, 0, 10, 23, 59, 30));
// The banner above the bars.
const LIM = (weekly, extra = []) => [{ label: "5h limit", name: "", remainingPct: 99, resetsAt: "2031-03-15T10:20:00Z" }, { label: "Weekly limit", name: "", remainingPct: weekly, resetsAt: "2031-03-15T10:20:00Z" }, ...extra];
out.banner_blocked = m.subscriptionBannerHtml({ ok: true, limits: LIM(0), credits: null, limitReached: true, creditsInfo: { hasCredits: false }, upsell: { title: "You’re out", description: "Use your banked reset", ctas: ["Reset usage"] } }, null, "acc-blocked");
out.banner_credits = m.subscriptionBannerHtml({ ok: true, limits: LIM(0), credits: 395, limitReached: true, creditsInfo: { hasCredits: true }, upsell: null }, null, "acc-credits");
out.banner_reserve = m.subscriptionBannerHtml({ ok: true, limits: LIM(0, [{ label: "gpt-reserve · Weekly limit", name: "gpt-reserve", remainingPct: 80, resetsAt: "" }]), credits: null, limitReached: true, creditsInfo: { hasCredits: false }, upsell: null }, null, "acc-reserve");
out.banner_warn = m.subscriptionBannerHtml({ ok: true, limits: LIM(0), credits: null, limitReached: false, creditsInfo: { hasCredits: false }, upsell: null });
out.banner_none = m.subscriptionBannerHtml({ ok: true, limits: LIM(40), credits: null, limitReached: false, creditsInfo: {}, upsell: null });
out.banner_notok = m.subscriptionBannerHtml({ ok: false });
// The red plan-limit banner folds per account (issue #24): the compact line by default, the keeps and the provider's own words once unfolded.
const bannerBlockedData = { ok: true, limits: LIM(0), credits: null, limitReached: true, creditsInfo: { hasCredits: false }, upsell: { title: "You’re out", description: "Use your banked reset", ctas: ["Reset usage"] } };
const bannerOpened = m.toggleSubBanner("acc-blocked");
out.banner_open = m.subscriptionBannerHtml(bannerBlockedData, null, "acc-blocked");
const bannerClosed = m.toggleSubBanner("acc-blocked");
out.banner_toggle = [bannerOpened, bannerClosed, m.subscriptionBannerHtml(bannerBlockedData, null, "acc-blocked") === out.banner_blocked, [...st.ui.subBannerOpen]];
m.toggleSubBanner("acc-credits");
out.banner_credits_open = m.subscriptionBannerHtml({ ok: true, limits: LIM(0), credits: 395, limitReached: true, creditsInfo: { hasCredits: true }, upsell: null }, null, "acc-credits");
m.toggleSubBanner("acc-reserve");
out.banner_reserve_open = m.subscriptionBannerHtml({ ok: true, limits: LIM(0, [{ label: "gpt-reserve · Weekly limit", name: "gpt-reserve", remainingPct: 80, resetsAt: "" }]), credits: null, limitReached: true, creditsInfo: { hasCredits: false }, upsell: null }, null, "acc-reserve");
m.subscriptionUsageCache.set("acc", { data: { ok: true, limits: LIM(0), credits: null, limitReached: true, creditsInfo: { hasCredits: false }, upsell: null }, fetchedAt: 1 });
const panel = m.subscriptionUsageHtml("acc");
out.banner_order = [panel.indexOf("sub-usage-banner"), panel.indexOf("sub-usage-row")];
// The refresh button: in the panel's head by default; a card that keeps it elsewhere (a pool rung) asks for none
// here and takes it from subscriptionRefreshHtml.
const noBtn = m.subscriptionUsageHtml("acc", { refresh: false });
out.refresh_panel = [panel.includes('class="sub-usage-head"') && panel.includes('data-usage-refresh="acc"'), noBtn.includes("data-usage-refresh"), noBtn.includes("sub-usage-head"), noBtn.includes("sub-usage-row") && noBtn.includes("sub-usage-banner")];
m.subscriptionUsageCache.set("r-ok", { data: { ok: true, limits: LIM(50) }, fetchedAt: 1 });
m.subscriptionUsageCache.set("r-busy", { data: { ok: true, limits: LIM(50) }, fetchedAt: 1, loading: true });
m.subscriptionUsageCache.set("r-failed", { data: null, error: "boom", fetchedAt: 1 });
m.subscriptionUsageCache.set("r-empty", { data: { ok: false }, fetchedAt: 1 });
m.subscriptionUsageCache.set('r"q', { data: { ok: true, limits: LIM(50) }, fetchedAt: 1 });
const btnOf = (id) => m.subscriptionRefreshHtml(id);
out.refresh_button = {
  ok: [btnOf("r-ok").includes('data-usage-refresh="r-ok"'), btnOf("r-ok").includes("spinning"), btnOf("r-ok").includes("disabled"), btnOf("r-ok").startsWith("<button"), btnOf("r-ok").includes("⟦refresh⟧")],
  busy: [btnOf("r-busy").includes("spinning"), btnOf("r-busy").includes("disabled")],
  failed: btnOf("r-failed").includes('data-usage-refresh="r-failed"'),
  empty: btnOf("r-empty"), none: btnOf("never-read"), quoted: btnOf('r"q').includes('data-usage-refresh="r&quot;q"'),
  panelSame: m.subscriptionUsageHtml("r-busy").includes(btnOf("r-busy")),
};
// What the button says it does: it only reads. "Refresh" read as "renew" to the one who pressed it.
const said = i18n.t("usTitleRereadLimits");
out.refresh_words = [said !== "usTitleRereadLimits", said !== i18n.t("usTitleRefreshLimits"), btnOf("r-ok").includes(`title="${said}"`), btnOf("r-ok").includes(`aria-label="${said}"`), btnOf("r-ok").includes(i18n.t("usTitleRefreshLimits"))];

// ── «30 дней через караван»: одна строка; доли моделей — в их строках (cloud-models.js) ──
out.compact = [0, 999, 1000, 1500, 359627986, 1e9, 12345678901, null].map(m.compactCount);
globalThis.__fetchReply["/api/cloud-accounts/proxy-spend"] = { spend: { sub: { windowDays: 30, total: 698.73, requests: 5429,
  promptTokens: 359000000, completionTokens: 627986, byModel: [{ model: "GPT-5.6-TERRA", cost: 547.38 }] } } };
out.spend_unread = m.proxySpendHtml("x", { zero: true });
await m.fetchProxySpend();
out.spend = { api: m.proxySpendHtml("sub"), sub: m.proxySpendHtml("sub", { subscription: true }),
  asked: m.proxySpendHtml("sub", { open: true, subscription: true }), none: m.proxySpendHtml("other"),
  zero: m.proxySpendHtml("other", { zero: true }), zeroOwn: m.proxySpendHtml("sub", { zero: true }) === m.proxySpendHtml("sub"),
  of: m.proxySpendOf("sub")?.byModel?.[0]?.model || null, ofNone: m.proxySpendOf("other"),
  cost: [{ total: 698.73 }, { total: 0 }, { total: 1234567.4 }, { total: 0.4 }, null, {}, { total: "12.5" },
    { total: 0.004 }, { total: 0.005 }, { total: 12 }, { total: 99.999 }, { total: 100 }, { total: 0.07 }, { total: 1.22 }].map(m.spendCost) };

// ── возврат на вкладку перечитывает то, что устарело ──
const NOW = 1_000_000;
const MIN = m.RETURN_REFRESH_MIN_AGE_MS;
const C = (entries) => new Map(entries);
out.stale_old = m.staleReadings(C([["a", { data: {}, fetchedAt: NOW - MIN - 1 }]]), NOW);
out.stale_fresh = m.staleReadings(C([["a", { data: {}, fetchedAt: NOW - MIN + 1 }]]), NOW);
out.stale_boundary = m.staleReadings(C([["a", { data: {}, fetchedAt: NOW - MIN }]]), NOW);
out.stale_loading = m.staleReadings(C([["a", { loading: true, fetchedAt: 0 }]]), NOW);
out.stale_never = m.staleReadings(C([["a", {}]]), NOW);
out.stale_failed = m.staleReadings(C([["a", { data: null, error: "boom", fetchedAt: NOW - MIN - 1 }]]), NOW);
out.stale_mixed = m.staleReadings(C([
  ["old", { data: {}, fetchedAt: NOW - MIN - 1 }],
  ["fresh", { data: {}, fetchedAt: NOW }],
  ["busy", { loading: true, fetchedAt: 0 }],
]), NOW);
out.stale_empty = m.staleReadings(C([]), NOW);
out.min_age = MIN;
out.readings = Object.keys(m.USAGE_READINGS).sort();
// DeepSeek's balance, each state: (the stubs say the word's key, so a word in place of a zero shows).
const dsHtml = (entry) => { m.deepseekBalanceCache.clear(); if (entry) m.deepseekBalanceCache.set("ds", entry); return m.deepseekBalanceHtml("ds"); };
out.ds = { unread: dsHtml(null), reading: dsHtml({ loading: true }),
  told: dsHtml({ data: { ok: true, available: true, balances: [{ currency: "USD", total: "110.00", granted: "10.00", toppedUp: "100.00" }, { currency: "CNY", total: "7.00", granted: "", toppedUp: "7.00" }] }, fetchedAt: 1 }),
  poor: dsHtml({ data: { ok: true, available: false, balances: [{ currency: "USD", total: "0.00", granted: "0.00", toppedUp: "0.00" }] }, fetchedAt: 1 }),
  silent: dsHtml({ data: { ok: true, available: null, balances: [] }, fetchedAt: 1 }),
  key: dsHtml({ data: { ok: false, authError: true, error: "key invalid or revoked" }, fetchedAt: 1 }),
  failed: dsHtml({ data: { ok: false, error: "HTTP <500>" }, fetchedAt: 1 }), down: dsHtml({ data: null, error: "Error: no road", fetchedAt: 1 }),
  again: dsHtml({ data: { ok: true, available: true, balances: [] }, loading: true, fetchedAt: 1 }) };
m.deepseekBalanceCache.clear();
// действие: спросить заново — то же, что делает кнопка ↻; прежнее чтение остаётся на карточке
m.subscriptionUsageCache.set("gone", { data: { ok: true, limits: LIM(70) }, fetchedAt: NOW });
const sentBefore = globalThis.__fetchCalls.length;
const didRefresh = m.refreshUsageReading("subscription", "gone");
const after = m.subscriptionUsageCache.get("gone");
out.refresh_keeps = [didRefresh, after?.data?.ok ?? null, !!after?.loading, globalThis.__fetchCalls.length - sentBefore];
out.refresh_drawn = [m.subscriptionUsageHtml("gone").startsWith('<div class="sub-usage-panel refreshing" aria-busy="true"'),
  m.subscriptionUsageHtml("gone").includes("sub-usage-row")];
// второй щелчок, пока первое чтение в полёте, второго запроса не шлёт
const sentMid = globalThis.__fetchCalls.length;
m.refreshUsageReading("subscription", "gone");
out.refresh_in_flight = globalThis.__fetchCalls.length - sentMid;
// первое чтение, когда показать ещё нечего: строка со спиннером, а не пустота
m.subscriptionUsageCache.set("first", { data: null, fetchedAt: 0, loading: true });
m.subscriptionUsageCache.set("first-failed", { data: null, error: "boom", fetchedAt: 1, loading: true });
out.first_read = [m.subscriptionUsageHtml("first"), m.subscriptionUsageHtml("first-failed").includes("sub-usage-spinner"),
  m.subscriptionUsageHtml("r-ok").includes("refreshing"), m.subscriptionUsageHtml("r-ok").includes("aria-busy")];
out.refresh_unknown_kind = m.refreshUsageReading("sorcery", "gone");
out.refresh_no_id = m.refreshUsageReading("subscription", "");
// ── два порога шага пула на полосках лимитов (2026-09-28, шаги — 2026-10-10, два порога — 2026-10-11) ──
const LIMR = { label: "5h limit", name: "", remainingPct: 15, resetsAt: "2031-03-15T10:20:00Z", windowSeconds: 18000 };
const STEPR = (switchAt, stopAt, extra = {}) => ({ poolId: "p<1>", stepId: "s<1>", switchAt, stopAt, switchMax: 90, ...extra });
out.row_two = m.subscriptionLimitRowHtml("acc<1>", LIMR, STEPR({ "18000": 40 }, { "18000": 10 }));
// Routing's model (1.3.486): the handles name the model by its account and model, not a pool's row.
out.row_model = m.subscriptionLimitRowHtml("acc<1>", LIMR, { accountId: "sub<1>", model: "gpt<1>", switchAt: { "18000": 40 }, stopAt: { "18000": 10 }, switchMax: 90 });
out.row_same = m.subscriptionLimitRowHtml("acc", LIMR, STEPR({ "18000": 20 }, { "18000": 20 }));
out.row_below = m.subscriptionLimitRowHtml("acc", LIMR, STEPR({ "18000": 5 }, { "18000": 30 }));
out.row_off = m.subscriptionLimitRowHtml("acc", LIMR, STEPR({}, {}));
out.row_nolen = m.subscriptionLimitRowHtml("acc", { ...LIMR, windowSeconds: null }, STEPR({ "18000": 20 }, { "18000": 20 }));
out.row_nomax = m.subscriptionLimitRowHtml("acc", LIMR, STEPR({ "18000": 20 }, { "18000": 20 }, { switchMax: undefined }));
out.row_nostep = m.subscriptionLimitRowHtml("acc", LIMR);
out.row_over = m.subscriptionLimitRowHtml("acc", LIMR, STEPR({ "18000": 95 }, { "18000": 95 }));
// живой показ, пока ручку тянут: стоп толкает переключение вверх, переключение не опускается ниже стопа
function fakeRow(stop, next) {
  const mk = (value) => { const cls = new Set(); return { value: String(value), max: "90", style: {}, hidden: false, textContent: "", cls, classList: { toggle: (c, on) => { if (on) cls.add(c); else cls.delete(c); } } }; };
  const els = { stop: mk(stop), next: mk(next), zoneStop: mk(0), zoneNext: mk(0), markNext: mk(0), markStop: mk(0) };
  const by = { ".sub-usage-switch.stop": els.stop, ".sub-usage-switch.switch": els.next, ".sub-usage-zone.stop": els.zoneStop,
    ".sub-usage-zone.switch": els.zoneNext, '[data-level-mark="switch"]': els.markNext, '[data-level-mark="stop"]': els.markStop };
  const row = { querySelector: (sel) => by[sel] || null };
  els.stop.closest = els.next.closest = () => row;
  return els;
}
const look = (e) => [e.stop.value, e.next.value, e.zoneStop.style.width, e.zoneNext.style.left, e.zoneNext.style.width,
  e.markNext.hidden ? null : e.markNext.textContent, e.markStop.hidden ? null : e.markStop.textContent, [...e.next.cls].join(), [...e.stop.cls].join(),
  [e.markNext.style.left, e.markNext.style.right], [e.markStop.style.left, e.markStop.style.right]];
let fr = fakeRow(10, 30); fr.next.value = "45"; m.previewSwitchLevel(fr.next); out.preview_switch = look(fr);
fr = fakeRow(10, 30); fr.stop.value = "50"; m.previewSwitchLevel(fr.stop); out.preview_stop_pushes = look(fr);
fr = fakeRow(20, 40); fr.next.value = "5"; m.previewSwitchLevel(fr.next); out.preview_switch_rests = look(fr);
fr = fakeRow(20, 40); fr.stop.value = "0"; m.previewSwitchLevel(fr.stop); out.preview_no_stop = look(fr);
fr = fakeRow(10, 30); fr.next.value = "72"; m.previewSwitchLevel(fr.next); out.preview_past_middle = look(fr);
out.row_past_middle = m.subscriptionLimitRowHtml("acc", LIMR, STEPR({ "18000": 72 }, { "18000": 51 }));
const KEPT = { windowSeconds: 18000, remainingPct: 15, reservePct: 20, resetAt: Math.floor(Date.parse("2031-03-15T10:20:00Z") / 1000) };
out.banner_kept = m.subscriptionBannerHtml({ ok: true, limits: [LIMR], credits: null, limitReached: false, creditsInfo: {} }, { switchReached: KEPT });
out.banner_stopped = m.subscriptionBannerHtml({ ok: true, limits: [LIMR], credits: null, limitReached: false, creditsInfo: {} }, { switchReached: KEPT, stopReached: KEPT });
// что значат ручки — одной строкой под полосками шага, и только там
m.subscriptionUsageCache.set("legend", { data: { ok: true, limits: [LIMR] }, fetchedAt: 1 });
out.legend = [m.subscriptionUsageHtml("legend", { step: STEPR({ "18000": 40 }, { "18000": 10 }) }).includes('data-t="pool-levels-legend"'),
  m.subscriptionUsageHtml("legend").includes("pool-levels-legend")];
out.signs = Object.fromEntries(Object.entries(m.LEVEL_HANDLES).map(([level, h]) => [level, h.sign]));
out.legend_html = m.subscriptionUsageHtml("legend", { step: STEPR({ "18000": 40 }, { "18000": 10 }) }).match(/<div class="sub-usage-legend"[^>]*>(.*?)<\/div>/)?.[1] ?? null;
out.banner_kept_blocked = m.subscriptionBannerHtml({ ok: true, limits: [LIMR], credits: null, limitReached: true, creditsInfo: { hasCredits: false }, upsell: null }, { switchReached: KEPT });
out.banner_kept_noreset = m.subscriptionBannerHtml({ ok: true, limits: [LIMR], credits: null, limitReached: false, creditsInfo: {} }, { switchReached: { ...KEPT, resetAt: 0 } });
out.banner_no_step = m.subscriptionBannerHtml({ ok: true, limits: [LIMR], credits: null, limitReached: false, creditsInfo: {}, reserveKept: KEPT });
globalThis.__fetchReply["/api/pools/level"] = { ok: true, switchAt: { "18000": 30 }, stopAt: { "18000": 30 }, topology: { pools: ["after"] } };
const applied = [];
const calls0 = globalThis.__fetchCalls.length;
await m.saveSwitchLevel({ value: "30", dataset: { poolSwitch: "work", stepId: "sub", windowSeconds: "18000", level: "stop" } }, (top) => applied.push(top));
const sent = globalThis.__fetchCalls.slice(calls0).find((c) => c.path === "/api/pools/level");
out.saved = [applied, sent ? JSON.parse(sent.body) : null, sent?.method || null];
const calls1 = globalThis.__fetchCalls.length;
await m.saveSwitchLevel({ value: "20", dataset: { levelAccount: "sub", levelModel: "gpt-6-sol", windowSeconds: "604800", level: "switch" } }, () => {});
const sentModel = globalThis.__fetchCalls.slice(calls1).find((c) => c.path === "/api/pools/level");
out.saved_model = sentModel ? JSON.parse(sentModel.body) : null;
globalThis.__fetchReply["/api/pools/level"] = { __status: 400, ok: false, error: "pct must be 0..90" };
const toastEl = { textContent: "", classList: { add() {}, remove() {} } };
const keepGet = document.getElementById;
document.getElementById = (id) => (id === "toast" ? toastEl : keepGet.call(document, id));
const appliedAfterFail = [];
try {
  await m.saveSwitchLevel({ value: "95", dataset: { poolSwitch: "work", stepId: "sub", windowSeconds: "18000", level: "switch" } }, (top) => appliedAfterFail.push(top));
} finally {
  document.getElementById = keepGet;
}
out.saved_failed = [appliedAfterFail, toastEl.textContent];
// The two prices of the statistics' window: one the controller did not take is said and stays typed in its field, one it took is read again with the figures.
out.prices = {};
document.getElementById = (id) => (id === "toast" ? toastEl : keepGet.call(document, id));
for (const [name, path, save] of [["api", "/api/api-pricing", () => m.saveApiPrice("gpt-x")], ["local", "/api/local-pricing", () => m.saveLocalPricing()]]) {
  const typed = () => [m.usageStatsApiPriceEdit["gpt-x"]?.inputPer1M ?? null, st.ui.usageStatsRateEdit?.inputPer1M ?? null];
  const read = () => globalThis.__fetchCalls.filter((c) => c.path.startsWith("/api/usage-stats?")).length;
  m.usageStatsApiPriceEdit["gpt-x"] = { inputPer1M: 3 }; st.ui.usageStatsRateEdit = { inputPer1M: 4 };
  const said = [];
  for (const reply of [{ __status: 409, error: "in English", key: "settingsUnread", params: { file: "admin.json", why: "the file is empty" } }, { ok: true }]) {
    globalThis.__fetchReply[path] = reply; toastEl.textContent = "";
    const before = read();
    await save();
    said.push([toastEl.textContent, read() - before, typed()]);
  }
  out.prices[name] = said;
}
document.getElementById = keepGet;
// перетаскивание: флаг снимается на ЛЮБОМ отпускании, отложенная перерисовка случается один раз
const listeners = {};
globalThis.window.addEventListener = (type, fn) => { (listeners[type] ||= []).push(fn); };
globalThis.window.removeEventListener = (type, fn) => { listeners[type] = (listeners[type] || []).filter((f) => f !== fn); };
let redraws = 0;
m.switchDrag.begin(() => { redraws += 1; });
const during = m.switchDrag.active;
m.switchDrag.deferred = true;
(listeners.pointerup || []).slice().forEach((fn) => fn());
out.drag = [during, m.switchDrag.active, redraws, (listeners.pointerup || []).length, (listeners.pointercancel || []).length];
m.switchDrag.begin(() => { redraws += 1; });
(listeners.pointercancel || []).slice().forEach((fn) => fn());
out.drag_cancel_no_defer = [m.switchDrag.active, redraws];
// ── the limits drawn small (1.3.541): a window one line, the stop levels as ticks on its bar ──
const LIMW = (label, pct, seconds) => ({ label, name: "", remainingPct: pct, windowSeconds: seconds, resetsAt: "2031-03-15T10:20:00Z" });
const READ = (id, data, extra = {}) => m.subscriptionUsageCache.set(id, { data, fetchedAt: 1, ...extra });
READ("mt", { ok: true, limits: [LIMW("5H", 49, 18000), LIMW("WEEKLY", 89, 604800)] });
READ("mt-one", { ok: true, limits: [LIMW("5H", 49, 18000)] });
READ("mt-nolen", { ok: true, limits: [LIMW("5H", 49, null)] });
READ("mt-unknown", { ok: true, limits: [LIMW("5H", null, 18000), LIMW("WEEKLY", undefined, 604800), LIMW("X", "", 3600), LIMW("Y", "abc", 3600)] });
READ("mt-tones", { ok: true, limits: [LIMW("A", 60, 1), LIMW("B", 30, 1), LIMW("C", 14, 1), LIMW("D", 51, 1), LIMW("E", 15, 1), LIMW("F", 150, 1), LIMW("G", -4, 1), LIMW("H", 50, 1)] });
READ("mt-credits", { ok: true, limits: [], credits: 12 });
READ("mt-blocked", { ok: true, limits: [LIMW("5H", 0, 18000)], limitReached: true, creditsInfo: { hasCredits: false }, upsell: null });
READ("mt-empty", { ok: true, limits: [] });
READ("mt-busy", { ok: true, limits: [LIMW("5H", 49, 18000)] }, { loading: true });
m.subscriptionUsageCache.set("mt-first", { data: null, fetchedAt: 0, loading: true });
m.subscriptionUsageCache.set("mt-failed", { data: null, error: "boom", fetchedAt: 1 });
m.subscriptionUsageCache.set("mt-notread", { data: { ok: false }, fetchedAt: 1 });
const MT = (id, stops) => m.subscriptionMetersHtml(id, stops === undefined ? undefined : { stops });
out.meters = {
  two: MT("mt", { "18000": [10, 20], "604800": [10] }), one: MT("mt-one"), nolen: MT("mt-nolen", { "0": [10], "18000": [10] }),
  unknown: MT("mt-unknown"), tones: MT("mt-tones"), credits: MT("mt-credits"), blocked: MT("mt-blocked"), empty: MT("mt-empty"), busy: MT("mt-busy"),
  never: MT("never-read"), notread: MT("mt-notread"),
  sameNotes: [MT("mt-first") === m.subscriptionUsageHtml("mt-first"), MT("mt-failed") === m.subscriptionUsageHtml("mt-failed"), MT("mt-notread") === m.subscriptionUsageHtml("mt-notread")],
  tall_unknown: m.subscriptionLimitRowHtml("acc", LIMW("5h limit", null, 18000)),
};
// ── issue #79: a month that went only to a model the price table does not know said "≈ $0 at API prices" ──
globalThis.__fetchReply["/api/cloud-accounts/proxy-spend"] = { spend: {
  qwen: { windowDays: 30, total: 0, requests: 7000, unpriced: 7000, promptTokens: 1900000000, completionTokens: 0,
    byModel: [{ model: "qwen4-max-preview", cost: 0, requests: 7000, unpriced: 7000 }] },
  mixed: { windowDays: 30, total: 12.4, requests: 30, unpriced: 10, promptTokens: 1000, completionTokens: 10,
    byModel: [{ model: "gpt-x", cost: 12.4, requests: 20, unpriced: 0 }, { model: "qwen4-max-preview", cost: 0, requests: 10, unpriced: 10 }] },
  free: { windowDays: 30, total: 0, requests: 3, unpriced: 0, promptTokens: 0, completionTokens: 0, byModel: [{ model: "gpt-x", cost: 0, requests: 3, unpriced: 0 }] },
} };
await m.refreshProxySpend();
out.unpriced = { all: m.proxySpendHtml("qwen", { zero: true }), mixed: m.proxySpendHtml("mixed"), free: m.proxySpendHtml("free"),
  unnamed: m.SpendCost.of({ total: 0, requests: 1200, unpriced: 1200, byModel: [{ model: "qwen4-max-preview", cost: 0, requests: 1200 }] }),
  noRows: m.SpendCost.of({ total: 0, requests: 5, unpriced: 5 }) };
// ── issue #80: the status said "Connected" while OpenAI refused every request until the window reset ──
const VLIM = (weekly) => [{ label: "5h limit", name: "", remainingPct: 100, resetsAt: "2031-03-15T10:20:00Z", windowSeconds: 18000 },
  { label: "Weekly limit", name: "", remainingPct: weekly, resetsAt: "2031-03-17T20:11:00Z", windowSeconds: 604800 }];
out.verdict = {
  refused: m.SubscriptionVerdict.of({ ok: true, limits: VLIM(0), limitReached: true }),
  open: m.SubscriptionVerdict.of({ ok: true, limits: VLIM(40), limitReached: false }),
  counterOnly: m.SubscriptionVerdict.of({ ok: true, limits: VLIM(0), limitReached: false }),
  noWindow: m.SubscriptionVerdict.of({ ok: true, limits: VLIM(40), limitReached: true }),
  reserveOnly: m.SubscriptionVerdict.of({ ok: true, limits: [{ label: "gpt-reserve · Weekly limit", name: "gpt-reserve", remainingPct: 0, resetsAt: "2031-03-20T00:00:00Z" }], limitReached: true }),
  unread: m.SubscriptionVerdict.of(null), failed: m.SubscriptionVerdict.of({ ok: false }),
};
READ("v-blocked", { ok: true, limits: VLIM(0), limitReached: true, creditsInfo: { hasCredits: false } });
out.verdict.cached = m.subscriptionVerdict("v-blocked");
out.verdict.never = m.subscriptionVerdict("never-read");
out.banner_undated = m.subscriptionBannerHtml({ ok: true, limits: VLIM(0), limitReached: true, creditsInfo: {} }, null, "v1", { dated: false });
out.banner_no_moment = m.subscriptionBannerHtml({ ok: true, limits: VLIM(40), limitReached: true, creditsInfo: {} }, null, "v2");
out.panel_undated = m.subscriptionUsageHtml("v-blocked", { refresh: false, dated: false });
out.panel_dated = m.subscriptionUsageHtml("v-blocked", { refresh: false });
out.panel_moment = m.formatSubUsageMoment("2031-03-17T20:11:00Z");
// ── issue #81: "5h limit 100%" in green beside "Weekly limit 0%" in red did not say used or left ──
out.left = { full: m.subscriptionLimitRowHtml("acc", LIMW("5h limit", 100, 18000)), none: m.subscriptionLimitRowHtml("acc", LIMW("Weekly limit", 0, 604800)),
  unknown: m.subscriptionLimitRowHtml("acc", LIMW("5h limit", null, 18000)) };
// ── ошибки облака за 24ч: компактная строка, список по щелчку (issue #9, владелец 2026-11-12) ──
globalThis.__fetchReply["/api/cloud-upstream-errors"] = { byAccount: {
  "acc-live": [
    { model: "qwen3-max", code: "429", count: 25, firstAt: 1794400000, lastAt: 1794409000, error: "rate limited", okSince: 0 },
    { model: "<b>x</b>", code: "500", count: 3, lastAt: 1794410000, error: "upstream <died>", okSince: 12 },
  ],
  "acc-ok": [{ model: "gpt-6", code: "429", count: 4, lastAt: 1794400000, error: "rate limited", okSince: 120 }],
  "acc-none": [],
  'a"q': [{ model: "m", code: "502", count: 1, lastAt: 1794400000, error: "bad gateway", okSince: 0 }],
} };
await m.fetchUpstreamErrors();
out.upstream = {
  compact: m.upstreamErrorsHtml("acc-live"),
  recovered: m.upstreamErrorsHtml("acc-ok"),
  empty: m.upstreamErrorsHtml("acc-none"),
  unread: m.upstreamErrorsHtml("never"),
  quoted: m.upstreamErrorsHtml('a"q'),
};
const openedOnce = m.toggleUpstreamErrors("acc-live");
out.upstream_open = m.upstreamErrorsHtml("acc-live");
const closedAgain = m.toggleUpstreamErrors("acc-live");
out.upstream_toggle = [openedOnce, closedAgain, m.upstreamErrorsHtml("acc-live") === out.upstream.compact, [...st.ui.upstreamErrorsOpen]];
m.toggleUpstreamErrors("acc-ok");
out.upstream_recovered_open = m.upstreamErrorsHtml("acc-ok");
// ── скорость облачной модели: собственный замер прокси (issue #30) ──
out.speed_unread = m.modelSpeedHtml("gpt-x");
globalThis.__fetchReply["/api/token-history?group=model&range=24h"] = { models: [
  { model: "gpt-x", requests: 3, evalTps: 42.5, ttftMs: 380, evalTokens: 900 },
  { model: "no-ttft", requests: 2, evalTps: 10, ttftMs: null, evalTokens: 40 },
  { model: "zero", requests: 1, evalTps: 0, ttftMs: 100, evalTokens: 5 },
  { model: "<b>evil</b>", requests: 1, evalTps: 5.25, ttftMs: 12.6, evalTokens: 5 },
] };
await m.fetchModelSpeeds();
out.speed = {
  line: m.modelSpeedHtml("gpt-x"),
  noTtft: m.modelSpeedHtml("no-ttft"),
  zero: m.modelSpeedHtml("zero"),
  unknown: m.modelSpeedHtml("never-measured"),
  evil: m.modelSpeedHtml("<b>evil</b>"),
  of: m.modelSpeedOf("gpt-x")?.evalTps ?? null,
  ofZero: m.modelSpeedOf("zero"),
  window: m.MODEL_SPEED_WINDOW_H,
  asked: globalThis.__fetchCalls.filter((c) => c.path.startsWith("/api/token-history")).map((c) => c.path),
};
// повторный зов в пределах TTL второго запроса не шлёт
const speedCalls0 = globalThis.__fetchCalls.length;
await m.fetchModelSpeeds();
out.speed_ttl = globalThis.__fetchCalls.length - speedCalls0;
// сбой чтения не стирает прошлый замер: TTL истёк, ответ 500 — строка остаётся как была
const realNow = Date.now;
Date.now = () => realNow() + 61000;
globalThis.__fetchReply["/api/token-history?group=model&range=24h"] = { __status: 500, error: "boom" };
await m.fetchModelSpeeds();
Date.now = realNow;
out.speed_failed_keeps = m.modelSpeedHtml("gpt-x");
""" + emit("out")

node = find_node()
if node is None:
    print("js usage-stats: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
    sys.exit(0)
probe = ROOT / "scripts" / ".probe_usage_stats.tmp.mjs"
probe.write_text(PROBE, encoding="utf-8")
try:
    env = {"JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "form,cloud,topology-render,polling", "PATH": "/usr/bin:/bin"}
    proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT, env=env, timeout=60)
finally:
    probe.unlink(missing_ok=True)
if proc.returncode != 0:
    print("js usage-stats: FAILED — харнесс не отработал"); print(proc.stderr.strip()[:800]); sys.exit(1)
got = json.loads(proc.stdout.strip().splitlines()[-1])
digits = lambda s: "".join(ch for ch in str(s) if ch.isdigit())

print("usMoney:")
check(got["money"] == ["0.00", "0.500", "1.00", "12.35", "0.00", "0.00", "-3.00", "0.00"],
      f"три знака только ниже доллара, мусор → 0.00 (получено {got['money']})")
print("usTok:")
check(digits(got["tok"][0]) == "1234567" and len(got["tok"][0]) > 7,
      f"цифры сохранены и есть разделители (получено {got['tok'][0]!r})")
check(got["tok"][1:] == ["0", "0", "12"], f"0/null/строка → {got['tok'][1:]}")

print("usageStatsOverview:")
ov = got["overview"]
check('<div class="us-bignum">$12.35</div>' in ov, "облачный итог округлён до цента")
check("7 req · 1,500 tok" in ov or "7 req · 1500 tok" in ov, "облачные токены = prompt+completion, запросы как есть")
check('25,000 <span class="us-bignum-unit">tok</span>' in ov or '25000 <span' in ov, "локальные токены просуммированы")
check("≈ $0.012 " in ov, "«стоило бы в облаке» — три знака ниже доллара")
check(ov.count('<div class="us-mini-row"><span>') == 3 + 1,
      f"мини-список облака обрезан до ТРЁХ моделей, локальный — одна (строк {ov.count('<div class=\"us-mini-row\"><span>')})")
check("&lt;b&gt;evil&lt;/b&gt;" in ov and "<b>evil</b>" not in ov, "имя модели экранировано — HTML не исполнится")
emp = got["overviewEmpty"]
check("$0.00" in emp and "0 req · 0 tok" in emp, "пустая статистика — нули, а не NaN и не исключение")
check(emp.count("no data in this window") == 2, "…и «нет данных» в обоих мини-списках")

print("usageStatsModelTable:")
check("no data in this window" in got["table_empty"], "пустая таблица говорит «нет данных»")
check("gpt-x" in got["table_cloud"] and "$12.35" in got["table_cloud"], "облачная таблица: модель и деньги")
check("gemma" in got["table_local"] and ("25,000" in got["table_local"] or "25000" in got["table_local"]),
      "локальная таблица: модель и токены")

print("usageStatsLocalDetail — ставка:")
check('value="2" data-usage-stats-rate="inputPer1M"' in got["detail_saved"]
      and 'value="8" data-usage-stats-rate="outputPer1M"' in got["detail_saved"], "сохранённая ставка попадает в поля")
check('value="3.5" data-usage-stats-rate="inputPer1M"' in got["detail_edit"], "несохранённая правка ПОБЕЖДАЕТ сохранённую")
check('value="0" data-usage-stats-rate="outputPer1M"' in got["detail_edit"], "мусор в правке → 0, не «junk» в поле")
check("$0.012</b>" in got["detail_saved"], "«стоило бы» в деталях с тем же округлением")

print("formatSubUsageReset:")
check(got["reset_bad"] == "nonsense", f"нечитаемая дата возвращается как есть ({got['reset_bad']!r})")
check(got["reset_today"].startswith("resets ") and not any(mo in got["reset_today"] for mo in ("Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec")),
      f"сегодня — только время, без даты ({got['reset_today']!r})")
check(got["reset_far"].startswith("resets ") and "Mar" in got["reset_far"] and "15" in got["reset_far"],
      f"другой день — с датой ({got['reset_far']!r})")
check(got["reset_midnight"].startswith("resets Jan 11"),
      f"negative: сброс через минуту, но уже за полночью — с датой ({got['reset_midnight']!r})")

print("баннер над шкалами:")
b = got["banner_blocked"]
check(b.startswith('<div class="sub-usage-banner blocked" data-t="sub-usage-banner"><button class="sub-usage-banner-title"'),
      f"план заблокирован: красный баннер — компактная кнопка-заголовок (issue #24, получено {b[:110]!r})")
check('data-sub-banner-fold="acc-blocked"' in b and 'aria-expanded="false"' in b and "⟦right⟧" in b
      and "OpenAI refuses requests (429) until Mar 15" in b and "Plan limit reached" not in b,
      "сложенный баннер называет аккаунт складки, caret ▸, момент сброса — в заголовке; короче (issue #80): без «Plan limit reached —»")
check("No credits and no reserve" not in b and "You’re out" not in b and "sub-usage-banner-keeps" not in b,
      "negative: по умолчанию деталей нет — ни своих слов, ни слов OpenAI, не большое полотно")
check(b.endswith("</button></div>"),
      "в сложенном баннере только кнопка-заголовок: пустых контейнеров под детали нет, вторая строка не резервируется (issue #54)")
bo = got["banner_open"]
check('aria-expanded="true"' in bo and "⟦down⟧" in bo
      and "No credits and no reserve — only a backup exit can answer until then" in bo,
      "щелчок разворачивает: caret ▾, ни кредитов, ни резерва — сказано прямо")
check("You’re out — Use your banked reset" in bo and "Reset usage" not in bo,
      "слова OpenAI процитированы в развёрнутом (заголовок и описание), кнопки — нет")
check(got["banner_toggle"] == [True, False, True, []],
      f"toggle разворачивает и складывает обратно, сложенная строка та же; складка живёт в ui.subBannerOpen (получено {got['banner_toggle']})")
check("Requests continue on credits: $395" in got["banner_credits_open"], "кредиты есть — в развёрнутом сказано, на что идут запросы")
check("Requests continue on gpt-reserve · Weekly limit: 80% left" in got["banner_reserve_open"],
      "резерв есть — в развёрнутом назван вместе с остатком")
check(got["banner_warn"].startswith('<div class="sub-usage-banner warn" data-t="sub-usage-banner">⟦warn⟧ Weekly limit: 0% left by OpenAI'),
      f"счётчик 0%, но не заблокировано — янтарное предупреждение (получено {got['banner_warn'][:90]!r})")
check(got["banner_none"] == "" and got["banner_notok"] == "", "всё в порядке или чтение не удалось — баннера нет")

print("возврат на вкладку:")
check(got["stale_old"] == ["a"], "цифра старше минуты — перечитываем: пока вкладка была в фоне, токены и тратились")
check(got["stale_fresh"] == [], "negative: моложе минуты — НЕ ходим; чтение подписки стоит вызова по тому самому лимиту, который показывает панель")
check(got["stale_boundary"] == ["a"], "boundary: РОВНО минута считается устаревшей")
check(got["stale_loading"] == [], "negative: запрос уже в полёте — второй не шлём")
check(got["stale_never"] == ["a"], "ни разу не читали — читаем: карточка после неудачного первого чтения чинится сама при возврате")
check(got["stale_failed"] == ["a"], "прошлое чтение упало — пробуем снова, а не держим панель мёртвой до перезагрузки")
check(got["stale_mixed"] == ["old"], f"из трёх аккаунтов берётся ровно устаревший (got {got['stale_mixed']})")
check(got["stale_empty"] == [], "negative: пустой кэш — пустой ответ, а не падение")
check(got["min_age"] == 60000, f"порог — минута (got {got['min_age']})")
check(got["readings"] == ["apiCosts", "cabinet", "deepseek", "openrouter", "subscription"], 
      f"все пять видов чтений в одной таблице — кнопка и возврат зовут одно действие (got {got['readings']})")
ds = got["ds"]
EN = {k: v for k, v in re.findall(r'^  (us\w+): "([^"]*)",$', (ROOT / "static/js/i18n/en.js").read_text(encoding="utf-8"), re.M)}
check(all('data-t="cloud-deepseek-balance"' in h and 'data-ds-balance-refresh="ds"' in h for h in ds.values()), "баланс DeepSeek: у каждого состояния есть своё место и кнопка ⟦refresh⟧")
check(EN["usLoadingBalance"] in ds["unread"] and EN["usLoadingBalance"] in ds["reading"] and "disabled" in ds["reading"] and "disabled" not in ds["unread"].split("<span")[0],
      "ещё не прочитан — читается, а не «0»; пока читается, ↻ не нажать")
check("110.00 USD" in ds["told"] and "7.00 CNY" in ds["told"] and "granted 10.00 · topped up 100.00" in ds["told"] and EN["usDeepseekEmpty"] not in ds["told"],
      "каждая валюта: сумма и из чего она; negative: хватает — предупреждения нет")
check("0.00 USD" in ds["poor"] and EN["usDeepseekEmpty"] in ds["poor"], "его слово «не хватит на запросы» сказано рядом с нулём")
check(EN["usDeepseekUnknown"] in ds["silent"] and " USD" not in ds["silent"] and EN["usDeepseekEmpty"] not in ds["silent"],
      "negative: баланса не назвал — так и сказано, а не ноль; и «не хватит» он тоже не говорил")
check("key invalid" in ds["key"] and "HTTP &lt;500&gt;" in ds["failed"] and "no road" in ds["down"], "отвергнутый ключ, сбой провайдера и сбой чтения — у каждого своё слово, с экранированием")
check('class="sub-usage-refresh icon-action compact spinning"' in ds["again"] and EN["usDeepseekUnknown"] in ds["again"], "чтение заново не стирает прошлый ответ")
check(got["refresh_keeps"] == [True, True, True, 1],
      f"обновление идёт мимо отказа _shouldFetch (хорошие данные лежат), одним запросом, и НЕ стирает прежнее чтение: "
      f"до 1.3.463 шкалы пропадали с карточки до ответа (got {got['refresh_keeps']})")
check(got["refresh_drawn"] == [True, True],
      f"пока идёт чтение — те же шкалы, помеченные «читается» (refreshing, aria-busy) (got {got['refresh_drawn']})")
check(got["refresh_in_flight"] == 0, "negative: щелчок, пока чтение в полёте, второго запроса не шлёт")
fr = got["first_read"]
check(fr[0].startswith('<div class="sub-usage-panel sub-usage-loading" aria-busy="true" data-t="sub-usage-loading">')
      and "sub-usage-spinner" in fr[0] and "loading limits…" in fr[0],
      f"первое чтение без данных — строка со спиннером «loading limits…», а не пустота (got {fr[0][:120]!r})")
check(fr[1] is True, "повтор после неудачи, пока он идёт, — тоже строка со спиннером")
check(fr[2:] == [False, False], "negative: прочитанное и не читающееся — без пометки")
check(got["refresh_unknown_kind"] is False and got["refresh_no_id"] is False,
      "negative: неизвестный вид чтения или пустой id — ничего не делаем и говорим об этом false")
check(0 <= got["banner_order"][0] < got["banner_order"][1], f"в панели баннер стоит ВЫШЕ шкал (получено {got['banner_order']})")
check(got["refresh_panel"] == [True, False, False, True],
      f"кнопка ↻ по умолчанию в голове панели; panel(refresh=false) — без кнопки и без головы, шкалы и баннер на месте (получено {got['refresh_panel']})")
rb = got["refresh_button"]
check(rb["ok"] == [True, False, False, True, True],
      f"subscriptionRefreshHtml: кнопка со значком, знает аккаунт, не крутится и не заблокирована (получено {rb['ok']})")
check(rb["busy"] == [True, True], "пока читается — крутится и заблокирована (повторный щелчок не плодит запросов)")
check(rb["failed"] is True, "после неудачного чтения кнопка есть: повторить можно (в панели сбоя её нет, на ступени пула — есть)")
check(rb["empty"] == "" and rb["none"] == "", "negative: нечего перечитывать — ни ответа, ни ошибки, ни записи — кнопки нет")
check(rb["quoted"] is True, "идентификатор в атрибуте экранирован")
check(rb["panelSame"] is True, "одна кнопка на оба места: панель вставляет ту же разметку, что и ступень пула")
check(got["refresh_words"] == [True, True, True, True, False],
      f"подсказка кнопки ↻ говорит, что она только читает («Re-read … changes nothing»), а не «Refresh»: слово переведено, не равно старому, стоит и в title, и в aria-label (получено {got['refresh_words']})")

print("два порога шага на полосках (2026-10-11):")
row = got["row_two"]
check('class="sub-usage-switch switch" type="range" min="0" max="90" step="1" value="40" style="width:90%"' in row
      and 'class="sub-usage-switch stop" type="range" min="0" max="90" step="1" value="10" style="width:90%"' in row
      and row.count('data-pool-switch="p&lt;1&gt;" data-step-id="s&lt;1&gt;" data-window-seconds="18000"') == 2
      and 'data-level="switch" data-t="pool-switch"' in row and 'data-level="stop" data-t="pool-stop"' in row,
      "две ручки на полоске: ▼ переключение на 40 и ▲ стоп на 10, от 0 до потолка сервера, каждая знает окно, пул и шаг (экранированные)")
check('<b class="sub-usage-zone stop" style="width:10%"></b><b class="sub-usage-zone switch" style="left:10%;width:30%"></b>' in row,
      "под стопом — своя штриховка от левого края, между стопом и переключением — своя")
check('data-level-mark="switch" style="left:calc(40% + var(--level-thumb) * 0.556 + 3px)">switch at 40%<' in row
      and 'data-level-mark="stop" style="left:calc(10% + var(--level-thumb) * 0.889 + 3px)">stop at 10%<' in row and "is-off" not in row,
      "каждый порог подписан справа от своей ручки: ручка идёт по 90% полоски без своей ширины — подпись стоит у её правого края; "
      "знак — сама ручка, в словах его нет (2026-10-11: подписи стояли отдельной строкой у названия окна)")
track_at, meta_at = row.index('class="sub-usage-track'), row.index('class="sub-usage-meta"')
check(row.index('data-level-mark="switch"') > track_at and row.index('data-level-mark="stop"') > track_at
      and "sub-usage-levels" not in row and row.index('class="sub-usage-pct"') < track_at and meta_at < track_at,
      "negative: подписей порогов нет у названия окна — они внутри полоски, рядом с ручками")
check('aria-label="Switch level:' in row and 'aria-label="Stop level:' in row, "у каждой ручки — имя для экранного диктора и подсказка")
same = got["row_same"]
check('data-level-mark="switch" style="left:calc(20% + var(--level-thumb) * 0.778 + 3px)" hidden>' in same
      and 'data-level-mark="stop" style="left:calc(20% + var(--level-thumb) * 0.778 + 3px)">stop at 20%<' in same
      and 'class="sub-usage-switch switch is-off"' in same and 'style="left:20%;width:0%"' in same,
      "переключение на стопе ничего не меняет: его подпись скрыта, ручка бледная — но стоит на месте, её можно тянуть")
check('class="sub-usage-switch switch is-off" type="range" min="0" max="90" step="1" value="30"' in got["row_below"],
      "переключение ниже стопа рисуется на стопе")
off = got["row_off"]
check(off.count('value="0"') == 2 and off.count("is-off") == 2 and 'style="width:0%"' in off and off.count(" hidden>") == 2,
      "порогов нет — обе ручки бледные в начале полоски, подписи скрыты, штриховки нет")
check(all("sub-usage-switch" not in got[k] for k in ("row_nolen", "row_nomax", "row_nostep")),
      "negative: окно без длины, без потолка сервера или полоска не шага — ручек нет вовсе (настройка, которая ничего не делает, не рисуется)")
check(got["row_over"].count('value="90"') == 2, "порог выше потолка рисуется на потолке, а не за полоской")
check(got["preview_switch"] == ["10", "45", "10%", "10%", "35%", "switch at 45%", "stop at 10%", "", "",
                                ["calc(45% + var(--level-thumb) * 0.5 + 3px)", ""], ["calc(10% + var(--level-thumb) * 0.889 + 3px)", ""]],
      f"тянут переключение — сдвигается его штриховка и подпись, подпись едет за ручкой (получено {got['preview_switch']})")
check(got["preview_stop_pushes"] == ["50", "50", "50%", "50%", "0%", None, "stop at 50%", "is-off", "",
                                     ["calc(50% + var(--level-thumb) * 0.444 + 3px)", ""], ["calc(50% + var(--level-thumb) * 0.444 + 3px)", ""]],
      f"стоп выше переключения толкает его вверх; подпись переключения прячется (получено {got['preview_stop_pushes']})")
check(got["preview_switch_rests"] == ["20", "20", "20%", "20%", "0%", None, "stop at 20%", "is-off", "",
                                      ["calc(20% + var(--level-thumb) * 0.778 + 3px)", ""], ["calc(20% + var(--level-thumb) * 0.778 + 3px)", ""]],
      f"переключение ниже стопа встаёт на стоп (получено {got['preview_switch_rests']})")
check(got["preview_no_stop"] == ["0", "40", "0%", "0%", "40%", "switch at 40%", None, "", "is-off",
                                 ["calc(40% + var(--level-thumb) * 0.556 + 3px)", ""], ["calc(0% + var(--level-thumb) * 1 + 3px)", ""]],
      f"стоп на нуле — стопа нет: ручка бледная, подпись скрыта (получено {got['preview_no_stop']})")
check(got["preview_past_middle"][9] == ["", "calc(28% + var(--level-thumb) * 0.8 + 3px)"]
      and got["preview_past_middle"][10] == ["calc(10% + var(--level-thumb) * 0.889 + 3px)", ""],
      f"ручку утянули за середину — подпись переходит налево от неё, а не уезжает за конец полоски на время сброса (получено {got['preview_past_middle'][9:]})")
past = got["row_past_middle"]
check('data-level-mark="switch" style="right:calc(28% + var(--level-thumb) * 0.8 + 3px)">switch at 72%<' in past
      and 'data-level-mark="stop" style="right:calc(49% + var(--level-thumb) * 0.567 + 3px)">stop at 51%<' in past,
      "за серединой полоски подпись стоит слева от ручки — так рисуется и сразу; negative: на 50% и ниже — справа (пины выше)")
check(got["legend"] == [True, False], "под полосками шага — строка, что значат ⟦threshold-switch⟧ и ⟦threshold-stop⟧; у полосок не шага её нет")
signs = got["signs"]
check(signs == {"switch": "⟦threshold-switch⟧", "stop": "⟦threshold-stop⟧"},
      f"знаки порогов — треугольники: ▼ переключение, ▲ стоп (владелец, 2026-10-12, вместо эмодзи) (получено {signs})")
check(got["legend_html"] == ('<span class="sub-usage-sign switch" aria-hidden="true">⟦threshold-switch⟧</span> switch: from this much left, requests go to '
                             'the next steps first · <span class="sub-usage-sign stop" aria-hidden="true">⟦threshold-stop⟧</span> stop: from this much left, '
                             'the step does not serve'),
      f"в строке-пояснении знаки — в цветах своих ручек, слова — языка (получено {got['legend_html']!r})")
import glob, re, urllib.parse
legends = {path.split("/")[-1]: re.search(r'^  poolLevelsLegend: "(.*)",$', open(path, encoding="utf-8").read(), re.M).group(1)
           for path in sorted(glob.glob(str(ROOT / "static/js/i18n/*.js")))}
check(all(v.startswith("[[threshold-switch|▽]] ") and " [[threshold-stop|△]] " in v for v in legends.values()),
      "строка-пояснение на всех 6 языках называет пороги теми же знаками, что подписи у шкалы")
css = urllib.parse.unquote((ROOT / "static/css/modals.css").read_text(encoding="utf-8"))
thumbs = {level: re.search(r"\.sub-usage-switch\." + level + r"::-webkit-slider-thumb \{[^}]*url\(\"([^\"]+)\"\)", css) for level in signs}
tokens = dict(re.findall(r"--level-(stop|switch): (#[0-9a-f]{6});", css))
shapes = {}
for level, found in thumbs.items():
    poly = re.search(r"<polygon points='([^']+)' fill='(#[0-9a-f]{6})'", found.group(1)) if found else None
    pts = [tuple(float(v) for v in xy.split(",")) for xy in poly.group(1).split()] if poly else []
    apex = min(pts, key=lambda xy: abs(xy[0] - 8)) if pts else None
    base = [xy[1] for xy in pts if xy != apex]
    shapes[level] = (poly.group(2) if poly else None,
                     ("down" if apex[1] > max(base) else "up" if apex[1] < min(base) else "?") if apex and base else None)
check(tokens == {"stop": "#ef4444", "switch": "#eab308"} and shapes == {"switch": (tokens.get("switch"), "down"), "stop": (tokens.get("stop"), "up")},
      f"ручка на шкале — треугольник цвета своего порога: ▼ жёлтый над полоской, ▲ красный под ней; его заливка — тот же цвет, "
      f"что у штриховки, подписи и знака в строке-пояснении (--level-*) (получено {tokens}, {shapes})")
moz = {level: re.search(r"\.sub-usage-switch\." + level + r"::-moz-range-thumb \{[^}]*url\(\"([^\"]+)\"\)", css) for level in signs}
check(all(moz[level] and thumbs[level] and moz[level].group(1) == thumbs[level].group(1) for level in signs),
      "в Firefox ручки — те же картинки")
thumb_rule = re.search(r"\.sub-usage-switch::-webkit-slider-thumb \{([^}]*)\}", css).group(1)
check(re.search(r"\.sub-usage-track \{[^}]*--level-thumb: 16px;", css) is not None and "width: var(--level-thumb);" in thumb_rule
      and "height: var(--level-thumb);" in thumb_rule,
      "ширина ручки сказана один раз (--level-thumb) — по ней и ручка, и место подписи; negative: числа 16px в правиле ручки нет")
areas = {name: re.search(r"^\.pool-step \.sub-usage-" + name + r" \{ grid-area: ([^;]+);", css, re.M) for name in ("label", "track", "resets", "pct")}
check({k: v.group(1) if v else None for k, v in areas.items()} == {"label": "1 / 1", "track": "1 / 2", "resets": "1 / 3", "pct": "1 / 4"},
      f"полоска шага — одна строка: название слева, полоска, справа сброс и остаток (2026-10-11, компактнее) (получено {areas})")
panel = re.search(r"^\.pool-step > \.sub-usage-panel \{([^}]*)\}", css, re.M)
row = re.search(r"^\.pool-step \.sub-usage-row \{([^}]*)\}", css, re.M)
check(panel is not None and "grid-template-columns: max-content minmax(0, 1fr) max-content max-content;" in panel.group(1)
      and row is not None and "grid-template-columns: subgrid;" in row.group(1)
      and re.search(r"^\.pool-step \.sub-usage-resets \{[^}]*justify-self: end;", css, re.M) is not None,
      "полоски шага — на одной сетке панели: названия в одном столбце, каждая полоска начинается и кончается в одном месте, "
      "время сброса — у одного края (2026-10-11, аккуратнее); negative: у строки своей сетки нет — иначе длина полоски "
      "зависела бы от длины названия и времени сброса")
kept = got["banner_kept"]
check(kept.startswith('<div class="sub-usage-banner reserve" data-t="sub-usage-banner">⟦fallback⟧ 5h limit: 15% left, the switch level is 20%. Until Mar 15'),
      f"шаг ниже переключения — своя плашка: окно, остаток, порог и до какого срока пул шлёт сначала в следующие шаги (получено {kept[:140]!r})")
stopped = got["banner_stopped"]
check(stopped.startswith('<div class="sub-usage-banner stop" data-t="sub-usage-banner">⟦stop⟧ 5h limit: 15% left, the stop level is 20%. The step does not serve until Mar 15'),
      f"шаг на стопе — плашка стопа, она важнее плашки переключения (получено {stopped[:140]!r})")
check(got["banner_kept_blocked"].startswith('<div class="sub-usage-banner blocked"'),
      "OpenAI уже отказывает — главная плашка его, не наша")
check(got["banner_kept_noreset"] == "", "negative: у вердикта нет срока — плашки нет (не знаем до когда — не пишем)")
check(got["banner_no_step"] == "", "negative: старое поле учётки (reserveKept) больше ничего не рисует — уровень у шага, а не у учётки")
check(got["saved_model"] == {"accountId": "sub", "model": "gpt-6-sol", "level": "switch", "windowSeconds": 604800, "pct": 20},
      f"ручка модели (Маршрутизация, 1.3.486) сохраняет уровень модели — аккаунт и модель, без пула и строки (получено {got['saved_model']})")
rm = got["row_model"]
check(rm.count('data-level-account="sub&lt;1&gt;" data-level-model="gpt&lt;1&gt;" data-window-seconds="18000"') == 2
      and "data-pool-switch" not in rm and "data-step-id" not in rm,
      "две ручки модели называют аккаунт и модель (экранированные); negative: ни пула, ни строки у них нет")
applied, sent_body, method = got["saved"]
check(applied == [{"pools": ["after"]}] and sent_body == {"poolId": "work", "stepId": "sub", "level": "stop", "windowSeconds": 18000, "pct": 30}
      and method == "POST",
      f"отпустили — ушёл POST с пулом, шагом, порогом ручки, окном и процентом, доска нарисована из ответа сервера (получено {got['saved']})")
for name in ("api", "local"):
    refused, taken = got["prices"][name]
    check(refused[0].startswith("The caravan did not read its settings file admin.json: the file is empty.") and refused[1:] == [0, [3, 4]],
          f"Н103: цену ({name}) Караван не взял — сказаны слова отказа, введённое осталось в поле, цифры не перечитаны (получено {refused})")
    check(taken == ["", 1, [None, None]], f"negative: взял — слов нет, цифры перечитаны, поле снова показывает цену Каравана (получено {taken})")
check(got["saved_failed"][0] == [] and got["saved_failed"][1].startswith("The level was not saved: "),
      f"negative: сохранение не удалось — сказано, ответа нет и доска не подменена (получено {got['saved_failed']})")
check(got["drag"] == [True, False, 1, 0, 0],
      f"флаг перетаскивания снимается на отпускании, отложенная перерисовка — один раз, слушатели убраны (получено {got['drag']})")
check(got["drag_cancel_no_defer"] == [False, 1],
      "отмена жеста тоже снимает флаг; перерисовки не просили — её и нет")

print("the limits drawn small (1.3.541; Routing's account card):")
mt = got["meters"]
two = mt["two"]
check(two.count('<div class="sub-meter" ') == 2 and two.count('class="sub-meters"') == 1 and 'data-t="sub-meters"' in two and "sub-usage-row" not in two,
      "два окна — две строки-шкалы в одной сетке, высоких строк нет")
check('<span class="sub-meter-label">5H</span><span class="sub-meter-bar"><i class="sub-meter-fill" style="width:49%;background:#f59e0b"></i>'
      '<i class="sub-meter-stop" data-t="sub-meter-stop" style="left:10%" title="stop at 10%"></i><i class="sub-meter-stop" data-t="sub-meter-stop" style="left:20%" title="stop at 20%"></i>'
      '</span><span class="sub-meter-pct">49%</span>' in two,
      "5H: подпись, полоска с заливкой по остатку (49% — янтарная) и по красной риске на каждом уровне остановки моделей карточки, проценты")
check('<span class="sub-meter-label">WEEKLY</span><span class="sub-meter-bar"><i class="sub-meter-fill" style="width:89%;background:#22c55e"></i>'
      '<i class="sub-meter-stop" data-t="sub-meter-stop" style="left:10%" title="stop at 10%"></i></span><span class="sub-meter-pct">89%</span>' in two,
      "WEEKLY: свои уровни, у каждого окна — только его (окно распознаётся по длине в секундах)")
check('role="meter" aria-label="5H 49% left · resets ' in two and 'aria-valuemin="0" aria-valuemax="100" aria-valuenow="49"' in two and 'aria-valuenow="89"' in two,
      "для чтеца с экрана окно — «meter» с остатком, как в подсказке: одной строкой «5H 49% left · resets …» (issue #81: сказано, что это остаток)")
check(re.search(r'title="5H 49% left · resets [^"]*Mar[^"]*15[^"]*"', two) is not None and 'class="sub-usage-panel sub-meters-panel"' in two,
      "когда сбрасывается окно — в подсказке шкалы, одной строкой с остатком; панель — та же, что у высоких полосок (читаются её правила)")
check('class="sub-meters single"' in mt["one"] and mt["one"].count('<div class="sub-meter" ') == 1 and "sub-meter-stop" not in mt["one"],
      "одно окно — на всю ширину («single»); negative: уровней не дали — рисок нет")
check("sub-meter-stop" not in mt["nolen"],
      "negative: окно без длины в секундах рисок не получает, что бы ни дали: уровень на безымянном окне — настройка, которая ничего не делает")
unk = mt["unknown"]
check(unk.count('role="img" aria-label="') == 4 and "aria-valuenow" not in unk and 'aria-label="5H: unknown"' in unk,
      "negative: без числа — не «meter» с нулём (экранный чтец прочёл бы «0»), а картинка «5H: unknown»")
check(unk.count('<span class="sub-meter-pct">—</span>') == 4 and "sub-meter-fill" not in unk and unk.count('data-t-state="unknown"') == 4 and unk.count('data-t-state="known"') == 0,
      "negative: чтение не назвало остаток (null, undefined, пусто, не число) — прочерк и пустая полоска, а не красный «0%», который читается как «ничего не осталось»")
tones = {label: (width, color) for label, width, color in re.findall(r'data-t-id="(\w)"[^>]*>.*?style="width:(\d+%);background:(#\w+)"', mt["tones"])}
check(tones == {"A": ("60%", "#22c55e"), "B": ("30%", "#f59e0b"), "C": ("14%", "#ef4444"), "D": ("51%", "#22c55e"), "E": ("15%", "#ef4444"), "F": ("100%", "#22c55e"), "G": ("0%", "#ef4444"), "H": ("50%", "#f59e0b")},
      f"тон полоски — правило высоких: строго больше 50% зелёная (на 50 — янтарная), строго больше 15% янтарная (на 15 — красная), иначе красная; остаток сжат до 0–100 (получено {tones})")
check('<div class="sub-usage-credits"><span>' in mt["credits"] and "<strong>12</strong>" in mt["credits"] and "sub-meters" not in mt["credits"].replace("sub-meters-panel", ""),
      "кредиты без окон — строка кредитов, сетки шкал нет")
bl = mt["blocked"]
check('data-t="sub-usage-banner"' in bl and bl.index("sub-usage-banner") < bl.index('class="sub-meters'),
      "слово провайдера «лимит исчерпан» — над шкалами, как над высокими (его видно первым)")
check(mt["empty"] == "" and mt["never"] == "" and mt["notread"] == "",
      "negative: ни окон, ни кредитов; не читали; чтение пришло «не ok» — карточке нечего рисовать")
check('class="sub-usage-panel sub-meters-panel refreshing" aria-busy="true"' in mt["busy"] and "sub-meter-fill" in mt["busy"],
      "перечитывается — шкалы остаются как были и помечены (бежит огонёк), а не пропадают")
check(mt["sameNotes"] == [True, True, True],
      "первое чтение и сбой читаются теми же строками, что на высокой панели (одна разметка в одном месте), а не своими")
check('<span class="sub-usage-pct">—</span>' in mt["tall_unknown"] and "<i style=" not in mt["tall_unknown"] and "0%" not in mt["tall_unknown"],
      "высокая строка того же чтения — тоже прочерк (карточка и полоса не расходятся: одно правило остатка)")

print("30 дней через караван:")
check(got["compact"] == ["0", "999", "1K", "1.5K", "360M", "1B", "12.3B", "0"],
      f"числа коротко и одинаково на любом языке; граница 1000 → 1K; пусто — 0 (got {got['compact']})")
sp = got["spend"]
check("5.4K" in sp["api"] and "360M" in sp["api"] and "≈ $699 at API prices" in sp["api"] and "GPT-5.6-TERRA" not in sp["api"]
      and '<div class="spend-line"' in sp["api"],
      "одна строка — запросы, токены и «≈ $699 по ценам API»; модели в ней не перечисляются")
check(all("data-spend-toggle" not in v and "aria-expanded" not in v and "GPT-5.6-TERRA" not in v for v in (sp["api"], sp["sub"], sp["asked"])),
      "defect-history (оператор, 2026-09-27: «зачем строки дублировать»): разбивки по щелчку нет — доля каждой модели "
      "стоит в её строке в списке моделей; negative: и по-старому (open) она не раскрывается")
check("The subscription covers this" in sp["sub"] and "The subscription covers this" not in sp["api"],
      "у подписки подсказка строки говорит, чья это цена (подписка это покрывает); negative: у ключа API — нет")
check(sp["of"] == "GPT-5.6-TERRA" and sp["ofNone"] is None,
      "строки моделей читают запись аккаунта; negative: трафика не было — null, а не пустая запись")
check(sp["none"] == "", "negative: трафика не было — строки нет")
check("0 req · 0 tok" in sp["zero"] and "30 days via the caravan" in sp["zero"] and sp["zeroOwn"] is True,
      "где строка — всё, что есть (складка аккаунта в Маршрутизации), месяц без трафика сказан нулём, когда расход прочитан; "
      "negative: у аккаунта с трафиком строка та же")
check(got["spend_unread"] == "", "negative: расход ещё не прочитан — нуля нет: не знаем, а не «ничего»")
check(sp["cost"] == ["$699", "$0", "$1,234,567", "$0.40", "$0", "$0", "$12.50", "<$0.01", "$0.01", "$12", "$100", "$100", "$0.07", "$1.22"],
      f"сумма пишется одним способом (1.3.585) — от ста долларов целые, тысячи через запятую; меньше ста — с центами, без «.00»; "
      f"нет записи — $0, не NaN; больше нуля, но меньше половины цента — «<$0.01», не $0 (got {sp['cost']}). Оператор сверял строку с Console, "
      "где центы: «≈ $0» при расходе $0.07 читалось как «ничего не потрачено»")
check("≈ $699 at API prices" in sp["api"], "строка расхода берёт сумму у того же правила")

print("issue #79: неизвестная цена — не ноль:")
up79 = got["unpriced"]
check("API price unknown: qwen4-max-preview" in up79["all"] and 'data-t="spend-cost" data-t-state="unknown"' in up79["all"]
      and 'class="spend-line-cost unpriced"' in up79["all"] and "≈ $0" not in up79["all"] and "7K req · 1.9B tok" in up79["all"],
      "весь месяц в модель без цены в таблице: «цена API неизвестна» и какой модели её нет; negative: не «≈ $0 at API prices»")
check("7000 requests went to models with no API price in the price table" in up79["all"],
      "подсказка строки говорит, сколько запросов без цены и что их стоимости в сумме нет")
check("≈ $12.40 at API prices, without qwen4-max-preview: price unknown" in up79["mixed"] and 'data-t-state="partly"' in up79["mixed"]
      and "gpt-x" not in up79["mixed"],
      "часть запросов без цены: сумма тех, что с ценой, и названа модель, которой в сумме нет; negative: модель с ценой не названа")
check("≈ $0 at API prices" in up79["free"] and 'data-t-state="priced"' in up79["free"] and "unpriced" not in up79["free"]
      and "price unknown" not in up79["free"],
      "negative: цена известна, а запросы ничего не стоили (нет токенов) — это настоящий ноль, и он так и сказан")
check(up79["unnamed"]["text"] == "API price unknown: 1.2K req" and up79["unnamed"]["state"] == "unknown"
      and up79["noRows"]["text"] == "API price unknown: 5 req",
      f"контроллер не назвал модель — сказано, сколько запросов без цены, а не ноль (got {up79['unnamed']['text']!r}, {up79['noRows']['text']!r})")

print("issue #80: можно ли слать сейчас:")
v80 = got["verdict"]
check(v80["refused"] == {"known": True, "refused": True, "until": "2031-03-17T20:11:00Z"},
      f"OpenAI отказывает: вердикт и момент — сброс первого израсходованного окна (got {v80['refused']})")
check(v80["open"] == {"known": True, "refused": False, "until": ""} and v80["counterOnly"]["refused"] is False,
      "negative: OpenAI не отказывает — можно; счётчик на 0%, а отказа ещё нет — тоже можно (янтарная плашка говорит своё)")
check(v80["noWindow"] == {"known": True, "refused": True, "until": ""} and v80["reserveOnly"]["until"] == "",
      "отказ без израсходованного окна — без момента, не выдуманный; окно резерва моментом отказа не считается")
check(v80["unread"]["known"] is False and v80["failed"]["known"] is False and v80["unread"]["refused"] is False,
      "negative: не прочитано или чтение упало — «не знаю», а не «можно» и не «нельзя»")
check(v80["cached"]["refused"] is True and v80["never"]["known"] is False,
      "вердикт аккаунта читается из его последнего чтения; negative: аккаунт не читали — не знаю")
check("⟦blocked⟧ OpenAI refuses requests (429)</button>" in got["banner_undated"] and "until" not in got["banner_undated"],
      "dated: false — плашка одной короткой строкой без момента: момент говорит статус карточки")
check("⟦blocked⟧ OpenAI refuses requests (429)</button>" in got["banner_no_moment"] and "until" not in got["banner_no_moment"],
      "negative: отказ без момента — без «until» и пустоты после него")
check("OpenAI refuses requests (429)</button>" in got["panel_undated"] and f"until {got['panel_moment']}</button>" in got["panel_dated"],
      "панель передаёт dated плашке: без момента там, где его говорит статус, с моментом — по умолчанию")

print("issue #81: проценты лимитов подписаны:")
l81 = got["left"]
check(">100% left</span>" in l81["full"] and "color:#22c55e" in l81["full"] and 'title="What is left of this window by OpenAI' in l81["full"],
      "100% подписано «left» — это остаток, зелёный по смыслу подписи, с подсказкой")
check(">0% left</span>" in l81["none"] and "color:#ef4444" in l81["none"],
      "0% — «0% left», красный: не осталось ничего")
check("left" not in l81["unknown"] and '<span class="sub-usage-pct">—</span>' in l81["unknown"],
      "negative: остаток не сказан — прочерк, без «left» и без нуля")

print("ошибки облака за 24ч (issue #9):")
up = got["upstream"]
check(up["compact"].startswith('<div class="cloud-api-issues upstream">') and "all-resolved" not in up["compact"],
      f"есть невосстановленные ошибки — блок жёлтый (upstream, без all-resolved), получен {up['compact'][:80]!r}")
check("⟦warn⟧" in up["compact"] and ": 28" in up["compact"],
      "строка говорит ⚠ и сумму ошибок по всем записям (25+3=28), а не число записей")
check('data-upstream-fold="acc-live"' in up["compact"] and 'aria-expanded="false"' in up["compact"] and "⟦right⟧" in up["compact"],
      "по умолчанию строка сложена: кнопка с data-upstream-fold, aria-expanded=false и caret ⟦right⟧")
check(re.search(r'<div class="cloud-api-issue[ "]', up["compact"]) is None,
      "negative: список в сложенной строке НЕ рисуется — компактно, как просил владелец")
check(up["compact"].endswith("</button></div>") and up["recovered"].endswith("</button></div>"),
      "сложенная строка — только кнопка: ни пустого списка, ни зарезервированной под него второй строки (issue #54)")
check(up["recovered"].startswith('<div class="cloud-api-issues upstream all-resolved">') and "⟦done⟧" in up["recovered"]
      and ": 4" in up["recovered"] and "· recovered" in up["recovered"] and "⟦warn⟧" not in up["recovered"],
      f"все ошибки восстановились — блок зелёный (all-resolved), ✓ и «recovered», без ⚠ (получено {up['recovered'][:110]!r})")
check(re.search(r'<div class="cloud-api-issue[ "]', up["recovered"]) is None, "negative: и зелёная строка по умолчанию сложена")
check(up["empty"] == "" and up["unread"] == "", "negative: ошибок нет или ещё не читали — блока нет вовсе")
check('data-upstream-fold="a&quot;q"' in up["quoted"], "имя аккаунта в кнопке экранировано")
op = got["upstream_open"]
check('aria-expanded="true"' in op and "⟦down⟧" in op and "qwen3-max" in op and "×25" in op and "429" in op,
      "щелчок разворачивает список: aria-expanded=true, caret ▾, модель, код и счёт каждой записи")
check("–" in op, "ошибка длилась больше 90 секунд — сказано время начала и конца, а не один штамп")
check('class="cloud-api-issue is-resolved"' in op and "&lt;b&gt;x&lt;/b&gt;" in op and "&lt;died&gt;" in op and "<b>x</b>" not in op,
      "восстановившаяся запись помечена is-resolved; модель и текст ошибки экранированы")
check("is-resolved-note" not in op,
      "negative: восстановилась только часть записей — общей строки «восстановилось» нет, она для случая, когда восстановилось всё")
check(got["upstream_toggle"] == [True, False, True, []],
      f"toggle разворачивает и складывает обратно, сложенная строка та же; складка живёт в ui.upstreamErrorsOpen (получено {got['upstream_toggle']})")
ro = got["upstream_recovered_open"]
check("gpt-6" in ro and "recovered — 120 requests succeeded since" in ro and "all-resolved" in ro,
      "зелёный блок тоже разворачивается: список и строка восстановления на месте")

print("скорость облачной модели (issue #30):")
sp = got["speed"]
check(got["speed_unread"] == "", "negative: замер ещё не прочитан — строки нет: не знаем, а не «0 ток/с»")
check(sp["line"] == '<span class="cloud-model-speed" data-t="cloud-model-speed" title="Measured by the proxy: median of the last 24h, 3 requests">≈ 42.5 tok/s · first token 380 ms</span>',
      f"тихая строка: медиана скорости и первый токен, в подсказке — чей замер, окно и сколько запросов за ним (получено {sp['line']!r})")
check("≈ 10.0 tok/s" in sp["noTtft"] and "first token" not in sp["noTtft"],
      "negative: первый токен не замерен — сказано только скорость, времени нет (не выдумано)")
check(sp["zero"] == "" and sp["unknown"] == "" and sp["ofZero"] is None,
      "negative: скорость 0 или модель не замерена — строки нет вовсе, ноль не рисуется как скорость")
check("<b>" not in sp["evil"] and "≈ 5.3 tok/s" in sp["evil"] and "13 ms" in sp["evil"],
      f"имя модели с HTML ищется как есть и в строку не попадает; числа округлены (получено {sp['evil']!r})")
check(sp["of"] == 42.5 and sp["window"] == 24 and sp["asked"] == ["/api/token-history?group=model&range=24h"],
      f"один запрос на все модели: group=model и окно из одной константы (получено {sp['asked']})")
check(got["speed_ttl"] == 0, "negative: повторный зов в пределах TTL второго запроса не шлёт")
check(got["speed_failed_keeps"] == sp["line"],
      "сбой чтения не стирает прошлый замер: строка остаётся как была, а не пропадает до перезагрузки")

print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail: print("  - " + m)
    sys.exit(1)
print("js usage-stats OK: настоящий модуль в node, деньги и токены значениями")
