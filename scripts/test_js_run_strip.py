#!/usr/bin/env python3
"""Value snapshot: how long an assembly works, when it last did, and the strip of the last day under the cards of an on-demand group (issue #737):
run-time.js, run-day.js, run-strip.js and run-strips.js, the real modules in node with the real words of the page.

  * the words of a time: since when and for how long; the day and the hours of the last run — over a midnight, over days, within a minute, of a
    beginning nobody heard, of another year; the order and the halves of the day of each language;
  * what nobody knows is a time of its own and never an empty one: before the record began, a journal that does not read, a silence of the machine or
    of the Caravan, a silence that lasts, an answer that could not be renewed;
  * the strip: whose runs stand on it, the height that runs of one time share, the names of the deleted and of the renamed, the words under it, what a mouse
    and the arrows find, a place for every run however short;
  * what the page asks and when: the drawer is open and the board's picture says another revision, once for one revision, again after a refusal.

How it looks and what the mouse, the keys and two minutes do to it in a browser: test_js_run_strip_chrome.py.

Run: python3 scripts/test_js_run_strip.py
"""
import json

from _js_pins import run
from test_js_hidden_words import HIDDEN

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const I = await j("i18n.js");
for (const lang of ["ru", "de", "es", "zh", "ar", "en"]) await I.setLang(lang);
const { RunTime } = await j("run-time.js");
const { RunDay } = await j("run-day.js");
const { RunStrip } = await j("run-strip.js");
const { RunStrips } = await j("run-strips.js");
const { MachineDrawer } = await j("machine-drawer.js");
const { PollPace } = await j("poll-pace.js");
// It is 24.12.2026, 22:13:54 by the controller's clock.
const at = (h, m, s = 0, day = 24, month = 12, year = 2026) => Date.UTC(year, month - 1, day, h, m, s) / 1000;
const NOW = at(22, 13, 54), MIN = 60, HOUR = 3600, DAY = 86400;
const times = (lang = I.lang, now = NOW, timeZone = "UTC") => new RunTime({ lang, now: now * 1000, timeZone });
// The same words in one language, and the page's language as it was after that.
const say = async (lang, fn) => { await I.setLang(lang); try { return fn(times(lang)); } finally { await I.setLang("en"); } };
// Which of the spaces a language puts in a date, a narrow one or a plain one, is told by the node that runs this.
const plain = (one) => one.replace(/\s/g, " ");
const each = async (fn) => { const out = {}; for (const lang of ["en", "ru", "de", "es", "zh", "ar"]) out[lang] = (await say(lang, fn)).map(plain); return out; };
// Names of the pages' own invention: an assembly is c1, c2…, and what it is called now is its row's.
const ROWS = { c1: { name: "Sierra-9B", quant: "Q4" }, c2: { name: "Tango-4B", quant: "Q8" }, c9: { name: "Victor-1B", quant: "Q4" } };
const buildOf = (id) => ROWS[id] ?? null;
const ran = (cellId, from, to, over = {}) => ({ cellId, name: ROWS[cellId]?.name ?? cellId, cards: [1], from, to, former: false, ...over });
const RUNS = [ran("c1", at(8, 10), at(18, 8)), ran("c2", at(18, 9), at(18, 10)), ran("c1", at(18, 10), null)];
const answer = (over = {}) => ({ ok: true, hostId: "box", revision: "1-1", since: at(9, 0, 0, 1), heard: NOW - 5, speaks: 180, runs: RUNS, gaps: [], failed: false, ...over });
const HERE = { id: "box", online: true, lastSeen: NOW - 5, runsRevision: "1-1" };
const dayOf = (over = {}, node = HERE, said = {}) => new RunDay({ answer: answer(over), at: NOW - 5, ...said }, node, NOW);
const GROUP = { id: "g1", cards: [1], cells: [{ cellId: "c1" }, { cellId: "c2" }] };
const stripOf = (day = dayOf(), group = GROUP, over = {}) => new RunStrip(day, group, { buildOf, times: times(), ...over });
const clock = (s) => new Date(s * 1000).toISOString().slice(11, 19);
const gapsOf = (day) => day.gaps.map((gap) => [gap.why, gap.from === null ? null : clock(gap.from), clock(gap.start), clock(gap.end)]);
// A strip as it stands on the page: what is written into it, and how many times.
const drawn = (id) => {
  const el = { dataset: { runStrip: id }, writes: 0, attrs: {} };
  const part = (kept, ...names) => { const held = { ...kept }, one = {}; for (const name of names) Object.defineProperty(one, name, { get: () => held[name], set: (value) => { el.writes += 1; held[name] = value; } }); return one; };
  const bar = Object.assign(part({ innerHTML: "" }, "innerHTML"), { getAttribute: (name) => el.attrs[name] ?? null, setAttribute: (name, value) => { el.writes += 1; el.attrs[name] = value; } });
  const parts = { ".run-bar": bar, ".run-line time": part({ textContent: "" }, "textContent"), ".run-line b": part({ innerHTML: "", title: "" }, "innerHTML", "title") };
  el.querySelector = (sel) => parts[sel];
  el.words = () => parts[".run-line b"].innerHTML.replace(/<[^>]*>/g, "");
  el.lit = () => (bar.innerHTML.match(/is-lit/g) || []).length;
  return el;
};
// The page the strips live on: its drawer, open or not, one strip of a group drawn in it, and every question it sent.
const pageOf = ({ open = true, node = { ...HERE }, ask = () => Promise.resolve(answer()) } = {}) => {
  const heard = {}, page = { open, node, asked: [], patched: 0, now: NOW, ms: 0, el: drawn("g1") };
  const doc = { querySelector: (sel) => (sel === MachineDrawer.BUILDS && page.open ? {} : null), querySelectorAll: (sel) => (sel === ".run-strip" ? [page.el] : []),
    addEventListener: (type, fn) => { (heard[type] ||= []).push(fn); } };
  page.strips = new RunStrips({ clock: { now: () => page.now }, pace: new PollPace(1000, { now: () => page.ms }), timeZone: "UTC",
    ask: (host) => { page.asked.push(host); return ask(host, page.asked.length); } });
  page.strips.bind(doc, { node: () => page.node, patch: () => { page.patched += 1; } });
  page.draw = () => { const strip = page.strips.strip(page.node, GROUP, buildOf); strip.write(page.el, page.strips.light); return strip; };
  page.fire = (type, over = {}) => { const event = { type, buttons: 0, relatedTarget: {}, prevented: 0, preventDefault: () => { event.prevented += 1; }, ...over }; (heard[type] || []).forEach((fn) => fn(event)); return event; };
  // What a mouse is over: the strip at a moment of the day, the row of an assembly, or neither.
  const BAR = { dataset: { tId: "g1" }, getBoundingClientRect: () => ({ left: 10, top: 5, width: 1000, height: 12 }) };
  page.bar = { closest: (sel) => (sel === ".run-bar" ? BAR : null) };
  page.over = (moment, over = {}) => page.fire("mousemove", { target: page.bar, clientX: 10 + 1000 * (moment - (page.now - DAY)) / DAY, clientY: 11, ...over });
  page.row = (cell) => page.fire("mouseover", { target: { closest: (sel) => (sel === ".machine-builds .ui-legend-item" ? { dataset: { buildId: cell } } : null) } });
  page.away = (over = {}) => page.fire("mouseover", { target: { closest: () => null }, ...over });
  page.key = (key, over = {}) => page.fire("keydown", { key, target: page.bar, ...over });
  page.focus = (into = true) => page.fire(into ? "focusin" : "focusout", { target: page.bar });
  return page;
};
const settle = () => new Promise((done) => setImmediate(done));
const read = async (over) => { const page = pageOf(over); page.draw(); await settle(); page.draw(); return page; };
const reset = () => {};
"""

PINS = [
    # ── the words of a time (run-time.js) ──
    ("lasted", "", "await say('ru', () => [-5, 0, 59, 60, 59 * MIN + 59, HOUR, 4 * HOUR + 3 * MIN, DAY - 1, DAY, DAY + 59 * MIN, 3 * DAY + 16 * HOUR].map(RunTime.lasted))",
     '["меньше минуты","меньше минуты","меньше минуты","1\u00a0мин","59\u00a0мин","1\u00a0ч","4\u00a0ч 3\u00a0мин","23\u00a0ч 59\u00a0мин","1\u00a0дн.","1\u00a0дн.","3\u00a0дн. 16\u00a0ч"]',
     "два старших числа длительности: первая минута — словами, ровный час и ровные сутки без нуля; negative: отрицательной длительности нет"),
    ("running", "", "await say('ru', (w) => [w.running(at(18, 10)), w.running(NOW - 20), w.running(at(6, 6, 58, 21)), w.running(NOW - DAY), w.running(NOW - DAY + 1), w.running(at(10, 0, 0, 30, 12, 2025))])",
     '["с 18:10 · 4\u00a0ч 3\u00a0мин","с 22:13 · меньше минуты","с 21 дек. · 3\u00a0дн. 16\u00a0ч","с 23 дек. · 1\u00a0дн.","с 22:13 · 23\u00a0ч 59\u00a0мин","с 30 дек. 2025 г. · 359\u00a0дн. 12\u00a0ч"]',
     "работающая: час начала и длительность; от суток — день начала, с годом, если год другой"),
    ("last", "", """await say('ru', (w) => [w.last(at(18, 9), at(18, 10)), w.last(at(23, 55, 0, 23), at(0, 10)), w.last(at(9, 0, 0, 21), at(9, 0, 0, 24)), w.last(at(18, 9, 3), at(18, 9, 50)),
         w.last(null, at(6, 28)), w.last(at(9, 0, 0, 30, 12, 2025), at(9, 5, 0, 30, 12, 2025)), w.last(at(9, 0, 0, 30, 12, 2025), at(9, 0, 0, 3, 1)), w.last(at(6, 0, 0, 23), at(5, 59, 59)), w.last(at(6, 0, 0, 23), at(6, 0))].map(plain))""",
     '["24 дек. · 18:09–18:10","24 дек. · 23:55–00:10","21–24 дек.","24 дек. · 18:09","24 дек. · 06:28","30 дек. 2025 г. · 09:00–09:05","30 дек. 2025 г. – 3 янв. 2026 г.","24 дек. · 06:00–05:59","23–24 дек."]',
     "остановленная: день остановки и часы; через полночь — день остановки; сутки и дольше — дни; внутри минуты — одно время; начала не слышали — один час остановки"),
    ("languages", "", "await each((w) => [w.running(at(18, 10)), w.running(at(6, 6, 58, 21)), w.last(at(18, 9), at(18, 10)), w.last(at(9, 0, 0, 21), at(9, 0, 0, 24)), w.runningWhole(at(18, 10)), w.lastWhole(at(18, 9), at(18, 10))])",
     """{"en":["since 06:10 PM · 4 h 3 min","since Dec 21 · 3 d 16 h","Dec 24 · 06:09–06:10 PM","Dec 21 – 24","Running since December 24, 2026 at 6:10 PM","Last ran December 24, 2026, 6:09 – 6:10 PM, 1 min"],
         "ru":["с 18:10 · 4 ч 3 мин","с 21 дек. · 3 дн. 16 ч","24 дек. · 18:09–18:10","21–24 дек.","Работает с 24 декабря 2026 г. в 18:10","Последний раз работала 24 декабря 2026 г., 18:09–18:10, 1 мин"],
         "de":["seit 18:10 · 4 Std. 3 Min.","seit 21. Dez. · 3 T. 16 Std.","24. Dez. · 18:09–18:10","21.–24. Dez.","Läuft seit 24. Dezember 2026 um 18:10","Lief zuletzt 24. Dezember 2026, 18:09–18:10 Uhr, 1 Min."],
         "es":["desde 18:10 · 4 h 3 min","desde 21 dic · 3 d 16 h","24 dic · 18:09–18:10","21–24 dic","En ejecución desde 24 de diciembre de 2026 a las 18:10","Última ejecución: 24 de diciembre de 2026, 18:09–18:10, 1 min"],
         "zh":["18:10 起 · 4 小时 3 分钟","12月21日 起 · 3 天 16 小时","12月24日 · 18:09–18:10","12/21 – 12/24","自 2026年12月24日 18:10 起运行","上次运行：2026/12/24 18:09–18:10，1 分钟"],
         "ar":["منذ 06:10 م · 4 س 3 د","منذ 21 ديسمبر · 3 ي 16 س","24 ديسمبر · 06:09–06:10 م","21–24 ديسمبر","يعمل منذ 24 ديسمبر 2026 في 6:10 م","آخر تشغيل 24 ديسمبر 2026، 6:09–6:10 م، 1 د"]}""",
     "шесть языков: порядок и знаки своего языка; половина суток, общая для двух часов, написана один раз, в конце; подсказка — полные день и часы"),
    ("zones", "", "[times('en', NOW, 'Asia/Tokyo').last(at(18, 9), at(18, 10)), times('en').last(at(11, 58), at(12, 3)), times('en').last(at(23, 55, 0, 23), at(0, 10)), times('en').last(at(18, 9, 3), at(18, 9, 50))]",
     '["Dec 25 · 03:09–03:10 AM","Dec 24 · 11:58 AM–12:03 PM","Dec 24 · 11:55 PM–12:10 AM","Dec 24 · 06:09 PM"]',
     "час и день — в поясе браузера; негатив: разные половины суток написаны обе, у одного времени — своя"),

    # ── what nobody knows (run-day.js) ──
    ("day_states", "", "[new RunDay({}, HERE, NOW), new RunDay({ error: 'no answer' }, HERE, NOW), dayOf({ failed: true, since: NOW - 5, runs: [] }), dayOf()].map((day) => [day.state, gapsOf(day)])",
     '[["reading",[]],["failed",[["unread",null,"22:13:00","22:13:54"]]],["failed",[["unread",null,"22:13:00","22:13:54"]]],["read",[]]]',
     "ответа ещё нет — читаю, и штриховки нет; журнал не прочитался или сервер не ответил — вся полоса штриховка с причиной до «сейчас», а не пустой день"),
    ("day_before", "", """[dayOf({ since: at(17, 30) }), dayOf({ since: at(17, 30), gaps: [{ from: at(12, 0), to: at(12, 40), silent: "machine" }, { from: at(17, 0), to: at(18, 0), silent: "caravan" }] }),
         dayOf({ since: null }), dayOf({ since: at(9, 0, 0, 1) }), dayOf({ since: NOW + 60 })].map(gapsOf)""",
     """[[["before",null,"22:13:00","17:30:00"]],[["before",null,"22:13:00","17:30:00"],["caravan","17:00:00","17:30:00","18:00:00"]],[["before",null,"22:13:00","22:13:54"]],[],[["before",null,"22:13:00","22:13:54"]]]""",
     "до начала записи — штриховка; молчание до начала записи второй раз не сказано; без начала записи — весь день; negative: записи старше суток — штриховки нет"),
    ("day_silent_before", "", "gapsOf(dayOf({ gaps: [{ from: at(12, 0), to: at(12, 40), silent: 'machine' }, { from: at(21, 0, 0, 23), to: at(23, 0, 0, 23), silent: 'caravan' }, { from: at(1, 0, 0, 23), to: at(2, 0, 0, 23), silent: 'machine' }] }))",
     '[["machine","12:00:00","12:00:00","12:40:00"],["caravan","21:00:00","22:13:00","23:00:00"]]',
     "молчание раньше: штриховка на своё время и со своей причиной; начатое до суток — с начала суток, своё начало помнит; старше суток — нет"),
    ("day_silent_now", "", """[[HERE, {}], [{ ...HERE, lastSeen: NOW - 180 }, {}], [{ ...HERE, lastSeen: NOW - 181, online: false }, {}], [{ ...HERE, lastSeen: NOW - 720 }, {}], [{ ...HERE, lastSeen: null, online: false }, { heard: NOW - 600 }],
         [{ ...HERE, lastSeen: null, online: false }, { heard: null }]].map(([node, over]) => { const day = dayOf(over, node); return [day.mute === null ? null : clock(day.mute), day.muteWho, gapsOf(day)]; })""",
     """[[null,"unread",[]],[null,"unread",[]],["22:10:53","machine",[["mute","22:10:53","22:10:53","22:13:54"]]],["22:01:54","caravan",[["mute","22:01:54","22:01:54","22:13:54"]]],
         ["22:03:54","machine",[["mute","22:03:54","22:03:54","22:13:54"]]],[null,"unread",[]]]""",
     "молчит сейчас: от последнего отчёта до «сейчас», когда прошло больше 3 минут; картина страницы ещё говорит «на связи» — молчит сам Караван; после перезапуска Каравана последний отчёт говорит журнал"),
    ("day_unread_after", "", """[dayOf({}, HERE, { error: "no answer", at: at(22, 0) }), dayOf({}, { ...HERE, lastSeen: at(21, 50), online: false }, { error: "no answer", at: at(22, 0) })]
         .map((day) => [day.state, day.muteWho, gapsOf(day), day.runs.map((run) => clock(run.end))])""",
     """[["read","unread",[["mute","22:00:00","22:00:00","22:13:54"]],["18:08:00","18:10:00","22:00:00"]],["read","machine",[["mute","21:50:00","21:50:00","22:13:54"]],["18:08:00","18:10:00","21:50:00"]]]""",
     "новый ответ не пришёл — прежний верен до своей минуты, дальше штриховка; машина замолчала раньше — с её последнего отчёта"),
    ("day_runs", "", """dayOf({ runs: [ran("c1", at(20, 0), null), ran("c2", null, at(9, 0)), ran("c1", at(1, 0, 0, 23), at(22, 14, 0, 23)), ran("c2", at(1, 0, 0, 23), at(22, 13, 0, 23)), ran("c2", null, null)] })
         .runs.map((run) => [run.cellId, run.from === null ? null : clock(run.from), clock(run.start), clock(run.end)])""",
     '[["c1","01:00:00","01:00:00","22:14:00"],["c2",null,"09:00:00","09:00:00"],["c1","20:00:00","20:00:00","22:13:54"],["c2",null,"22:13:54","22:13:54"]]',
     "отрезки по порядку: идёт — до «сейчас»; начала не слышали — точка на конце; задел сутки — остаётся; кончился раньше — нет"),

    # ── whose runs, and how they stand (run-strip.js) ──
    ("whose", "", """[stripOf(dayOf({ runs: [...RUNS, ran("c9", at(20, 0), at(20, 5)), ran("c8", at(20, 0), at(20, 5), { cards: [0] }), ran("c2", at(5, 0), at(6, 0), { cards: null }), ran("c9", at(5, 0), at(6, 0), { cards: null }), ran("c9", at(7, 0), at(7, 5), { cards: [0, 1] })] })),
         stripOf(dayOf({ runs: [ran("c8", at(20, 0), at(20, 5), { cards: [0] }), ran("c9", at(20, 6), at(20, 7), { cards: [1] }), ran("c7", at(20, 8), at(20, 9), { cards: [2] })] }), { ...GROUP, cards: [0, 1] })]
         .map((strip) => strip.runs.map((run) => `${run.cellId} ${clock(run.start)}`))""",
     '[["c2 05:00:00","c9 07:00:00","c1 08:10:00","c2 18:09:00","c1 18:10:00","c9 20:00:00"],["c8 20:00:00","c9 20:06:00"]]',
     "на полосе все запуски на картах группы, сборок вне группы тоже; карт запуска никто не назвал — только если сборка своя; negative: чужая карта — не здесь"),
    ("height", "", """stripOf(dayOf({ runs: [ran("c1", at(1, 0), at(5, 0)), ran("c2", at(2, 0), at(3, 0)), ran("c9", at(3, 0), at(4, 0)), ran("c2", at(4, 30), at(6, 0)), ran("c1", at(6, 0), at(7, 0)), ran("c2", at(8, 0), at(10, 0)), ran("c1", at(8, 30), at(9, 0)), ran("c9", at(8, 40), at(9, 30))] }))
         .runs.map((run) => [run.cellId, run.row, run.share.rows])""",
     '[["c1",0,2],["c2",1,2],["c9",1,2],["c2",1,2],["c1",0,1],["c2",0,3],["c1",1,3],["c9",2,3]]',
     "работают сразу — делят высоту: каждая на своём месте от начала до конца, освободившееся берёт следующая; одна — вся высота, и рядом с той, что началась в минуту её конца"),
    ("names", "", """(() => { const rows = { a: { name: "Sierra-9B", quant: "Q4" }, b: { name: "Sierra-9B", quant: "Q8" }, c: { name: "Tango-4B", quant: "Q4" }, d: { name: "Tango-4B", quant: "Q4" }, e: { name: "Uniform-2B", quant: "" } };
         const runs = [ran("a", at(1, 0), at(1, 5)), ran("b", at(2, 0), at(2, 5)), ran("c", at(3, 0), at(3, 5)), ran("d", at(4, 0), at(4, 5)), ran("e", at(5, 0), at(5, 5), { name: "Uniform-2B" }), ran("e", at(6, 0), at(6, 5), { name: "Whiskey-7B", former: true }),
           ran("gone", at(7, 0), at(7, 5), { name: "Xray-3B" }), ran("nameless", at(8, 0), at(8, 5), { name: "" })];
         return new RunStrip(dayOf({ runs }), { id: "g", cards: [1], cells: [] }, { buildOf: (id) => rows[id] ?? null, times: times() }).runs.map((run) => run.of.name); })()""",
     '["Sierra-9B · Q4","Sierra-9B · Q8","Tango-4B · Q4 · c","Tango-4B · Q4 · d","Uniform-2B","Whiskey-7B","Xray-3B","nameless"]',
     "имя — как у строки сборки; модель сменили или сборку удалили — прежнее имя из журнала; одинаковые различает квант, потом номер; имени нет нигде — номер"),

    # ── the words under the strip ──
    ("sum", "", """(() => { const of = (over, node, said) => stripOf(dayOf(over, node, said)).sum();
         const gap = { from: at(5, 0), to: at(5, 40), silent: "machine" }, silent = { ...HERE, lastSeen: at(22, 1), online: false };
         return [of(), of({ runs: [] }), of({ runs: [ran("c1", at(1, 0, 0, 20), null)] }), of({ gaps: [gap] }), of({}, silent), of({ gaps: [gap] }, silent), of({ runs: [], gaps: [gap] }),
           of({ since: at(17, 30) }), of({ since: at(17, 30), runs: [ran("c1", at(1, 0, 0, 20), null)] }), of({ since: at(17, 30) }, silent), of({ failed: true, since: NOW - 5, runs: [] }),
           stripOf(new RunDay({}, HERE, NOW)).sum(), stripOf(new RunDay({ error: "x" }, HERE, NOW)).sum()]; })()""",
     '["3 starts in 24\u00a0h","no change in 24\u00a0h","no change in 24\u00a0h","3 starts, no data for 40\u00a0min","3 starts, no data for 12\u00a0min","3 starts, no data for 52\u00a0min","no change, no data for 40\u00a0min","2 starts since 05:30 PM","no change since 05:30 PM","2 starts since 05:30 PM, no data for 12\u00a0min","The journal of runs could not be read","Reading the journal of runs…","The journal of runs could not be read"]',
     "итог под полосой: сколько запусков началось за сутки; без данных сколько-то — рядом с числом, и слов «за сутки» тогда нет; первый день — с какого часа; не прочитан и читается — разные слова; "
     "negative: работающая с позавчера — не запуск этих суток"),
    ("sum_ru", "", """await say("ru", (w) => { const of = (over, node = HERE) => stripOf(dayOf(over, node), GROUP, { times: w }).sum(), many = (n) => Array.from({ length: n }, (_, i) => ran("c1", at(1, 0) + i * 60, at(1, 0) + i * 60 + 30));
         return [of({ runs: many(63) }), of({ runs: many(1) }), of({ runs: [] }), of({ runs: many(63) }, { ...HERE, lastSeen: at(22, 1), online: false }), of({ since: at(17, 30) })]; })""",
     '["за сутки 63 запуска","за сутки 1 запуск","за сутки смен не было","63 запуска, 12\u00a0мин без данных","с 17:30 — 2 запуска"]',
     "слова заметки 23796, пункты 7, 10 и 12"),
    ("a_run_through_a_silence", "", """[stripOf(dayOf({ runs: [ran("c1", at(8, 0), at(18, 0))], gaps: [{ from: at(12, 0), to: at(12, 40), silent: "machine" }, { from: at(17, 50), to: at(18, 20), silent: "machine" }] })),
         stripOf(dayOf({ runs: [ran("c1", at(8, 0), at(18, 0)), ran("c2", at(9, 0), at(11, 0))], gaps: [{ from: at(12, 0), to: at(12, 40), silent: "caravan" }] })), stripOf(dayOf({ since: at(17, 30), runs: [ran("c1", at(1, 0, 0, 20), null)] }))]
         .map((strip) => [strip.gaps.map((gap) => [gap.why, clock(gap.start), clock(gap.end)]), strip.sum()])""",
     '[[[["machine","18:00:00","18:20:00"]],"1 start, no data for 20\u00a0min"],[[["caravan","12:00:00","12:40:00"]],"2 starts, no data for 40\u00a0min"],[[],"no change since 05:30 PM"]]',
     "тот же запуск до молчания и после него не прерван: штриховка только там, где его нет; один из двух сразу занял половину высоты — на другой молчание видно; работает с позавчера — её отрезок полный и до начала записи, а под полосой всё равно «с 17:30»: "
     "кто работал рядом с ней раньше, никто не записал"),
    ("a_short_silence", "", """[at(12, 1, 35), at(12, 0, 7)].map((to) => stripOf(dayOf({ runs: [ran("c1", at(8, 0), at(12, 0))], gaps: [{ from: at(12, 0), to, silent: "caravan" }] })))
         .map((strip) => [strip.gaps.map((gap) => [gap.why, clock(gap.start), clock(gap.end)]), strip.sum(), strip.say(strip.marks[1])])""",
     '[[[["caravan","12:00:00","12:01:35"]],"1 start, no data for 1\u00a0min","12:00–12:01 PM · the caravan was not running"],[[["caravan","12:00:00","12:00:07"]],"1 start, no data for under a minute","12:00 PM · the caravan was not running"]]',
     "сколько бы ни длилось время без данных, оно заштриховано и названо: Караван не записал 95 с, а отчёт машины говорит 180 с"),
    ("marks_said", "", """(() => { const strip = (over, node, said) => said_(stripOf(dayOf(over, node, said))), said_ = (one) => one.marks.map((mark) => one.say(mark));
         const silent = { ...HERE, lastSeen: at(22, 1), online: false };
         return [strip(), strip({ since: at(17, 30), gaps: [{ from: at(19, 0), to: at(19, 40), silent: "machine" }, { from: at(20, 0), to: at(20, 40), silent: "caravan" }], runs: [ran("c2", null, at(18, 0))] }), strip({}, silent), strip({ runs: [ran("c2", null, null)] }, { ...silent, online: true }),
           strip({ runs: [] }, HERE, { error: "x", at: at(22, 0) })]; })()""",
     '[["Sierra-9B · 08:10 AM–06:08 PM · 9\u00a0h 58\u00a0min","Tango-4B · 06:09–06:10 PM · 1\u00a0min","Sierra-9B · since 06:10 PM · 4\u00a0h 3\u00a0min"],'
     '["before 05:30 PM · no records","Tango-4B · 06:00 PM","07:00–07:40 PM · the machine was silent","08:00–08:40 PM · the caravan was not running"],'
     '["Sierra-9B · 08:10 AM–06:08 PM · 9\u00a0h 58\u00a0min","Tango-4B · 06:09–06:10 PM · 1\u00a0min","Sierra-9B · since 06:10 PM, last report at 10:01 PM","since 10:01 PM · the machine does not answer"],'
     '["Tango-4B","since 10:01 PM · the caravan does not answer"],["The journal of runs could not be read"]]',
     "под мышью: имя, часы и длительность; у идущей — с какого часа, при молчании — и час последнего отчёта; у штриховки — причина; negative: начала не слышали — длительности нет"),

    # ── what is lit ──
    ("light", "", """(() => { const strip = stripOf(dayOf({ gaps: [{ from: at(12, 0), to: at(12, 40), silent: "machine" }], runs: [...RUNS, ran("c1", at(1, 0), at(1, 30), { name: "Whiskey-7B", former: true }), ran("c2", null, at(2, 0))] }));
         const lit = (light) => { const one = strip.lit(light); return one && [one.words, [...(one.runs || [])].map((run) => clock(run.start)), one.gap?.why ?? "", strip.marks.indexOf(one.mark)]; };
         const key = (n) => ({ group: "g1", key: strip.marks[n].key });
         return [lit(null), lit({ cell: "c1" }), lit({ cell: "c2" }), lit({ cell: "c9" }), lit(key(0)), lit(key(2)), lit(key(3)), lit({ group: "g2", key: strip.marks[2].key }), lit({ group: "g1", key: "run c1 1 1" })]; })()""",
     '[null,["Sierra-9B · 2 starts · 14\u00a0h 1\u00a0min",["08:10:00","18:10:00"],"",-1],["Tango-4B · 2 starts",["02:00:00","18:09:00"],"",-1],null,'
     '["Whiskey-7B · 01:00–01:30 AM · 30\u00a0min",["01:00:00"],"",0],["Sierra-9B · 08:10 AM–06:08 PM · 9\u00a0h 58\u00a0min",["08:10:00","18:10:00"],"",2],["Tango-4B · 06:09–06:10 PM · 1\u00a0min",["02:00:00","18:09:00"],"",3],null,null]',
     "строка сборки зажигает все её запуски и их сумму, отрезок — себя и остальные запуски своей сборки; negative: запуски под прежней моделью — не этой строки; начало одного неизвестно — суммы времени нет; чужая полоса и отрезок, которого нет, не горят"),
    ("a_gap_lit", "", """(() => { const strip = stripOf(dayOf({ gaps: [{ from: at(19, 0), to: at(19, 40), silent: "machine" }], runs: [ran("c1", at(8, 10), at(18, 8))] })), mark = strip.marks[1], one = strip.lit({ group: "g1", key: mark.key });
         return [one.words, one.gap === mark, one.runs === undefined, strip.parts(one).match(/class="[^"]*"/g)]; })()""",
     '["07:00–07:40 PM · the machine was silent",true,true,["class=\\"is-lit\\""]]',
     "штриховка под мышью горит одна"),
    ("live", "", """(() => { const looks = (strip, light = null) => [...strip.parts(strip.lit(light)).matchAll(/<i data-run-of="(\\w+)"(?: class="([\\w-]*)")?/g)].map(([, cell, look]) => `${cell} ${look || "-"}`);
         const strip = stripOf(), silent = stripOf(dayOf({}, { ...HERE, lastSeen: at(22, 1), online: false })), idle = stripOf(dayOf({ runs: RUNS.slice(0, 2) }));
         return [looks(strip), looks(silent), looks(idle), looks(strip, { cell: "c2" }), looks(strip, { group: "g1", key: strip.marks[0].key })]; })()""",
     '[["c1 is-live","c2 -","c1 is-live"],["c1 -","c2 -","c1 -"],["c1 -","c2 -"],["c1 -","c2 is-lit","c1 -"],["c1 is-lit","c2 -","c1 is-lit"]]',
     "цвет — у всех запусков той, что работает сейчас; машина молчит или никто не работает — цвета нет; что-то горит — цвет только у него"),

    # ── the mouse and the arrows ──
    ("at", "", """(() => { const strip = stripOf(dayOf({ gaps: [{ from: at(5, 0), to: at(6, 0), silent: "machine" }], runs: [ran("c1", at(8, 0), at(18, 0)), ran("c2", at(9, 0), at(11, 0)), ran("c2", at(20, 0), at(20, 0, 30))] }));
         const under = (h, m, down = 0.5, day = 24) => { const mark = strip.at((at(h, m, 0, day) - (NOW - DAY)) / DAY, down); return mark && (mark.why || `${mark.cellId} ${clock(mark.start)}`); };
         return [under(10, 0, 0.2), under(10, 0, 0.8), under(15, 0, 0.9), under(5, 30), under(18, 30), under(19, 50), under(20, 1), under(3, 0), strip.at(0, 0).cellId, strip.at(1, 1).cellId, stripOf(dayOf({ runs: [] })).at(0.5, 0.5)]; })()""",
     '["c1 08:00:00","c2 09:00:00","c1 08:00:00","machine","c1 08:00:00","c2 20:00:00","c2 20:00:00","c1 08:00:00","c1","c2",null]',
     "под мышью — отрезок на её высоте, штриховка на своём месте, а рядом с тонким отрезком — ближайший; negative: пустые сутки ничего не говорят"),
    ("steps", "", """(() => { const strip = stripOf(dayOf({ gaps: [{ from: at(5, 0), to: at(6, 0), silent: "machine" }] })), nth = (mark) => strip.marks.indexOf(mark), keys = strip.marks.map((mark) => mark.key), none = stripOf(dayOf({ runs: [] }));
         return [keys, [[undefined, 0], [undefined, -1], [undefined, -Infinity], [undefined, Infinity], [keys[0], 1], [keys[0], -1], [keys[3], 1], [keys[3], -1], [keys[2], -Infinity], [keys[1], Infinity]].map(([key, by]) => nth(strip.step(key, by))), none.step(undefined, 0), none.step("run c1 1 1", 1)]; })()""",
     """[["gap 1798088400 1","run c1 1798099800 1","run c2 1798135740 1","run c1 1798135800 1"],[3,3,0,3,1,0,3,2,0,3],null,null]""",
     "стрелки идут по времени, штриховка — тоже шаг; за край не выходят; Home и End — концы суток; отрезка уже нет — с последнего; пустой полосе идти некуда"),
    ("twins", "", """stripOf(dayOf({ runs: [ran("c1", at(1, 0), at(1, 0)), ran("c1", at(1, 0), at(1, 1)), ran("c1", null, at(2, 0)), ran("c1", null, at(2, 0))] })).marks.map((mark) => mark.key)""",
     """["run c1 1798074000 1","run c1 1798074000 2","run c1 1798077600 1","run c1 1798077600 2"]""",
     "у каждого отрезка свой ключ, и у двух с одним началом — тоже"),

    # ── the markup ──
    ("markup", "", """(() => { const strip = stripOf(dayOf({ since: at(23, 0, 0, 23), runs: [ran("c1", at(10, 13), null), ran("c2", at(16, 13), at(16, 13, 1))] })); const html = strip.html();
         return [html.replace(/<div class="run-bar"[^>]*>/, "<BAR>"), html.match(/<div class="run-bar"([^>]*)>/)[1].trim()]; })()""",
     '["<div class=\\"run-strip\\" data-run-strip=\\"g1\\"><BAR><s data-run-gap=\\"before\\" style=\\"--at:0.000%;--wide:3.264%\\"></s><i data-run-of=\\"c1\\" class=\\"is-live\\" style=\\"--at:50.000%;--wide:50.000%;--row:0;--rows:2\\"></i>'
     '<i data-run-of=\\"c2\\" style=\\"--at:75.000%;--wide:0.001%;--row:1;--rows:2\\"></i></div><div class=\\"run-line\\"><time>10:13 PM</time><b title=\\"2 starts since 11:00 PM\\"><span><bdi>2 starts since 11:00 PM</bdi></span></b><span>now</span></div></div>",'
     '"role=\\"slider\\" tabindex=\\"0\\" data-t=\\"run-strip\\" data-t-id=\\"g1\\" aria-label=\\"Who ran on this GPU in the last 24\u00a0h\\" aria-valuemin=\\"1\\" aria-valuemax=\\"3\\" aria-valuenow=\\"3\\" aria-valuetext=\\"2 starts since 11:00 PM\\""]',
     "разметка: места и ширина — доли суток, слева время сутки назад, справа «сейчас»; для чтеца — ползунок по отрезкам со словами"),
    ("name_gives_way", "", """(() => { const strip = stripOf(dayOf({ gaps: [{ from: at(5, 0), to: at(6, 0), silent: "machine" }] })), line = (light) => strip.line(strip.lit(light)); return [line(null), line({ group: "g1", key: strip.marks[0].key }),
         line({ group: "g1", key: strip.marks[2].key }), line({ cell: "c1" })]; })()""",
     '[["3 starts, no data for 1\u00a0h","<span><bdi>3 starts, no data for 1\u00a0h</bdi></span>"],["05:00–06:00 AM · the machine was silent","<span><bdi>05:00–06:00 AM</bdi> · <bdi>the machine was silent</bdi></span>"],'
     '["Tango-4B · 06:09–06:10 PM · 1\u00a0min","<bdi>Tango-4B</bdi><span> · <bdi>06:09–06:10 PM</bdi> · <bdi>1\u00a0min</bdi></span>"],["Sierra-9B · 2 starts · 14\u00a0h 1\u00a0min","<bdi>Sierra-9B</bdi><span> · <bdi>2 starts</bdi> · <bdi>14\u00a0h 1\u00a0min</bdi></span>"]]',
     "у имени под полосой своё место: в узком окне сокращается оно, а не часы после него; каждый факт читается в своём направлении; negative: у итога и у штриховки имени нет"),
    ("markup_escaped", "", """(() => { const strip = new RunStrip(dayOf({ runs: [ran('<i id="x">', at(1, 0), at(1, 5), { name: '<b>"n"</b>' })] }), { id: '"><u>', cards: [1], cells: [] }, { times: times() }), html = strip.html({ group: '"><u>', key: strip.marks[0].key });
         return [/<u>|<b>"|<i id/.test(html), html.includes("&lt;b&gt;&quot;n&quot;&lt;/b&gt;")]; })()""",
     '[false,true]', "имя из журнала и номера — текст, а не разметка"),
    ("hidden_word", "", """await each(() => { const strip = new RunStrip(dayOf({ runs: [ran("gone", at(1, 0), at(1, 5), { name: "serve ‹hidden›" })] }), GROUP, { buildOf, times: times() }), light = { group: "g1", key: strip.marks[0].key }, el = drawn("g1");
         strip.write(el, light); return [strip.runs[0].of.name, String(/‹hidden›/.test(strip.html(light) + el.querySelector(".run-line b").title + Object.values(el.attrs).join(" ")))]; })""",
     json.dumps({lang: [f"serve {word}", "false"] for lang, word in HIDDEN.items()}, ensure_ascii=False, separators=(",", ":")),
     "имя, часть которого видит только администратор: слово на языке страницы стоит и в строке, и в подсказке, и в словах для чтения вслух"),
    ("within_a_minute", "", """[at(22, 13, 0), at(22, 13, 59), at(22, 14, 0)].map((now) => stripOf(new RunDay({ answer: answer({ since: at(17, 30) }), at: now }, { ...HERE, lastSeen: now }, now)).parts(null)).map((parts, i, all) => parts === all[0])""",
     '[true,true,false]', "полоса двигается по целым минутам: внутри минуты её разметка та же, и писать нечего; левый край первого дня тоже стоит"),

    # ── what the page asks, and what is lit between two drawings (run-strips.js) ──
    ("asks", "", """await (async () => { const page = pageOf({ open: false, ask: (host, n) => Promise.resolve(answer({ revision: n < 2 ? "1-1" : "1-3" })) }), seen = [];
         const now = async (what) => { await settle(); page.draw(); await settle(); seen.push([what, page.asked.length, page.patched]); };
         page.draw(); await now("shut"); page.open = true; page.fire("builds-open"); await now("opened"); await now("the same");
         page.node.runsRevision = "1-2"; await now("a run began"); await now("its answer is newer"); page.node.runsRevision = "1-3"; await now("the board caught up"); page.open = false; page.node.runsRevision = "1-4"; await now("shut again");
         return [seen, [...new Set(page.asked)]]; })()""",
     '[[["shut",0,0],["opened",1,1],["the same",1,1],["a run began",2,2],["its answer is newer",2,2],["the board caught up",2,2],["shut again",2,2]],["box"]]',
     "вопрос уходит, когда ящик открыт и картина доски говорит о другом номере, один раз на номер; negative: каждую секунду, при закрытом ящике и там, где ответ уже новее картины, вопроса нет"),
    ("asks_again", "", """await (async () => { const page = await read({ ask: (host, n) => (n === 2 ? Promise.reject(new Error("busy")) : Promise.resolve(answer({ revision: n < 2 ? "1-1" : "1-2" }))) }), seen = [];
         const now = async () => { const strip = page.draw(); await settle(); seen.push([page.asked.length, strip.sum(), page.strips.said.error]); };
         page.now = NOW + 60; page.node = { ...HERE, runsRevision: "1-2", lastSeen: NOW + 60 }; await now(); page.now = NOW + 120; await now(); page.ms = 1999; await now(); page.ms = 2000; await now(); await now(); return seen; })()""",
     '[[2,"3 starts in 24\u00a0h","busy"],[2,"3 starts, no data for 2\u00a0min","busy"],[2,"3 starts, no data for 2\u00a0min","busy"],[3,"3 starts, no data for 2\u00a0min",""],[3,"3 starts in 24\u00a0h",""]]',
     "ответ не пришёл — прежний остаётся и верен до своей минуты, дальше штриховка; спрашиваю снова, но не чаще, чем велит шаг опроса; пришёл — штриховки нет"),
    ("asks_until_the_journal_is_read", "", """await (async () => { const unread = { failed: true, since: NOW - 5, runs: [ran("c1", at(18, 10), null)] }, seen = [];
         const page = pageOf({ ask: (host, n) => Promise.resolve(answer(n < 4 ? unread : {})) });
         const now = async (ms) => { Object.assign(page, { ms, now: NOW + ms / 1000, node: { ...HERE, lastSeen: NOW + ms / 1000 } }); page.draw(); await settle(); const strip = page.draw();
           seen.push([page.asked.length, strip.sum(), gapsOf(strip.day).map(([why, , , end]) => [why, end]), strip.runs.map((run) => run.cellId), strip.live.size]); };
         for (const ms of [0, 1999, 2000, 5999, 6000]) await now(ms); page.open = false; await now(300_000); page.open = true; await now(600_000); return seen; })()""",
     '''[[1,"The journal of runs could not be read",[["unread","22:13:54"]],["c1"],1],[1,"The journal of runs could not be read",[["unread","22:13:55"]],["c1"],1],[2,"The journal of runs could not be read",[["unread","22:13:56"]],["c1"],1],[2,"The journal of runs could not be read",[["unread","22:13:59"]],["c1"],1],[3,"The journal of runs could not be read",[["unread","22:14:00"]],["c1"],1],[3,"The journal of runs could not be read",[["unread","22:18:54"]],["c1"],1],[4,"3 starts in 24\u00a0h",[],["c1","c2","c1"],1]]''',
     "журнал не прочитан, модели те же, номер тот же: это не ответ — спрашиваю снова через 2, 4, 8 с, пока ящик открыт; всё до «сейчас» под штриховкой, а запуск, который сервер слышал сам, виден; "
     "прочитан — штриховки нет; negative: при закрытом ящике вопроса нет"),
    ("another_machine", "", """await (async () => { let give; const page = pageOf({ ask: (host) => (host === "box" ? new Promise((done) => { give = done; }) : Promise.resolve(answer({ hostId: host, runs: [] }))) });
         page.draw(); page.node = { ...HERE, id: "other" }; const before = page.draw().sum(); give(answer()); await settle(); const late = page.draw().sum(); await settle(); const after = page.draw().sum();
         return [page.asked, before, late, after, page.strips.strip({ ...HERE, id: "" }, GROUP, buildOf).sum()]; })()""",
     '[["box","other"],"Reading the journal of runs…","Reading the journal of runs…","no change in 24\u00a0h","Reading the journal of runs…"]',
     "страница ушла на другую машину: ответ прежней не показан, спрошена новая; negative: у машины без номера не спрашиваю"),
    ("the_mouse", "", """await (async () => { const page = await read(), seen = [], now = (what) => seen.push([what, page.el.words(), page.el.lit()]);
         page.over(at(12, 0)); now("segment"); page.over(at(18, 9, 30)); now("another"); page.over(at(12, 0), { buttons: 1 }); now("a button is down"); page.row("c1"); now("row"); page.row("c9"); now("a row with no run"); page.away(); now("away");
         page.over(at(12, 0)); page.fire("mouseout", { relatedTarget: null }); now("out of the window"); page.over(at(12, 0)); page.fire("mouseout"); now("to another part"); page.draw(); now("drawn anew"); return seen; })()""",
     '[["segment","Sierra-9B · 08:10 AM–06:08 PM · 9\u00a0h 58\u00a0min",2],["another","Tango-4B · 06:09–06:10 PM · 1\u00a0min",1],["a button is down","Tango-4B · 06:09–06:10 PM · 1\u00a0min",1],["row","Sierra-9B · 2 starts · 14\u00a0h 1\u00a0min",2],'
     '["a row with no run","3 starts in 24\u00a0h",0],["away","3 starts in 24\u00a0h",0],["out of the window","3 starts in 24\u00a0h",0],["to another part","Sierra-9B · 08:10 AM–06:08 PM · 9\u00a0h 58\u00a0min",2],["drawn anew","Sierra-9B · 08:10 AM–06:08 PM · 9\u00a0h 58\u00a0min",2]]',
     "мышь на отрезке и на строке меняет слова и свет, ушла — снова итог; перерисовка света не гасит; negative: пока мышь нажата, ничего не меняется; у сборки без запусков — итог"),
    ("the_keys", "", """await (async () => { const page = await read(), seen = [], now = (what) => seen.push([what, page.el.words(), page.el.attrs["aria-valuenow"]]), press = (key, over) => page.key(key, over).prevented;
         page.focus(); now("came"); const stopped = [press("ArrowLeft")]; now("left"); press("ArrowLeft"); press("ArrowLeft"); now("the first"); press("End"); now("end"); press("Home"); now("home"); press("ArrowRight"); now("right");
         stopped.push(press("ArrowLeft", { altKey: true }), press("Tab"), press("a")); now("not ours"); page.focus(false); now("left the strip"); page.focus(); now("came back");
         page.over(at(18, 30)); now("the mouse"); press("ArrowLeft"); now("the keys go on from it"); page.away(); now("the mouse is away"); return [seen, stopped]; })()""",
     '[[["came","Sierra-9B · since 06:10 PM · 4\u00a0h 3\u00a0min","3"],["left","Tango-4B · 06:09–06:10 PM · 1\u00a0min","2"],["the first","Sierra-9B · 08:10 AM–06:08 PM · 9\u00a0h 58\u00a0min","1"],["end","Sierra-9B · since 06:10 PM · 4\u00a0h 3\u00a0min","3"],'
     '["home","Sierra-9B · 08:10 AM–06:08 PM · 9\u00a0h 58\u00a0min","1"],["right","Tango-4B · 06:09–06:10 PM · 1\u00a0min","2"],["not ours","Tango-4B · 06:09–06:10 PM · 1\u00a0min","2"],["left the strip","3 starts in 24\u00a0h","3"],["came back","Tango-4B · 06:09–06:10 PM · 1\u00a0min","2"],'
     '["the mouse","Sierra-9B · since 06:10 PM · 4\u00a0h 3\u00a0min","3"],["the keys go on from it","Tango-4B · 06:09–06:10 PM · 1\u00a0min","2"],["the mouse is away","Tango-4B · 06:09–06:10 PM · 1\u00a0min","2"]],[1,0,0,0]]',
     "клавиатура приходит на последний отрезок, стрелки ходят по отрезкам, Home и End — к концам; ушла — итог, вернулась — на прежний; мышь и клавиши продолжают друг друга; negative: чужие клавиши и сочетания — странице"),
    ("writes_little", "", """await (async () => { const page = await read(), seen = []; const now = () => { const was = page.el.writes; page.draw(); seen.push(page.el.writes - was); };
         now(); page.now = at(22, 13, 59); now(); page.now = at(22, 14, 1); now(); now(); page.over(at(12, 0)); const lit = page.el.writes; page.over(at(12, 1)); page.over(at(13, 0)); seen.push(page.el.writes - lit); return seen; })()""",
     '[0,0,2,0,0]', "в полосу пишется только новое: внутри минуты — ничего, на новой минуте — отрезки и время слева; мышь идёт по тому же отрезку — ничего"),
]

if __name__ == "__main__":
    raise SystemExit(run("run strip", "_js_run_strip_probe.mjs", PREAMBLE, PINS))
