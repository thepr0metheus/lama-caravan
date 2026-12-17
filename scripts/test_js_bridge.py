#!/usr/bin/env python3
"""Snapshot of deploy/browser-extension/qwen-cabinet-bridge/background.js — the browser bridge
that hands the signed-in QwenCloud session to the controller.

What is pinned by VALUE here: the cookie merge (one header, qwencloud's name wins a shared
one, an empty ticket is not a sign-in), the wire contract of POST /api/cabinet-bridge/session
(claim with a code, refresh with a token — the shapes rust/crates/admin/src/cloud/cabinet.rs
answers), the verdicts (a dead code is dropped, a dead token is dropped, a session-not-yet
failure leaves the code pending), the watcher's debounce (only the ticket, one send after the
cookies settle), the refresh alarm, and the popup's asks.

The script is loaded into node FOR REAL (vm, a classic script — it is a service worker, not a
module); chrome is an in-memory stub, the wire is canned, the timers are driven by hand.

Run: python3 scripts/test_js_bridge.py
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, node_args  # noqa: E402
from _js_pins import emit  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r"""
import { readFileSync } from "node:fs";
import vm from "node:vm";
const out = {};
const settle = () => new Promise((r) => setImmediate(r));

// ── the chrome the extension talks to, in memory ──
const store = {};
const jar = { "qwencloud.com": [], "alibabacloud.com": [] };
const listeners = { cookie: [], alarm: [], message: [] };
const alarms = [];
globalThis.chrome = {
  storage: { local: {
    get: async (key) => (Object.prototype.hasOwnProperty.call(store, key) ? { [key]: store[key] } : {}),
    set: async (obj) => { Object.assign(store, obj); },
  } },
  cookies: {
    getAll: async ({ domain }) => jar[domain] || [],
    onChanged: { addListener: (fn) => listeners.cookie.push(fn) },
  },
  alarms: {
    create: (name, info) => alarms.push({ name, info }),
    onAlarm: { addListener: (fn) => listeners.alarm.push(fn) },
  },
  runtime: { onMessage: { addListener: (fn) => listeners.message.push(fn) } },
};
// the wire, canned; every ask is recorded
let reply = { status: 200, body: { ok: true } };
const sent = [];
const realFetch = async (url, opts) => {
  sent.push({ url, method: opts.method, headers: opts.headers, body: JSON.parse(opts.body) });
  return { ok: reply.status >= 200 && reply.status < 300, status: reply.status, json: async () => reply.body };
};
globalThis.fetch = realFetch;
// timers by hand: the debounce's period and its single live timer are pinned, not waited out
const timers = [];
globalThis.setTimeout = (fn, ms) => { timers.push({ fn, ms, cleared: false }); return timers.length; };
globalThis.clearTimeout = (id) => { if (id && timers[id - 1]) timers[id - 1].cleared = true; };

vm.runInThisContext(readFileSync(process.env.BRIDGE_JS, "utf8"), { filename: "background.js" });
const k = vm.runInThisContext("({ Bridge, mergeCookies, hasTicket, bridge, TICKET, COOKIE_DOMAINS, REFRESH_ALARM, REFRESH_MINUTES, DEBOUNCE_MS, CODE_TTL_MS, STORE_KEY })");

// ── the helpers: state into the store, jars, a clean wire ──
const setState = (s) => { store[k.STORE_KEY] = s; };
const state = () => store[k.STORE_KEY] || {};
const signedInJar = () => {
  jar["qwencloud.com"] = [{ name: k.TICKET, value: "TICK" }, { name: "cna", value: "q1" }];
  jar["alibabacloud.com"] = [{ name: "cna", value: "a1" }, { name: "login_aliyunid", value: "owner" }];
};
const reset = (s) => { sent.length = 0; timers.length = 0; reply = { status: 200, body: { ok: true } }; jar["qwencloud.com"] = []; jar["alibabacloud.com"] = []; setState(s); };
const ask = (msg) => new Promise((resolve) => { listeners.message[0](msg, {}, resolve); });
const CTL = "https://ctl.example";
const WIRE = CTL + "/api/cabinet-bridge/session";
const OK_CLAIM = { status: 200, body: { ok: true, email: "owner@icloud.com", account: "qwen", bridgeToken: "T-9" } };
const OK_REFRESH = { status: 200, body: { ok: true, email: "owner@icloud.com", account: "qwen" } };

// ── the pure rules ──
out.merge = k.mergeCookies([
  [{ name: "a", value: "1" }, { name: k.TICKET, value: "Q" }],
  [{ name: "a", value: "2" }, { name: "b", value: "3" }],
]);
out.ticket = [
  k.hasTicket([[{ name: k.TICKET, value: "X" }], []]),
  k.hasTicket([[], [{ name: k.TICKET, value: "X" }]]),
  k.hasTicket([[{ name: k.TICKET, value: "" }], []]),
  k.hasTicket([[{ name: "cna", value: "x" }], []]),
  k.hasTicket([[], []]),
];

// ── the wiring the worker stands up ──
out.wiring = { alarms, cookie: listeners.cookie.length, alarm: listeners.alarm.length, message: listeners.message.length };

// ── nothing configured, nothing signed in, signed in but not paired ──
reset({});
await k.bridge.send();
out.unconfigured = { sent: sent.length, state: state() };
reset({ controller: CTL, code: "C-1", codeSince: Date.now() });
await k.bridge.send();
out.noTicket = { sent: sent.length, error: state().lastError, code: state().code };
reset({ controller: CTL });
signedInJar();
await k.bridge.send();
out.notPaired = { sent: sent.length, error: state().lastError ?? null };

// ── the claim: the wire shape, the token kept, the code gone ──
reset({ controller: CTL, code: "C-1", codeSince: Date.now() });
signedInJar();
reply = OK_CLAIM;
await k.bridge.send();
out.claim = { sent: [...sent], state: state() };

// ── a claim the cookies are not a session yet: the code stays pending ──
reset({ controller: CTL, code: "C-1", codeSince: Date.now() });
signedInJar();
reply = { status: 502, body: { ok: false, error: "the cookies are not a signed-in session — sign in to QwenCloud first" } };
await k.bridge.send();
out.claimNotSession = { code: state().code, token: state().bridgeToken ?? null, error: state().lastError };

// ── a dead code (404): dropped; a token that was there stays ──
reset({ controller: CTL, code: "C-1", codeSince: Date.now(), bridgeToken: "T-OLD" });
signedInJar();
reply = { status: 404, body: { ok: false, error: "pairing code unknown or expired — start a new one on the board" } };
await k.bridge.send();
out.claimDeadCode = { code: state().code ?? null, token: state().bridgeToken, error: state().lastError };

// ── the code aged out locally: no claim, the token refreshes instead ──
reset({ controller: CTL, code: "C-OLD", codeSince: Date.now() - k.CODE_TTL_MS - 1000, bridgeToken: "T-OLD" });
signedInJar();
reply = OK_REFRESH;
await k.bridge.send();
out.codeAged = { sent: [...sent], code: state().code ?? null, token: state().bridgeToken };

// ── the refresh: the wire shape, the token kept, the email fresh ──
reset({ controller: CTL, bridgeToken: "T-9", email: "old@x" });
signedInJar();
reply = OK_REFRESH;
await k.bridge.send();
out.refresh = { sent: [...sent], email: state().email, token: state().bridgeToken, lastSentAt: state().lastSentAt > 0, error: state().lastError ?? null };

// ── a dead token (403): dropped, not retried every half hour ──
reset({ controller: CTL, bridgeToken: "T-9" });
signedInJar();
reply = { status: 403, body: { ok: false, error: "unknown bridge token — pair again from the board" } };
await k.bridge.send();
out.refreshDeadToken = { token: state().bridgeToken ?? null, error: state().lastError };

// ── the network down: words, the token kept ──
reset({ controller: CTL, bridgeToken: "T-9" });
signedInJar();
globalThis.fetch = async () => { throw new Error("no route to host"); };
await k.bridge.send();
globalThis.fetch = realFetch;
out.netDown = { token: state().bridgeToken, error: state().lastError };

// ── one send at a time ──
reset({ controller: CTL, bridgeToken: "T-9" });
signedInJar();
reply = OK_REFRESH;
await Promise.all([k.bridge.send(), k.bridge.send()]);
out.concurrent = sent.length;

// ── the watcher: only the ticket, debounced to one send ──
reset({ controller: CTL, bridgeToken: "T-9" });
signedInJar();
reply = OK_REFRESH;
const fire = listeners.cookie[0];
fire({ cookie: { name: "cna" }, removed: false });
out.watcherOther = timers.length;
fire({ cookie: { name: k.TICKET }, removed: true });
out.watcherRemoved = timers.length;
fire({ cookie: { name: k.TICKET }, removed: false });
fire({ cookie: { name: k.TICKET }, removed: false });
out.watcherDebounce = { live: timers.filter((t) => !t.cleared).length, ms: timers.find((t) => !t.cleared)?.ms ?? null };
timers.find((t) => !t.cleared).fn();
await settle();
out.watcherSent = sent.length;

// ── the alarm: its name only ──
reset({ controller: CTL, bridgeToken: "T-9" });
signedInJar();
reply = OK_REFRESH;
listeners.alarm[0]({ name: "someone-elses-alarm" });
await settle();
out.alarmOther = sent.length;
listeners.alarm[0]({ name: k.REFRESH_ALARM });
await settle();
out.alarmSent = sent.length;

// ── the popup's asks ──
reset({});
signedInJar();
reply = OK_CLAIM;
const paired = await ask({ kind: "pair", controller: CTL + "/", code: " C-2 " });
out.pairAsk = { controller: paired.controller, code: paired.code ?? null, token: paired.bridgeToken, sent: [...sent] };
reset({});
const badCtl = await ask({ kind: "pair", controller: "ftp://x", code: "C-1" });
const badCode = await ask({ kind: "pair", controller: CTL, code: "  " });
out.pairBad = { ctl: badCtl.lastError, code: badCode.lastError, sent: sent.length };
reset({ controller: CTL, bridgeToken: "T-9", code: "C-1", codeSince: Date.now(), email: "o@i", account: "qwen", lastSentAt: 5 });
const forgot = await ask({ kind: "forget" });
out.forget = forgot;
reset({ controller: CTL, bridgeToken: "T-9" });
signedInJar();
const statusIn = await ask({ kind: "status" });
jar["qwencloud.com"] = []; jar["alibabacloud.com"] = [];
const statusOut = await ask({ kind: "status" });
out.status = [statusIn.signedIn, statusOut.signedIn, statusIn.bridgeToken];
reset({ controller: CTL, bridgeToken: "T-9" });
signedInJar();
reply = OK_REFRESH;
await ask({ kind: "send" });
out.sendAsk = sent.length;

""" + emit("out")

node = find_node()
if node is None:
    print("js bridge: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
    sys.exit(0)
probe = ROOT / "scripts" / ".probe_bridge.tmp.mjs"
probe.write_text(PROBE, encoding="utf-8")
try:
    env = {"BRIDGE_JS": str(ROOT / "deploy" / "browser-extension" / "qwen-cabinet-bridge" / "background.js"),
           "PATH": "/usr/bin:/bin"}
    proc = subprocess.run(node_args(node, probe), capture_output=True, text=True, cwd=ROOT, env=env, timeout=60)
finally:
    probe.unlink(missing_ok=True)
if proc.returncode != 0:
    print("js bridge: FAILED — харнесс не отработал"); print(proc.stderr.strip()[:1200]); sys.exit(1)
got = json.loads(proc.stdout.strip().splitlines()[-1])
COOKIE = "login_aliyunid_ticket=TICK; cna=q1; login_aliyunid=owner"
WIRE = "https://ctl.example/api/cabinet-bridge/session"

print("чистые правила:")
check(got["merge"] == "a=1; login_aliyunid_ticket=Q; b=3",
    f"один заголовок из двух доменов: общее имя берётся у qwencloud, порядок — приоритет доменов (получено {got['merge']!r})")
check(got["ticket"] == [True, True, False, False, False],
    f"билет в любом из доменов — вход; пустое значение билета и чужие куки — не вход (получено {got['ticket']})")

print("провод и вердикты:")
check(got["wiring"] == {"alarms": [{"name": "qwen-cabinet-refresh", "info": {"periodInMinutes": 30}}], "cookie": 1, "alarm": 1, "message": 1},
    f"воркер встаёт на один будильник в 30 минут и по одному слушателю (получено {got['wiring']})")
check(got["unconfigured"] == {"sent": 0, "state": {}},
    "negative: контроллер не настроен — ни запроса, ни слов: нечего слать и некому")
check(got["noTicket"]["sent"] == 0 and "not signed in" in got["noTicket"]["error"] and got["noTicket"]["code"] == "C-1",
    "negative: входа нет — сказано «войдите», код ждёт своего часа, запроса нет")
check(got["notPaired"] == {"sent": 0, "error": None},
    "negative: вход есть, пары нет — молчит: пару начинает доска, не расширение")
c = got["claim"]
check(c["sent"] == [{"url": WIRE, "method": "POST", "headers": {"Content-Type": "application/json"}, "body": {"cookie": COOKIE, "code": "C-1"}}],
    f"claim: куки одним заголовком и код — на POST /api/cabinet-bridge/session (получено {c['sent']})")
check(c["state"]["bridgeToken"] == "T-9" and c["state"]["account"] == "qwen" and c["state"]["email"] == "owner@icloud.com"
      and c["state"]["code"] is None and c["state"]["lastError"] is None and c["state"]["lastSentAt"] > 0,
    "claim удался: токен, учётка и почта сохранены, код снят, ошибка снята")
ns = got["claimNotSession"]
check(ns["code"] == "C-1" and ns["token"] is None and ns["error"] == "the cookies are not a signed-in session — sign in to QwenCloud first",
    "negative: куки ещё не сессия (502) — код остаётся ждать: watcher заявит его тем же кодом после входа")
dc = got["claimDeadCode"]
check(dc["code"] is None and dc["token"] == "T-OLD" and dc["error"] == "pairing code unknown or expired — start a new one on the board",
    "мёртвый код (404) — снят навсегда; рабочий токен, что был, остался")
ca = got["codeAged"]
check(ca["sent"] == [{"url": WIRE, "method": "POST", "headers": {"Content-Type": "application/json"}, "body": {"cookie": COOKIE, "bridgeToken": "T-OLD"}}]
      and ca["code"] is None and ca["token"] == "T-OLD",
    "код истёк и локально — claim не шлётся, токен обновляет сессию вместо него")
r = got["refresh"]
check(r["sent"] == [{"url": WIRE, "method": "POST", "headers": {"Content-Type": "application/json"}, "body": {"cookie": COOKIE, "bridgeToken": "T-9"}}],
    f"refresh: токен вместо кода, тот же адрес (получено {r['sent']})")
check(r["email"] == "owner@icloud.com" and r["token"] == "T-9" and r["lastSentAt"] is True and r["error"] is None,
    "refresh удался: почта свежая, токен тот же (контроллер его хранит), время отправки записано")
dt = got["refreshDeadToken"]
check(dt["token"] is None and dt["error"] == "unknown bridge token — pair again from the board",
    "мёртвый токен (403) — снят: не повторять его каждые полчаса")
nd = got["netDown"]
check(nd["token"] == "T-9" and nd["error"].startswith("controller unreachable:"),
    "negative: сеть легла — сказано словами, токен цел: повторит будильник")
check(got["concurrent"] == 1, "два запроса сразу — один отправлен: флаг отправки снимается на каждом выходе")

print("watcher и будильник:")
check(got["watcherOther"] == 0 and got["watcherRemoved"] == 0,
    "negative: чужая кука и снятый билет (выход) — не будят отправку")
check(got["watcherDebounce"] == {"live": 1, "ms": 2000} and got["watcherSent"] == 1,
    f"два изменения билета подряд — один живой таймер на 2000 мс и одна отправка (получено {got['watcherDebounce']})")
check(got["alarmOther"] == 0 and got["alarmSent"] == 1,
    "будильник своего имени обновляет сессию; чужой — нет")

print("просьбы popup:")
pa = got["pairAsk"]
check(pa["controller"] == "https://ctl.example" and pa["code"] is None and pa["token"] == "T-9"
      and pa["sent"] == [{"url": WIRE, "method": "POST", "headers": {"Content-Type": "application/json"}, "body": {"cookie": COOKIE, "code": "C-2"}}],
    "Pair: адрес без хвостовых слэшей, код без пробелов, claim сразу — вход уже был")
pb = got["pairBad"]
check(pb["ctl"] == pb["code"] == "enter the controller address and the pairing code" and pb["sent"] == 0,
    "negative: адрес не http(s) или код пуст — отказ словами, запроса нет")
fg = got["forget"]
check(fg["controller"] == "https://ctl.example" and all(fg.get(x) is None for x in ("bridgeToken", "code", "codeSince", "email", "account", "lastSentAt", "lastError")),
    "Forget: пара снята вся, адрес контроллера остался — он не секрет")
check(got["status"] == [True, False, "T-9"],
    "status несёт и вход (правило билета живёт в одном месте), и пару")
check(got["sendAsk"] == 1, "Send now — та же отправка, что у watcher и будильника")

print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for msg in _fail:
        print("  - " + msg.splitlines()[0])
    sys.exit(1)
print("js bridge OK: настоящий background.js в node, провод и вердикты значениями")