#!/usr/bin/env python3
"""Snapshot of the QwenCloud cabinet readings in static/js/usage-stats.js — the plan's credits
and the night discounts.

What is pinned by VALUE here: the night countdown (a window that wraps midnight, the provider's
UTC+8 shift, the exact second the discount starts and ends), the credits drawn as absolute
figures ("199,420 / 200,000") and never as a guessed percentage, the sign-in states (no session,
expired session, no data) each said in its own words with the ↻ that re-reads them, the wire the
readings go on (one ask a minute, a failed ask waits the same minute, a force re-reads), and the
countdown ticker that updates its own nodes once a second and stops when none stand.

The module is loaded into node FOR REAL (scripts/_js_harness.mjs); i18n is real too. The clock is
frozen at 2026-11-11T15:00:00Z (23:00 in the provider's night) so the countdowns are exact; the
cooldowns are driven by moving the frozen clock, not by waiting.

Run: python3 scripts/test_js_cabinet.py
"""
import json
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
import { pathToFileURL } from "node:url";
const m = await import(pathToFileURL(process.env.JS_ROOT + "/usage-stats.js").href);
const out = {};

// ── the countdown, pure: minutes of the provider's day, its shift from UTC, midnight wrapped ──
const W = { start: 1320, end: 480 };  // 22:00–08:00
const at = (s) => new Date(s);
out.countdown = [
  m.nightCountdown(W, 8, at("2026-11-11T16:00:00Z")),   // 00:00 local — night stands, 8h to its end
  m.nightCountdown(W, 8, at("2026-11-11T15:00:00Z")),   // 23:00 — 9h
  m.nightCountdown(W, 8, at("2026-11-11T13:30:00Z")),   // 21:30 — half an hour to the start
  m.nightCountdown(W, 8, at("2026-11-11T23:30:00Z")),   // 07:30 — half an hour to the end
  m.nightCountdown(W, 8, at("2026-11-11T14:00:00Z")),   // 22:00 sharp — the start second is active
  m.nightCountdown(W, 8, at("2026-11-12T00:00:00Z")),   // 08:00 sharp — the end second is not
  m.nightCountdown({ start: 540, end: 1020 }, 8, at("2026-11-11T04:00:00Z")),  // a day window, 12:00 local
  m.nightCountdown({ start: 540, end: 1020 }, 8, at("2026-11-11T00:00:00Z")),  // 08:00 local, an hour to it
  m.nightCountdown({ start: 600, end: 600 }, 8, at("2026-11-11T02:00:00Z")),   // empty window, the start second — a day, not 0
  m.nightCountdown(W, 0, at("2026-11-11T22:00:00Z")),   // no shift: 22:00 UTC is the start
  m.nightCountdown(W, -5, at("2026-11-12T03:00:00Z")),  // a negative shift wraps the day too
  m.nightCountdown(null, 8, at("2026-11-11T12:00:00Z")),
  m.nightCountdown({}, 8, at("2026-11-11T12:00:00Z")),
  m.nightCountdown({ start: "abc", end: 480 }, 8, at("2026-11-11T12:00:00Z")),
];
out.duration = [32400, 1800, 59, 3661, 0, 86399, null, NaN, -5].map(m.nightDuration);

// ── the clock frozen: 23:00 of the provider's night; the cooldowns move it, not the wait ──
const RealDate = Date;
let fixedNow = RealDate.parse("2026-11-11T15:00:00Z");
class FrozenDate extends RealDate {
  constructor(...args) { if (args.length === 0) super(fixedNow); else super(...args); }
  static now() { return fixedNow; }
}
globalThis.Date = FrozenDate;
const settle = () => new Promise((r) => setImmediate(r));
const callsOf = (p) => globalThis.__fetchCalls.filter((c) => c.path === p).length;
// The ticker's interval is recorded, not waited out: the probe drives its callback by hand, so the
// tick's period, its work and its self-stop are pinned by value with no wall clock in the test.
const intervals = [];
globalThis.setInterval = (fn, ms) => { intervals.push({ fn, ms, cleared: false }); return intervals.length; };
globalThis.clearInterval = (id) => { if (id && intervals[id - 1]) intervals[id - 1].cleared = true; };

// ── the credits as the cabinet states them ──
const READING = { ok: true, limits: [
  { label: "Monthly credits", remainingPct: 99.71, remaining: 199420, total: 200000, resetsAt: "2026-12-11T16:00:00Z" },
  { label: "5h credits", remainingPct: 60, remaining: 7200, total: 12000, resetsAt: "2026-11-11T23:26:40Z", windowSeconds: 18000 },
], session: { email: "owner@icloud.com", expiresAt: 1797004800 }, fetchedAt: 1762900000 };
const put = (id, data, extra = {}) => m.cabinetCreditsCache.set(id, { data, fetchedAt: fixedNow, ...extra });
put("q2", READING);
put("q-out", { ok: false, needLogin: true });
put("q-exp", { ok: false, needLogin: true, sessionExpired: true });
put("q-empty", { ok: true, limits: [] });
put("q-pct", { ok: true, limits: [{ label: "Monthly credits", remainingPct: 99.71, resetsAt: "2026-12-11T16:00:00Z" }] });
put("q-zero-total", { ok: true, limits: [{ label: "X", remainingPct: 50, remaining: 5, total: 0 }] });
put("q-no-remain", { ok: true, limits: [{ label: "X", remainingPct: 50, total: 100 }] });
put("q-blocked", { ok: true, limits: [{ label: "Monthly credits", remainingPct: 0, remaining: 0, total: 200000 }], limitReached: true, creditsInfo: { hasCredits: false }, upsell: null });
put("q-busy", READING, { loading: true });
m.cabinetCreditsCache.set("q-failed", { data: null, error: "Error: boom", fetchedAt: fixedNow });
m.cabinetCreditsCache.set("q-notread", { data: { ok: false }, fetchedAt: fixedNow });
m.cabinetCreditsCache.set("q-first", { data: null, fetchedAt: 0, loading: true });
out.cabinet = {
  full: m.cabinetCreditsHtml("q2"), out: m.cabinetCreditsHtml("q-out"), exp: m.cabinetCreditsHtml("q-exp"),
  empty: m.cabinetCreditsHtml("q-empty"), pct: m.cabinetCreditsHtml("q-pct"),
  zeroTotal: m.cabinetCreditsHtml("q-zero-total"), noRemain: m.cabinetCreditsHtml("q-no-remain"),
  blocked: m.cabinetCreditsHtml("q-blocked"), busy: m.cabinetCreditsHtml("q-busy"),
  failed: m.cabinetCreditsHtml("q-failed"), notread: m.cabinetCreditsHtml("q-notread"),
  first: m.cabinetCreditsHtml("q-first"), never: m.cabinetCreditsHtml("never"),
  refresh: [m.cabinetRefreshHtml("q2"), m.cabinetRefreshHtml("q-out"), m.cabinetRefreshHtml("q-failed"),
            m.cabinetRefreshHtml("never"), m.cabinetRefreshHtml("q-busy")],
};

// ── the wire: good data held, a force re-reads, a failure waits a minute ──
const P1 = "/api/cloud-accounts/cabinet-credits?id=wire1";
globalThis.__fetchReply[P1] = READING;
await m.fetchCabinetCredits("wire1");
const n1 = callsOf(P1);
await m.fetchCabinetCredits("wire1");
const n2 = callsOf(P1);
await m.fetchCabinetCredits("wire1", { force: true });
out.wire = { n1, n2, n3: callsOf(P1), data: m.cabinetCreditsCache.get("wire1").data,
  loading: m.cabinetCreditsCache.get("wire1").loading, fetchedAt: m.cabinetCreditsCache.get("wire1").fetchedAt };
const PENC = "/api/cloud-accounts/cabinet-credits?id=a%20b%26c";
globalThis.__fetchReply[PENC] = READING;
await m.fetchCabinetCredits("a b&c");
out.wireEncoded = callsOf(PENC);
const P2 = "/api/cloud-accounts/cabinet-credits?id=wire2";
globalThis.__fetchReply[P2] = { __status: 502, ok: false, error: "gateway gave up" };
await m.fetchCabinetCredits("wire2");
const failed = m.cabinetCreditsCache.get("wire2");
const c1 = callsOf(P2);
await m.fetchCabinetCredits("wire2");
const c2 = callsOf(P2);
fixedNow += 61000;
await m.fetchCabinetCredits("wire2");
out.wireFail = { error: failed.error, data: failed.data, c1, c2, c3: callsOf(P2), html: m.cabinetCreditsHtml("wire2") };
// the ↻ is the same call: the reading stays on the card while the new one is read
const before = callsOf(P1);
const did = m.refreshUsageReading("cabinet", "wire1");
const mid = m.cabinetCreditsCache.get("wire1");
out.refresh = { did, midLoading: mid.loading, midDataOk: mid.data?.ok ?? null,
  kept: m.cabinetCreditsHtml("wire1").includes("199,420") || m.cabinetCreditsHtml("wire1").includes("199420"),
  noKind: m.refreshUsageReading("sorcery", "wire1"), noId: m.refreshUsageReading("cabinet", "") };
await settle();
out.refreshAfter = { sent: callsOf(P1) - before, loading: m.cabinetCreditsCache.get("wire1").loading };

// ── the night listing: public, cached, its countdowns drawn on the browser's clock ──
const NIGHT = { ok: true, fetchedAt: 1762900000, tzOffsetHours: 8, window: { start: 1320, end: 480 }, models: [
  { id: "qwen3.8-max", name: "Qwen3.8-Max", percent: 50, badge: "50% Off Nights", allDay: false, window: { start: 1320, end: 480 } },
  { id: "qwen3.8-flash", name: "Qwen3.8-Flash", percent: 40, badge: "40% Off Nights", allDay: false, window: { start: 1320, end: 480 } },
  { id: "qwen3-coder", name: "Qwen3-Coder", percent: 80, badge: "Limited-Time 80% Off", allDay: true },
] };
const NP = "/api/cloud-accounts/qwen-night";
out.nightBefore = [m.qwenNightData === null, m.qwenNightHtml()];
globalThis.__fetchReply[NP] = NIGHT;
const firstAsk = m.fetchQwenNight();
out.nightLoading = m.qwenNightHtml();   // nothing read yet — the spinner, not an empty panel
await firstAsk;
const nq1 = callsOf(NP);
await m.fetchQwenNight();               // the cooldown holds
out.nightWire = { nq1, nq2: callsOf(NP), data: m.qwenNightData, fetchedAt: m.qwenNightFetchedAt };
fixedNow = RealDate.parse("2026-11-11T15:00:00Z");   // the countdowns are pinned at 23:00 of the provider's night
out.nightHtml = m.qwenNightHtml();
globalThis.__fetchReply[NP] = { ...NIGHT, stale: true, error: "provider unreachable" };
fixedNow += 122000;   // past the minute of the ask above, from the reset clock
await m.fetchQwenNight();
out.nightStale = m.qwenNightHtml();
globalThis.__fetchReply[NP] = { __status: 502, ok: false, error: "down" };
fixedNow += 61000;
await m.fetchQwenNight();
const nf = callsOf(NP);
await m.fetchQwenNight();               // a failed ask waits the same minute
out.nightFail = { html: m.qwenNightHtml(), dataOk: m.qwenNightData?.ok ?? null, stale: m.qwenNightData?.stale === true,
  cooldownHeld: callsOf(NP) === nf };
globalThis.__fetchReply[NP] = { ok: true, tzOffsetHours: 8, models: [] };
fixedNow += 61000;
await m.fetchQwenNight();
out.nightNone = m.qwenNightHtml();
globalThis.__fetchReply[NP] = { ok: false };
fixedNow += 61000;
await m.fetchQwenNight();
out.nightNotOk = m.qwenNightHtml();
globalThis.__fetchReply[NP] = { ok: true, tzOffsetHours: 8, models: [{ id: "x", name: "<script>alert(1)</script>", percent: 50, allDay: true }] };
fixedNow += 61000;
await m.fetchQwenNight();
out.nightEscape = m.qwenNightHtml();

// ── the ticker: its own nodes once a second, no redraw of the lane, and it stops when none stand ──
fixedNow = RealDate.parse("2026-11-11T15:00:00Z");   // the tick's words are pinned at 23:00 too
const mkNode = (start, end, tz) => {
  const cls = new Set(), rowCls = new Set();
  const row = { classList: { toggle: (c, on) => { if (on) rowCls.add(c); else rowCls.delete(c); } } };
  return { dataset: { start: String(start), end: String(end), tz: String(tz) }, textContent: "",
    classList: { toggle: (c, on) => { if (on) cls.add(c); else cls.delete(c); } }, closest: () => row, cls, rowCls };
};
const node = mkNode(1320, 480, 8);
let tickerNodes = [node];
const keepAll = document.querySelectorAll;
document.querySelectorAll = (sel) => (sel === "[data-night-countdown]" ? tickerNodes : keepAll(sel));
out.tickerOne = [intervals.length, intervals[0]?.ms ?? null];   // many renders above, one interval
m.startNightTicker();
m.startNightTicker();   // a second start must not stack a second interval
out.tickerStillOne = intervals.length;
intervals[0].fn();      // a tick, by hand
out.ticker = [node.textContent, [...node.cls], [...node.rowCls]];
tickerNodes = [];
intervals[0].fn();      // the empty tick stops the ticker
out.tickerCleared = intervals[0].cleared;
const node2 = mkNode(1320, 480, 8);
tickerNodes = [node2];
m.startNightTicker();   // new nodes start it again
out.tickerRestart = intervals.length;
intervals[1].fn();
out.tickerRestarted = node2.textContent;
document.querySelectorAll = keepAll;

""" + emit("out")

node = find_node()
if node is None:
    print("js cabinet: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
    sys.exit(0)
probe = ROOT / "scripts" / ".probe_cabinet.tmp.mjs"
probe.write_text(PROBE, encoding="utf-8")
try:
    env = {"JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "form,cloud,topology-render,polling",
           "PATH": "/usr/bin:/bin", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
    proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT, env=env, timeout=60)
finally:
    probe.unlink(missing_ok=True)
if proc.returncode != 0:
    print("js cabinet: FAILED — харнесс не отработал"); print(proc.stderr.strip()[:1200]); sys.exit(1)
got = json.loads(proc.stdout.strip().splitlines()[-1])
figures = lambda s: ("199,420 / 200,000" in s) or ("199420 / 200000" in s)
READING = {"ok": True, "limits": [
    {"label": "Monthly credits", "remainingPct": 99.71, "remaining": 199420, "total": 200000, "resetsAt": "2026-12-11T16:00:00Z"},
    {"label": "5h credits", "remainingPct": 60, "remaining": 7200, "total": 12000, "resetsAt": "2026-11-11T23:26:40Z", "windowSeconds": 18000},
], "session": {"email": "owner@icloud.com", "expiresAt": 1797004800}, "fetchedAt": 1762900000}

print("nightCountdown — окно 22:00–08:00 UTC+8:")
check(got["countdown"][:6] == [
    {"active": True, "seconds": 28800}, {"active": True, "seconds": 32400},
    {"active": False, "seconds": 1800}, {"active": True, "seconds": 1800},
    {"active": True, "seconds": 36000}, {"active": False, "seconds": 50400}],
    f"полночь перейдена: в 00:00 скидка стоит и кончится через 8 ч, в 23:00 — через 9 ч, в 21:30 начнётся через 30 мин, "
    f"в 07:30 кончится через 30 мин; 22:00 ровно — уже стоит, 08:00 ровно — уже нет (получено {got['countdown'][:6]})")
check(got["countdown"][6:8] == [{"active": True, "seconds": 18000}, {"active": False, "seconds": 3600}],
    f"дневное окно 09:00–17:00 без перехода полночи считается так же (получено {got['countdown'][6:8]})")
check(got["countdown"][8] == {"active": False, "seconds": 86400},
    f"negative: пустое окно (начало = конец) — сутки до следующего начала, не 0 (получено {got['countdown'][8]})")
check(got["countdown"][9:11] == [{"active": True, "seconds": 36000}, {"active": True, "seconds": 36000}],
    f"сдвиг часового пояса уважается: UTC+0 и отрицательный UTC−5 дают тот же местный час (получено {got['countdown'][9:11]})")
check(got["countdown"][11:] == [None, None, None],
    f"negative: окна нет, оно пустое или мусор — null, а не «скидка кончилась» (получено {got['countdown'][11:]})")
check(got["duration"] == ["9:00:00", "30:00", "0:59", "1:01:01", "0:00", "23:59:59", "0:00", "0:00", "0:00"],
    f"длительность: с часа — Ч:ММ:СС, ниже часа — М:СС, мусор и отрицательное — 0:00 (получено {got['duration']})")

print("cabinetCreditsHtml — кредиты плана:")
full = got["cabinet"]["full"]
check(figures(full) and ("7,200 / 12,000" in full or "7200 / 12000" in full),
    "остаток и всего — числами провайдера: «199,420 / 200,000» и «7,200 / 12,000», не процентом от догадки")
check(full.count("credit-meter") == 2 and 'class="sub-meters single"' in full and full.count('data-t-state="known"') == 2,
    "оба окна — кредитные мерки в один столбец: цифрам нужна вся ширина")
check("OpenAI" not in full and "sub-usage-banner" not in full,
    "negative: баннер OpenAI не звучит над чужими кредитами — это слова другого провайдера")
check('data-cabinet-refresh="q2"' in full and "99.71%" in full and "resets Dec 11 04:00 PM" in full and "resets 11:26 PM" in full,
    "процент и сброс остались в наведении, ↻ перечитывает кредиты")
check('aria-valuenow="99.71"' in full and 'aria-valuenow="60"' in full,
    "экранный чтец слышит остаток каждого окна")
check('data-t-state="signed-out"' in got["cabinet"]["out"] and "No cabinet session" in got["cabinet"]["out"]
      and 'data-cabinet-refresh="q-out"' in got["cabinet"]["out"],
    "сессии нет — сказано «войдите», и ↻ на месте: вход перечитается той же кнопкой")
check('data-t-state="expired"' in got["cabinet"]["exp"] and "session expired" in got["cabinet"]["exp"]
      and 'data-cabinet-refresh="q-exp"' in got["cabinet"]["exp"],
    "сессия истекла — сказано отдельно от «не входили», скидки при этом не пропадают (они ниже, без сессии)")
check('data-t-state="empty"' in got["cabinet"]["empty"] and "The cabinet named no credits yet" in got["cabinet"]["empty"],
    "чтение есть, кредитов нет — «пока не назвал», а не пустая панель и не нули")
check("99.71%" in got["cabinet"]["pct"] and "credit-meter" not in got["cabinet"]["pct"] and " / " not in got["cabinet"]["pct"],
    "negative: всего не названо — процент как раньше, без абсолютных цифр")
check("credit-meter" not in got["cabinet"]["zeroTotal"] and "credit-meter" not in got["cabinet"]["noRemain"]
      and "50%" in got["cabinet"]["zeroTotal"] and "50%" in got["cabinet"]["noRemain"],
    "negative: всего 0 или остатка нет — цифр нет, процент стоит")
blocked = got["cabinet"]["blocked"]
check("OpenAI" not in blocked and "sub-usage-banner" not in blocked and ("0 / 200,000" in blocked or "0 / 200000" in blocked),
    "negative: даже на 0% с limitReached чужой баннер не рисуется — цифры стоят")
busy = got["cabinet"]["busy"]
check("refreshing" in busy and 'aria-busy="true"' in busy and figures(busy) and "spinning" in busy and "disabled" in busy,
    "перечитывание держит цифры на карточке: панель refreshing, кнопка крутится и заблокирована")
check("subscription usage unavailable" in got["cabinet"]["failed"] and "Error: boom" in got["cabinet"]["failed"],
    "negative: чтение упало — сказано «недоступно, повторим», ошибка в наведении, а не пропавшая панель")
check(got["cabinet"]["notread"] == "" and got["cabinet"]["never"] == "",
    "negative: ok:false без ошибки и нечитанная учётка — ничего, не «нет кредитов»")
check("sub-usage-loading" in got["cabinet"]["first"] and "sub-usage-spinner" in got["cabinet"]["first"],
    "первое чтение в полёте — спиннер, а не «нет данных»")
ref = got["cabinet"]["refresh"]
check('data-cabinet-refresh="q2"' in ref[0] and "Re-read the credits" in ref[0]
      and 'data-cabinet-refresh="q-out"' in ref[1] and 'data-cabinet-refresh="q-failed"' in ref[2]
      and ref[3] == "" and "spinning" in ref[4] and "disabled" in ref[4],
    "↻ есть на любой ответ (вход, ошибка тоже перечитываются), нет чтения — нет кнопки, в полёте — крутится")

print("провод чтений:")
w = got["wire"]
check(w["n1"] == 1 and w["n2"] == 1 and w["n3"] == 2 and w["data"] == READING and w["loading"] is False,
    f"первое чтение спрашивает, хорошее держится, force перечитывает; ответ лёг в кэш как есть (получено {w['n1']},{w['n2']},{w['n3']})")
check(got["wireEncoded"] == 1, "id с пробелом и & уходит на провод закодированным")
wf = got["wireFail"]
check(wf["error"] == "Error: gateway gave up" and wf["data"] is None and wf["c1"] == 1 and wf["c2"] == 1 and wf["c3"] == 2,
    f"negative: отказ — ошибка в кэше, повторная попытка только через минуту (получено {wf['c1']},{wf['c2']},{wf['c3']})")
check("subscription usage unavailable" in wf["html"], "отказ рисуется словами «недоступно», не пустотой")
r = got["refresh"]
check(r["did"] is True and r["midLoading"] is True and r["midDataOk"] is True and r["kept"] is True
      and r["noKind"] is False and r["noId"] is False and got["refreshAfter"] == {"sent": 1, "loading": False},
    "↻ = тот же вызов с force: цифры остаются на карточке пока читается; чужой вид и пустой id — отказ")

print("ночные скидки:")
check(got["nightBefore"] == [True, ""] and "reading discounts" in got["nightLoading"] and "sub-usage-spinner" in got["nightLoading"],
    "до первого чтения — ничего; первое в полёте — спиннер")
nw = got["nightWire"]
check(nw["nq1"] == 1 and nw["nq2"] == 1 and nw["data"]["ok"] is True and nw["fetchedAt"] > 0,
    f"листинг спрошен один раз, кулдаун держит второй запрос (получено {nw['nq1']},{nw['nq2']})")
nh = got["nightHtml"]
check("Night discounts" in nh and "windows in UTC+8" in nh and 'data-t="qwen-night"' in nh,
    "заголовок и пояс провайдера: UTC+8")
check("−50%" in nh and "−40%" in nh and "−80%" in nh and nh.count('data-t="night-model"') == 3,
    "каждая модель своей строкой со своим процентом — без усреднения")
check(nh.count("22:00–08:00") == 2 and nh.count("ends in 9:00:00") == 2 and "starts in" not in nh
      and nh.count("data-night-countdown") == 2 and nh.count('class="night-row active"') == 2,
    "в 23:00 окна скидка стоит: «кончится через 9:00:00» у обеих моделей, окно названо в часах провайдера")
check('data-start="1320" data-end="480" data-tz="8"' in nh,
    "окно и сдвиг лежат на узле обратного отсчёта — тикер считает по ним, без перерисовки полосы")
check('night-row all-day' in nh and "all day" in nh and nh.count("data-night-countdown") == 2,
    "скидка без окна — «весь день», обратного отсчёта у неё нет")
check("night-stale" in got["nightStale"] and "discounts may have changed" in got["nightStale"]
      and 'title="provider unreachable"' in got["nightStale"] and "−50%" in got["nightStale"],
    "устаревшее чтение помечено устаревшим (ошибка в наведении), но скидки стоят — сессия им не нужна")
nf = got["nightFail"]
check(nf["dataOk"] is True and nf["stale"] is True and nf["cooldownHeld"] is True and "−50%" in nf["html"],
    "negative: провайдер недоступен — последнее чтение остаётся, повторный запрос тоже ждёт минуту")
check("No discounted models right now" in got["nightNone"], "моделей со скидкой нет — сказано словами")
check(got["nightNotOk"] == "", "negative: ok:false — панель не рисуется")
check("&lt;script&gt;" in got["nightEscape"] and "<script>" not in got["nightEscape"],
    "negative: имя модели с разметкой экранировано")

print("тикер обратного отсчёта:")
check(got["tickerOne"] == [1, 1000] and got["tickerStillOne"] == 1,
    f"сколько бы ни было перерисовок и повторных стартов — один интервал в 1000 мс (получено {got['tickerOne']}, {got['tickerStillOne']})")
check(got["ticker"] == ["ends in 9:00:00", ["active"], ["active"]],
    f"тик обновляет текст и класс своего узла и строки (получено {got['ticker']})")
check(got["tickerCleared"] is True and got["tickerRestart"] == 2 and got["tickerRestarted"] == "ends in 9:00:00",
    "узлов нет — тикер остановился сам (clearInterval); новые узлы снова заводят его, и только один")

print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for msg in _fail:
        print("  - " + msg.splitlines()[0])
    sys.exit(1)
print("js cabinet OK: настоящий модуль в node, кредиты и ночные скидки значениями")
