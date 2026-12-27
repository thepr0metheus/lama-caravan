#!/usr/bin/env python3
"""Snapshot of static/js/utils.js — the basic stateless, i18n-free helpers.

What's pinned by value. `escapeHtml` — all five characters, and non-strings.
`api` — an object body gets serialized (three settings calls once sent
"[object Object]" and restore had been dead on arrival), a string and a Blob
go through as-is, the JSON header, a failure throws `data.error` or
statusText, a 401 outside /api/auth/ and not on /login redirects to /login,
but not on auth paths or on the sign-in page itself. `toast` — text, class, the time it takes to read the words, 3.2\u00a0s at least, and a
second toast that keeps its own. `copyText` — the clipboard, otherwise textarea+execCommand with
an honest false. Memory and boolean formats. `positionTooltip` — clamped to
the window's edges and repositioned under the trigger. `markPageState` — a
single flag on body: state, details capped at 200 characters, aria-busy only
while loading. `fillVersionChipFromHealth` — the version from /health, only where
a git branch hasn't already been written. `fmtGb` — one gigabyte format for
the models page and its stores panel (two copies of a format drift apart).

The DOM is the `globalThis.__fields` dict, plus minimal body/clipboard stubs.

Run: python3 scripts/test_js_utils.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

STUBS = ""

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const m = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href);
const cls = () => { const s = new Set(); return { add: (...c) => c.forEach((x) => s.add(x)), remove: (...c) => c.forEach((x) => s.delete(x)), toggle: (c, on) => (on ? s.add(c) : s.delete(c)), has: (c) => s.has(c) } };
const mkEl = (props = {}) => ({ textContent: "", title: "", value: "", classList: cls(), style: { props: {}, setProperty(k, v) { this.props[k] = v; } }, dataset: {}, appended: 0, removed: 0, selected: 0, ...props });
globalThis.__timers = []; globalThis.setTimeout = (fn, ms) => { globalThis.__timers.push(ms); return 0; };
const F = () => globalThis.__fields;
const rawCalls = () => globalThis.__fetchCalls.map((c) => ({ path: c.path, method: c.method, body: c.body }));
// fetch харнесса записывает body как есть — здесь важно именно ЧТО ушло: строка или объект.
const reset = () => { globalThis.__fields = { toast: mkEl() }; globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {}; globalThis.__timers.length = 0;
  globalThis.location = { pathname: "/board", search: "", hash: "", href: "http://ctl/board" }; globalThis.window = globalThis;
  document.body = { dataset: {}, attrs: {}, setAttribute(k, v) { this.attrs[k] = v; }, appendChild(el) { el.appended += 1; } };
  globalThis.__exec = true; document.execCommand = () => globalThis.__exec; document.createElement = () => mkEl({ select() { this.selected += 1; }, remove() { this.removed += 1; } });
  Object.defineProperty(globalThis, "navigator", { value: { language: "en", clipboard: null }, configurable: true }); };
reset();
const out = {};
"""

PINS = [
    ("dollar_is_dictionary_lookup", 'globalThis.__fields.x = { id: "x" };', '[m.$("x").id, m.$("nope")]', '["x",null]', "$(id): элемент словаря или null"),
    ("escape_html_all_five", '', '[m.escapeHtml(`<a href="x" title=\'y\'>&</a>`), m.escapeHtml(5), m.escapeHtml(null), m.escapeHtml("plain")]', '["&lt;a href=&quot;x&quot; title=&#39;y&#39;&gt;&amp;&lt;/a&gt;","5","null","plain"]',
     "экранируются все пять символов; не-строки приводятся к строке (null — «null», не пусто)"),
    ("api_serialises_object_body", 'globalThis.__fetchReply["/x"] = { ok: true };', 'await (async () => { await m.api("/x", { method: "POST", body: { a: 1, b: "two" } }); return rawCalls()[0]; })()', '{"path":"/x","method":"POST","body":"{\\"a\\":1,\\"b\\":\\"two\\"}"}',
     "defect-class: тело-объект уходит строкой JSON (иначе на провод шло «[object Object]» и восстановление настроек было мёртвым)"),
    ("api_passes_string_and_null_as_is", 'globalThis.__fetchReply["/x"] = { ok: true };', 'await (async () => { await m.api("/x", { method: "POST", body: "{\\"raw\\":1}" }); await m.api("/x"); return [rawCalls()[0].body, rawCalls()[1].body, rawCalls()[1].method]; })()', '["{\\"raw\\":1}",null,"GET"]', "строка — как есть, без тела — null и GET"),
    ("api_blob_body_untouched", 'globalThis.__fetchReply["/x"] = { ok: true };', 'await (async () => { const b = new Blob(["z"]); await m.api("/x", { method: "POST", body: b }); return rawCalls()[0].body === b; })()', 'true', "Blob — провод понимает сам, не сериализуется"),
    ("api_error_message_from_body_or_status", '', 'await (async () => { globalThis.__fetchReply["/x"] = { __status: 500, error: "disk full" }; let a = ""; try { await m.api("/x"); } catch (e) { a = e.message; } globalThis.__fetchReply["/x"] = { __status: 503 }; let b = ""; try { await m.api("/x"); } catch (e) { b = e.message; } return [a, b]; })()', '["disk full",""]',
     "отказ: текст из тела, иначе statusText — а он пуст у Response без текста (и у браузера под HTTP/2): отказ без error в теле показывается пустой строкой (as-is)"),
    ("api_says_a_gateway_page_as_what_it_is", '',
     'await (async () => { const real = globalThis.fetch; const page = (status, statusText) => async () => new Response("<!DOCTYPE html><html><body>504 Gateway Time-out</body></html>", { status, statusText }); const said = async () => { try { await m.api("/api/cell-talk"); return "no throw"; } catch (e) { return [e.message, e.status, e.data, e.cause.message]; } }; globalThis.fetch = page(504, "Gateway Time-out"); const a = await said(); globalThis.fetch = page(200, ""); const b = await said(); globalThis.fetch = async () => new Response("", { status: 502 }); const c = await said(); globalThis.fetch = real; return [a, b, c]; })()',
     json.dumps([["The caravan did not answer (504)", 504, None, "504 Gateway Time-out: not the caravan's answer — a gateway between this page and the controller answered instead, maybe because it stopped waiting"],
                 ["The caravan did not answer", 200, None, "200: not the caravan's answer — a gateway between this page and the controller answered instead, maybe because it stopped waiting"],
                 ["The caravan did not answer (502)", 502, None, "502: not the caravan's answer — a gateway between this page and the controller answered instead, maybe because it stopped waiting"]], ensure_ascii=False),
     "страница шлюза вместо ответа каравана — караван не ответил, с кодом шлюза; не «Unexpected token '<'» (окно разговора с ячейкой, 2026-11-03), и пустой отказ шлюза — то же; английские слова остаются причиной ошибки (`cause`, #787); "
     "negative: та же страница с кодом 200 — тоже не данные, и код 200 ничего не объясняет — его не говорят"),
    ("api_says_that_nobody_answered", '',
     '''await (async () => { const real = globalThis.fetch, said = async (options) => { try { await m.api("/api/x", options); return "no throw"; } catch (e) { return [e.message, e.cause?.message ?? null, e.status ?? null, e.data === null]; } };
      try { globalThis.fetch = async () => { throw new TypeError("Failed to fetch"); }; const down = await said(); globalThis.fetch = async (path, { signal }) => { signal.throwIfAborted(); };
        const late = await said({ signal: AbortSignal.abort(new DOMException("signal timed out", "TimeoutError")) }), loop = {}; loop.loop = loop;
        return [down, late, await said({ method: "POST", body: loop }).then(([words, , , nobody]) => [words.startsWith("Converting circular structure"), nobody])]; } finally { globalThis.fetch = real; } })()''',
     '[["The caravan did not answer","Failed to fetch",null,true],["The caravan did not answer","signal timed out",null,true],[true,false]]',
     "связи нет или чтение брошено по времени — караван не ответил, и `data` пуста (null), как у страницы шлюза; английские слова браузера остаются причиной ошибки (`cause`), а не её текстом (#787); "
     "negative: ошибка самой страницы говорит своё и `data` не несёт"),
    ("api_says_that_the_answer_broke_off", '',
     '''await (async () => { const real = globalThis.fetch, said = async (answer, options) => { globalThis.fetch = async () => answer; try { await m.api("/api/x", options); return "no throw"; } catch (e) { return [e.message, e.cause.message.split(" ")[0], e.status, e.data]; } };
      const cut = (status, thrown) => ({ status, ok: status < 400, statusText: "", text: async () => { throw thrown; } }), late = new DOMException("signal timed out", "TimeoutError");
      try { return [await said(cut(200, new TypeError("network error"))), await said(new Response('{"ok": true, "groups": [{"id"')), await said(new Response("")), await said(cut(409, new TypeError("network error"))),
        await said(cut(200, late), { signal: AbortSignal.abort(late) })]; } finally { globalThis.fetch = real; } })()''',
     '[["The answer broke off","network",200,null],["The answer broke off","200:",200,null],["The answer broke off","200:",200,null],["The answer broke off","network",409,null],["The caravan did not answer","signal",200,null]]',
     "ответ начался и оборвался — так и сказано (#787): тело не дочитано, JSON без конца, пустой ответ с кодом 200, оборванный отказ (его код остаётся). Раньше стояло «network error» браузера и «Unexpected end of JSON input»; "
     "negative: страница перестала ждать посреди тела — это «не ответил»: ответ ещё шёл"),
    ("api_leaves_the_page_its_own_reason", '',
     '''await (async () => { const real = globalThis.fetch, own = Object.assign(new Error("too long"), { data: { key: "engineMovesLate" } }), said = async (reason) => { const signal = AbortSignal.abort(reason); try { await m.api("/api/x", { signal }); return "no throw"; } catch (e) { return [e === signal.reason, e.name, e.message, e.data]; } };
      const body = async (path, { signal }) => ({ status: 200, ok: true, text: async () => signal.throwIfAborted() }), out = [];
      try { for (const fetch of [async (path, { signal }) => signal.throwIfAborted(), body]) { globalThis.fetch = fetch; out.push(await said(own), (await said()).slice(0, 2)); } return [out, (await said()).at(-1)]; } finally { globalThis.fetch = real; } })()''',
     '[[[true,"Error","too long",{"key":"engineMovesLate"}],[true,"AbortError"],[true,"Error","too long",{"key":"engineMovesLate"}],[true,"AbortError"]],null]',
     "страница сама бросила вопрос — её причина доходит до неё целой, со своими словами: до #787 `data` у неё стирали, и «Караван не ответил за 15 с» стояло по-английски; negative: брошенный без причины вопрос — по-прежнему AbortError, и ответа у него нет"),
    ("api_error_carries_status_and_answer", 'globalThis.__fetchReply["/x"] = { __status: 409, error: "changed", stale: true, topology: { a: 1 } };',
     'await (async () => { try { await m.api("/x", { method: "POST", body: "{}" }); return "no throw"; } catch (e) { return [e.message, e.status, e.data.stale, e.data.topology.a]; } })()',
     '["changed",409,true,1]',
     "отказ несёт свой статус и весь ответ: кто умеет действовать по отказу (старая копия, 409), читает их; остальным — то же сообщение"),
    ("is_stale_copy_only_the_stale_refusal", '',
     '(() => { const e = (status, data) => Object.assign(new Error("x"), { status, data });'
     ' return [e(409, { stale: true, topology: {} }), e(409, { stale: true }), e(409, { error: "two queue policies" }),'
     ' e(500, { stale: true, topology: {} }), new Error("x"), null].map((err) => [m.isStale(err), m.isStaleCopy(err)]); })()',
     '[[true,true],[true,false],[false,false],[false,false],[false,false],[false,false]]',
     "устарело — только 409 со `stale`, а старая копия несёт ещё и текущую топологию; negative: другой 409 (две политики очереди), другой статус, ошибка без статуса — ни то, ни другое"),
    ("api_401_redirects_to_login", 'globalThis.__fetchReply["/api/x"] = { __status: 401, error: "no session" }; globalThis.__fetchReply["/api/auth/me"] = { enabled: true, authenticated: false };', 'await (async () => { let msg = ""; try { await m.api("/api/x"); } catch (e) { msg = e.message; } return [globalThis.location, msg]; })()', '["/login","no session"]', "401 вне авторизации, и «кто я» говорит «не вошёл» — уход на /login, и ошибка всё равно брошена"),
    ("api_401_no_redirect_on_auth_paths_or_login_page", '', 'await (async () => { globalThis.__fetchReply["/api/auth/login"] = { __status: 401, error: "bad password" }; try { await m.api("/api/auth/login"); } catch {} const a = globalThis.location.pathname; globalThis.location.pathname = "/login"; globalThis.__fetchReply["/api/x"] = { __status: 401, error: "x" }; try { await m.api("/api/x"); } catch {} return [a, globalThis.location.pathname]; })()', '["/board","/login"]',
     "negative: на путях авторизации и на самой странице входа 401 не уводит никуда"),
    # 2026-10-17: one 401 while the cookie is good (a store that did not answer) threw the owner to the sign-in page.
    ("api_401_is_believed_only_when_the_session_is_gone", '',
     'await (async () => { const run = async (me) => { globalThis.location = { pathname: "/board" }; globalThis.__fetchReply["/api/x"] = { __status: 401, error: "slow disk" };'
     ' globalThis.__fetchReply["/api/auth/me"] = me; let msg = ""; try { await m.api("/api/x"); } catch (e) { msg = e.message; } return [globalThis.location.pathname ?? globalThis.location, msg]; };'
     ' return [await run({ enabled: true, authenticated: true, user: "admin", role: "admin" }), await run({ enabled: true, authenticated: false }), await run({ error: "busy", __status: 503 })]; })()',
     '[["/board","slow disk"],["/login","slow disk"],["/board","slow disk"]]',
     "401, а «кто я» говорит «вошёл» — остаёмся на странице (ошибка всё равно брошена); «кто я» говорит «не вошёл» — на /login; "
     "«кто я» не ответил (503) — неизвестно, а не «вышел»: остаёмся"),
    ("api_503_never_leads_to_login", '',
     'await (async () => { globalThis.location = { pathname: "/board" }; globalThis.__fetchReply["/api/x"] = { __status: 503, error: "the sign-in store did not answer" }; let msg = "";'
     ' try { await m.api("/api/x"); } catch (e) { msg = e.message + "|" + e.status; } return [globalThis.location.pathname, msg]; })()',
     '["/board","the sign-in store did not answer|503"]',
     "503 — не выход из сессии: на /login не уводит, ошибка со статусом брошена"),
    ("api_401_when_the_question_itself_fails_stays", '',
     'await (async () => { globalThis.location = { pathname: "/board" }; globalThis.__fetchReply["/api/x"] = { __status: 401, error: "slow disk" };'
     ' globalThis.__fetchReply["/api/auth/me"] = () => { throw new TypeError("network down"); }; let msg = "";'
     ' try { await m.api("/api/x"); } catch (e) { msg = e.message; } const direct = await m.signedOutForSure();'
     ' return [globalThis.location.pathname, msg, direct, globalThis.__fetchCalls.filter((c) => c.path === "/api/auth/me").length]; })()',
     '["/board","slow disk",false,2]',
     "«кто я» не дошёл (сеть упала) — неизвестно, а не «вышел»: остаёмся на странице, ошибка брошена; спросили один раз на 401 и один раз напрямую"),
    ("api_only_a_401_asks_who_i_am", '',
     'await (async () => { const out = []; for (const status of [403, 404, 500, 502, 503]) { globalThis.location = { pathname: "/board" }; globalThis.__fetchCalls.length = 0;'
     ' globalThis.__fetchReply["/api/x"] = { __status: status, error: "no" }; globalThis.__fetchReply["/api/auth/me"] = { enabled: true, authenticated: false };'
     ' try { await m.api("/api/x"); } catch {} out.push([status, globalThis.location.pathname, globalThis.__fetchCalls.filter((c) => c.path === "/api/auth/me").length]); } return out; })()',
     '[[403,"/board",0],[404,"/board",0],[500,"/board",0],[502,"/board",0],[503,"/board",0]]',
     "negative: другой отказ — не вопрос «кто я» и не уход на вход, даже если бы ответ был «не вошёл»: вопрос задаёт только 401"),
    ("signed_out_for_sure_reads_the_answer", '',
     'await (async () => { const ask = async (me) => { globalThis.__fetchReply["/api/auth/me"] = me; return m.signedOutForSure(); };'
     ' return [await ask({ authenticated: false }), await ask({ authenticated: true }), await ask({}), await ask({ authenticated: "no" }), await ask({ authenticated: false, __status: 503 })]; })()',
     '[true,false,false,false,false]',
     "«вышел» — только authenticated === false в успешном ответе; вошёл, пусто, строка «no» и ответ 503 — не «вышел»: неизвестное не выбрасывает на вход"),
    ("toast", '', '(() => { m.toast("hi"); return [F().toast.textContent, F().toast.classList.has("show"), [...globalThis.__timers]]; })()', '["hi",true,[3200]]', "тост: текст, класс show, снятие через 3.2 с"),
    # The refusal of a caravan that did not read its settings says which file, why, and the two ways out: some 230 letters (#769).
    ("toast_is_held_as_long_as_it_is_read", '',
     '(() => { const held = (...a) => { globalThis.__timers.length = 0; m.toast(...a); return globalThis.__timers[0]; };'
     ' return [held("a".repeat(53)), held("a".repeat(54)), held("a".repeat(230)), held("请修复该文件并重启商队".repeat(5)), held("a".repeat(5000)), held("kept", "warn", 12000), held(new Error("no").message)]; })()',
     '[3200,3240,13800,13200,20000,12000,3200]',
     "слова стоят столько, сколько их читают: до 53 букв — прежние 3,2 с, отказ на 230 букв — 13,8 с, 55 иероглифов — 13,2 с; длиннее 20 с не стоят никакие; своё время вызывающего не короче заданного"),
    ("toast_after_toast_stays_its_own_time", '',
     '(() => { const waits = []; const real = [globalThis.setTimeout, globalThis.clearTimeout]; globalThis.setTimeout = (fn, ms) => waits.push({ fn, ms, off: false }); globalThis.clearTimeout = (id) => { if (waits[id - 1]) waits[id - 1].off = true; };'
     ' m.toast("saved"); m.toast("a".repeat(230)); const due = waits.filter((w) => !w.off); waits.filter((w) => w.ms === 3200 && !w.off).forEach((w) => w.fn()); const still = F().toast.classList.has("show");'
     ' due.forEach((w) => w.fn()); const gone = F().toast.classList.has("show"); [globalThis.setTimeout, globalThis.clearTimeout] = real; return [due.map((w) => w.ms), still, gone]; })()',
     '[[13800],true,false]',
     "слова после слов: время первых не уносит вторые с экрана раньше срока; negative: своё время вышло — слова ушли"),
    ("pill", '', '[m.pill("ok", "good"), m.pill("x")]', '["<span class=\\"pill good\\">ok</span>","<span class=\\"pill \\">x</span>"]', "пилюля с видом; без вида — пустой класс"),
    ("fmt_gb_one_format", '', '[m.fmtGb(150 * 2 ** 30), m.fmtGb(100 * 2 ** 30), m.fmtGb(14.5 * 2 ** 30), m.fmtGb(8 * 2 ** 30), m.fmtGb(0)]', '["150\u00a0GB","100\u00a0GB","14.5\u00a0GB","8.00\u00a0GB","0.00\u00a0GB"]',
     "гигабайты одним форматом: от 100 — целые, от 10 — одна десятичная, ниже — две; копия жила в странице моделей и понадобилась панели хранилищ — две копии формата разъезжаются"),
    ("copy_text_clipboard", '', 'await (async () => { let got = ""; Object.defineProperty(globalThis, "navigator", { value: { language: "en", clipboard: { writeText: async (t) => { got = t; } } }, configurable: true }); const ok = await m.copyText("abc"); return [ok, got]; })()', '[true,"abc"]', "буфер обмена доступен — текст ушёл, true"),
    ("copy_text_fallback_and_failure", '', 'await (async () => { const ok = await m.copyText("abc"); const el = globalThis.__created; globalThis.__exec = false; const bad = await m.copyText("abc"); return [ok, bad]; })()', '[true,false]', "без clipboard — textarea+execCommand; execCommand false — честный false"),
    ("copy_text_fallback_cleans_up", '', 'await (async () => { let made = null; document.createElement = () => { made = mkEl({ select() { this.selected += 1; }, remove() { this.removed += 1; } }); return made; }; await m.copyText("abc"); return [made.value, made.appended, made.selected, made.removed, made.style.props["position"] ?? made.style.position]; })()', '["abc",1,1,1,"fixed"]',
     "запасной путь: textarea с текстом добавлена, выделена, удалена; позиционирована вне потока"),
    ("format_bool", '', '["1", "true", "YES", "on", "0", "false", "", null].map(m.formatBool)', '[true,true,true,true,false,false,false,false]', "булево из строк: 1/true/yes/on без учёта регистра"),
    ("format_memory_mib", '', '[m.formatMemoryMiB(512), m.formatMemoryMiB(1024), m.formatMemoryMiB(1536), m.formatMemoryMiB(10240), m.formatMemoryMiB(24576), m.formatMemoryMiB("n/a")]', '["512\u00a0MiB","1.00\u00a0GB","1.50\u00a0GB","10.0\u00a0GB","24.0\u00a0GB","n/a"]',
     "память: до 1\u00a0GiB —\u00a0MiB, дальше GB с двумя десятичными, от 10\u00a0GiB — с одной"),
    ("position_tooltip_clamps", '', '(() => { const tip = mkEl({ offsetWidth: 320, offsetHeight: 80 }); const trig = { querySelector: (s) => (s === ".tooltip" ? tip : null), getBoundingClientRect: () => ({ left: 10, width: 20, top: 30, bottom: 50 }) }; globalThis.innerWidth = 1000; m.positionTooltip(trig); return [tip.style.props["--tooltip-left"], tip.style.props["--tooltip-top"], tip.classList.has("below")]; })()', '["172px","58px",true]',
     "подсказка у левого края: центр зажат до 12+ширина/2; сверху не помещается — уходит под триггер"),
    ("position_tooltip_above_when_room", '', '(() => { const tip = mkEl({ offsetWidth: 100, offsetHeight: 40 }); const trig = { querySelector: () => tip, getBoundingClientRect: () => ({ left: 400, width: 20, top: 300, bottom: 320 }) }; globalThis.innerWidth = 1000; m.positionTooltip(trig); return [tip.style.props["--tooltip-left"], tip.style.props["--tooltip-top"], tip.classList.has("below")]; })()', '["410px","292px",false]',
     "места сверху хватает — подсказка над триггером по центру"),
    ("position_tooltip_without_tooltip", '', '(() => { m.positionTooltip({ querySelector: () => null }); m.positionTooltip(null); return true; })()', 'true', "negative: без .tooltip или триггера — без исключения"),
    ("mark_page_state", '', '(() => { m.markPageState("loading"); const a = [document.body.dataset.tState, document.body.attrs["aria-busy"]]; m.markPageState("error", "x".repeat(300)); const b = [document.body.dataset.tState, document.body.dataset.tStateDetail.length, document.body.attrs["aria-busy"]]; m.markPageState("ready"); return [...a, ...b, document.body.dataset.tState, "tStateDetail" in document.body.dataset]; })()', '["loading","true","error",200,"false","ready",false]',
     "флаг готовности: loading = aria-busy, error с деталью не длиннее 200, ready снимает деталь"),
    ("mark_page_state_without_body", 'document.body = null;', '(() => { m.markPageState("ready"); return true; })()', 'true', "negative: без body — без исключения"),
    ("version_chip_from_health", 'globalThis.__fetchReply["/health"] = { version: "1.3.306", commit: "abc" }; globalThis.__fields.projectGitBranch = mkEl();', 'await (async () => { m.fillVersionChipFromHealth(); await new Promise((r) => setImmediate(r)); await new Promise((r) => setImmediate(r)); const el = F().projectGitBranch; return [el.textContent, el.title]; })()', '["v1.3.306","lama-caravan v1.3.306 @ abc"]',
     "чип версии из /health на страницах без state"),
    ("version_chip_not_over_an_image_commit", 'globalThis.__fetchReply["/health"] = { version: "1.3.306" }; globalThis.__fields.projectGitBranch = mkEl({ textContent: "v1.3.306 · 018d9695", dataset: { fromState: "1" } });', 'await (async () => { m.fillVersionChipFromHealth(); await new Promise((r) => setImmediate(r)); await new Promise((r) => setImmediate(r)); return F().projectGitBranch.textContent; })()', '"v1.3.306 · 018d9695"',
     "negative: чип, написанный из state, не перезаписывается и без «git:» в тексте — у сборки образа там коммит (раньше /health стёр бы его до «v1.3.306»)"),
    ("version_chip_not_over_git_label", 'globalThis.__fetchReply["/health"] = { version: "1.3.306" }; globalThis.__fields.projectGitBranch = mkEl({ textContent: "v1 · git: main", dataset: { fromState: "1" } });', 'await (async () => { m.fillVersionChipFromHealth(); await new Promise((r) => setImmediate(r)); await new Promise((r) => setImmediate(r)); return F().projectGitBranch.textContent; })()', '"v1 · git: main"', "negative: где ветка git уже написана, чип не перезаписывается"),
    ("version_chip_without_element_or_version", 'globalThis.__fetchReply["/health"] = {};', 'await (async () => { m.fillVersionChipFromHealth(); const a = rawCalls().length; globalThis.__fields.projectGitBranch = mkEl(); m.fillVersionChipFromHealth(); await new Promise((r) => setImmediate(r)); await new Promise((r) => setImmediate(r)); return [a, F().projectGitBranch.textContent]; })()', '[0,""]', "negative: без элемента запроса нет; без версии в ответе — пусто"),
]


_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 22:
        print(f"js utils FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js utils: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0

    def blocks(pins, sink):
        return [f"try {{ reset(); {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} "
                f"catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}"
                for pid, setup, expr, _exp, _msg in pins]

    # Pins don't depend on each other: the same set run in reverse order
    # must give the same values.
    probe = (PREAMBLE + "\n".join(blocks(PINS, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(PINS)), "rev"))
             + emit("{ out, rev }"))
    harness = ROOT / "scripts" / "_js_harness.mjs"
    path = ROOT / "scripts" / ".probe_js_utils.tmp.mjs"
    path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS,
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(
            probe_args(node, harness, path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout); print(run.stderr)
        print(f"js utils FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("utils: экранирование, api, тост, форматы, готовность страницы:")
    for pid, _s, _e, expected, msg in PINS:
        want, have = json.loads(expected), got.get(pid, "\0missing")
        check(have == want, msg if have == want else
              f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:200]}"
              f"\n        получено  {json.dumps(have, ensure_ascii=False)[:200]}")
        if have != rev.get(pid, "\0missing"):
            _fail.append(f"пин {pid} зависит от порядка")
    print(f"порядок: {len(PINS)} пинов дают те же значения в обратном порядке" if not _fail else "")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print(f"js utils OK: настоящий модуль в node, {len(PINS)} пинов utils значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
