#!/usr/bin/env python3
"""Snapshot of the benchmarks page (issue #31): static/js/bench-compare.js, bench-charts.js and
benchmarks-page.js, pinned by value in node against the real modules.

What is pinned: the comparison rule (only one source AND one version make a pair; absence is no
verdict), the cells (a missing number is blank — never 0, never «—»), the group tallies and the
order (center first, the uncomparable after the compared), the scatter math (log axis, the value
frontier, the kill zone strictly dearer-and-worse), the cost bars (cheap first), the SVG markup
(the kill zone appears on a click and goes on a second), the kinds of work under every benchmark
and their legend (issue #332: a kind nothing measures is said, no vocabulary draws nothing, a kind
the vocabulary lacks is shown marked), and the page itself: boot renders every
section ready and asks how the sources stand (#776: the server reads those that are due, the page
orders nothing itself), looks again while one is being read, a model with no values draws empty
cells, and a language change repaints. Negative pins throughout: no data → no zero, cross-source →
no verdict.

Run: python3 scripts/test_js_benchmarks_page.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const docListeners = {};
document.addEventListener = (t, fn) => { (docListeners[t] ||= []).push(fn); };
document.body = { dataset: {}, attrs: {}, setAttribute(k, v) { this.attrs[k] = v; } };
const C = await import(pathToFileURL(process.env.JS_ROOT + "/bench-compare.js").href);
const CH = await import(pathToFileURL(process.env.JS_ROOT + "/bench-charts.js").href);
const P = await import(pathToFileURL(process.env.JS_ROOT + "/benchmarks-page.js").href);
const I = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
const mkEl = (props = {}) => ({ innerHTML: "", textContent: "", hidden: true, dataset: {}, attrs: {}, listeners: {},
  addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); }, setAttribute(k, v) { this.attrs[k] = v; }, ...props });
const F = () => globalThis.__fields;
const settle = async () => { for (let i = 0; i < 8; i++) await new Promise((r) => setImmediate(r)); };
const boot = async () => { for (const fn of docListeners.DOMContentLoaded) await fn(); await settle(); };
// A page whose four seconds between two looks are none.
const hurried = async (act) => { const real = globalThis.setTimeout; globalThis.setTimeout = (fn) => setImmediate(fn); try { return await act(); } finally { globalThis.setTimeout = real; } };
const looks = async () => { for (let i = 0; i < 6; i++) await settle(); };
const copy = (value) => JSON.parse(JSON.stringify(value));
// What the page asked the server of the benchmarks, in order.
const wire = () => globalThis.__fetchCalls.filter((c) => c.path.startsWith("/api/benchmarks/")).map((c) => `${c.method} ${c.path.replace("/api/benchmarks/", "")}`);
const chip = (id) => (F().benchmarksRoot.innerHTML.match(new RegExp(`bench-src-chip is-(\\w+)" data-t="bench-source-chip" data-t-id="${id}"`)) || [])[1];
const cell = (id) => (F().benchmarksRoot.innerHTML.match(new RegExp(`data-t="bench-cell" data-t-id="${id}"[^>]*>([^<]*)<`)) || [])[1];
const pressRefresh = async () => { await docListeners.click.at(-1)({ target: { closest: (sel) => (sel === '[data-act="refresh"]' ? {} : null) } }); await looks(); };
const toasted = () => { F().toast = { textContent: "", classList: { add() {}, remove() {} } }; return () => F().toast.textContent; };
// The page's answer: two groups, four kinds of work (front shown by none), three benchmarks, two our-models, one reading with costs.
const ANSWER = {
  ok: true,
  catalogue: {
    checked: "2026-11-12",
    groups: [
      { id: "agentic", labelKey: "benchGroupAgentic", descKey: "benchGroupAgenticDesc" },
      { id: "code", labelKey: "benchGroupCode2", descKey: "benchGroupCode2Desc" },
    ],
    kinds: [
      { id: "front", labelKey: "benchKindFront", descKey: "benchKindFrontDesc" },
      { id: "back", labelKey: "benchKindBack", descKey: "benchKindBackDesc" },
      { id: "planning", labelKey: "benchKindPlanning", descKey: "benchKindPlanningDesc" },
      { id: "overall", labelKey: "benchKindOverall", descKey: "benchKindOverallDesc" },
    ],
    benches: [
      { key: "terminal_bench", group: "agentic", name: "Terminal-Bench", version: "4.1 and 4.0", snapshot: "2026-11-12", source: "tbench", url: "https://www.tbench.ai", descKey: "benchDescTerminalBench", anchorsKey: "benchAnchorTerminalBench", unit: "%", shows: ["back", "planning"] },
      { key: "livebench_overall", group: "code", name: "LiveBench Overall", version: "2.0", snapshot: "2026-11-12", source: "livebench", url: "https://livebench.ai", descKey: "benchDescLivebenchOverall", anchorsKey: "benchAnchorLivebenchOverall", unit: "%", shows: ["overall"] },
      { key: "livebench_coding", group: "code", name: "LiveBench Coding", version: "2.0", snapshot: "2026-11-12", source: "livebench", url: "https://livebench.ai", descKey: "benchDescLivebenchCoding", anchorsKey: "benchAnchorLivebenchCoding", unit: "%", shows: ["back"] },
    ],
    sources: [
      { id: "livebench", name: "LiveBench", url: "https://livebench.ai", descKey: "benchSourceLivebench" },
      { id: "tbench", name: "Terminal-Bench", url: "https://www.tbench.ai", descKey: "benchSourceTbench" },
      { id: "aa", name: "Artificial Analysis", url: "https://artificialanalysis.ai", descKey: "benchSourceAa" },
    ],
    resources: [{ name: "LiveBench", url: "https://livebench.ai" }, { name: "LMArena", url: "https://lmarena.ai" }],
  },
  models: [
    { id: "Qwen3-Coder", name: "Qwen3-Coder", kind: "local", format: "gguf", slug: "qwen3-coder",
      values: { livebench_overall: { value: 70, version: "2.0", snapshot: "20261106", cost: 2.5, source: "livebench" },
                terminal_bench: { value: 50, version: "4.1", snapshot: "2026-09-22", source: "tbench" } },
      links: { aa: "https://artificialanalysis.ai/models/qwen3-coder" } },
    { id: "gpt-x", name: "gpt-x", kind: "cloud", account: "A key", slug: "gpt-x",
      values: { livebench_overall: { value: 80, version: "2.0", snapshot: "20261106", cost: 9, source: "livebench" },
                terminal_bench: { value: 60, version: "4.0", snapshot: "2026-09-22", source: "tbench" } },
      links: { aa: "https://artificialanalysis.ai/models/gpt-x", hf: "https://huggingface.co/models?search=gpt-x" } },
    { id: "weak-local", name: "weak-local", kind: "local", format: "gguf", slug: "weak-local",
      values: { livebench_overall: { value: 60, version: "2.0", snapshot: "20261106", cost: 1, source: "livebench" } },
      links: {} },
  ],
  sources: { livebench: { state: "ready", rows: 3, snapshot: "2026-11-06", error: "", ageHours: 1 },
             tbench: { state: "ready", rows: 2, snapshot: "2026-09-22", error: "", ageHours: 2 },
             aa: { state: "cache", rows: 0, snapshot: "", error: "", ageHours: null } },
  readings: {
    livebench: { snapshot: "2026-11-06", rows: [
      { name: "gpt-x", slug: "gpt-x", values: { livebench_overall: { value: 80, cost: 9 }, livebench_coding: { value: 85, cost: 9 } } },
      { name: "Qwen3-Coder", slug: "qwen3-coder", values: { livebench_overall: { value: 70, cost: 2.5 }, livebench_coding: { value: 75, cost: 2.5 } } },
      { name: "cheap-weak", slug: "cheap-weak", values: { livebench_overall: { value: 40, cost: 0.5 } } },
      { name: "dear-weak", slug: "dear-weak", values: { livebench_overall: { value: 30, cost: 12 } } },
      { name: "weak-local", slug: "weak-local", values: { livebench_overall: { value: 60, cost: 1 } } },
      { name: "no-cost", slug: "no-cost", values: { livebench_overall: { value: 99 } } },
    ] },
    tbench: { snapshot: "2026-09-22", rows: [
      { name: "gpt-x", slug: "gpt-x", values: { terminal_bench: { value: 60, version: "4.0" } } },
    ] },
  },
};
const reset = () => {
  localStorage.clear();
  globalThis.__fields = { benchmarksRoot: mkEl(), userChip: mkEl(), userChipName: mkEl(), userMenu: mkEl(), projectGitBranch: mkEl() };
  globalThis.__fetchCalls.length = 0;
  globalThis.__fetchReply = {
    "/api/benchmarks/page": JSON.parse(JSON.stringify(ANSWER)),
    "/api/benchmarks/page/status": { ok: true, sources: JSON.parse(JSON.stringify(ANSWER.sources)) },
    "/api/benchmarks/page/refresh": { ok: true, started: ["livebench", "tbench"] },
    "/api/auth/me": { enabled: true, authenticated: true, user: "owner", role: "admin" },
    "/health": { version: "1.3.0", commit: "abc" },
  };
};
reset();
"""

PINS = [
    # ---- the comparison rule ----
    ("comparable_same_source_version", "",
     r"""[C.BenchCompare.comparable({value: 1, source: "tbench", version: "4.1"}, {value: 2, source: "tbench", version: "4.1"}), C.BenchCompare.comparable({value: 1, source: "tbench", version: "4.0"}, {value: 2, source: "tbench", version: "4.1"}), C.BenchCompare.comparable({value: 1, source: "tbench", version: "4.0"}, {value: 2, source: "aa-coding", version: "4.0"})]""",
     '[true,false,false]',
     "сравнимо только внутри одного источника И одной версии; 4.0 ≠ 4.1, реестр ≠ прогон AA"),

    ("comparable_absence", "",
     r"""[C.BenchCompare.comparable(undefined, {value: 1}), C.BenchCompare.comparable({value: 1}, null), C.BenchCompare.comparable({}, {})]""",
     '[false,false,false]',
     "negative: отсутствие не сравнимо ни с чем — нет пары, нет вердикта"),

    ("verdict", "",
     r"""[C.BenchCompare.verdict({value: 50, source: "s", version: "v"}, {value: 60, source: "s", version: "v"}), C.BenchCompare.verdict({value: 50, source: "s", version: "v"}, {value: 40, source: "s", version: "v"}), C.BenchCompare.verdict({value: 50, source: "s", version: "v"}, {value: 50, source: "s", version: "v"}), C.BenchCompare.verdict({value: 50, source: "s", version: "v"}, {value: 99, source: "s", version: "w"})]""",
     '["better","worse","equal",""]',
     "вердикт: лучше/хуже/равно, и пусто для другой версии"),

    ("cell_text_absence_is_blank", "",
     r"""[C.BenchCompare.cellText(undefined, "%"), C.BenchCompare.cellText(null, "%"), C.BenchCompare.cellText({}, "%"), C.BenchCompare.cellText({value: 0}, "%")]""",
     '["","","","0"]',
     "negative: нет данных — пустая клетка, не ноль и не прочерк; измеренный ноль — это ноль"),

    ("cell_text_units", "",
     r"""[C.BenchCompare.cellText({value: 1538.2768}, "Elo"), C.BenchCompare.cellText({value: 83.9611}, "%")]""",
     '["1538","83.96"]',
     "Elo целым, проценты с двумя знаками"),

    ("group_summary_counts_only_comparable", "",
     r"""(() => { const models = [ {id: "c", values: {k: {value: 50, source: "s", version: "v"}}}, {id: "a", values: {k: {value: 60, source: "s", version: "v"}, j: {value: 90, source: "s", version: "v"}}}, {id: "b", values: {k: {value: 99, source: "s", version: "OTHER"}}} ]; const s = C.BenchCompare.groupSummary(models, "c", ["k", "j"]); return [s.get("a"), s.get("b"), s.get("c")]; })()""",
     '[{"better":1,"worse":0,"equal":0,"measured":2},{"better":0,"worse":0,"equal":0,"measured":1},{"better":0,"worse":0,"equal":0,"measured":1}]',
     "итоги группы: другая версия не считается ни победой, ни поражением; центр не соревнуется"),

    ("order_center_first_uncomparable_last", "",
     r"""(() => { const models = [ {id: "z", name: "z", values: {k: {value: 99, source: "s", version: "OTHER"}}}, {id: "c", name: "c", values: {k: {value: 50, source: "s", version: "v"}}}, {id: "a", name: "a", values: {k: {value: 60, source: "s", version: "v"}}} ]; return C.BenchCompare.ordered(models, "c", ["k"]).map((m) => m.id); })()""",
     '["c","a","z"]',
     "порядок: центр первый, сравнимые по победам, несравнимый после них — не угадан в конец по нулю"),

    # ---- the scatter math ----
    ("points_need_both_numbers", "",
     r"""(() => { const rows = [ {name: "a", slug: "a", values: {k: {value: 50, cost: 2}}}, {name: "b", slug: "b", values: {k: {value: 60}}}, {name: "c", slug: "c", values: {k: {cost: 1}}}, {name: "d", slug: "d", values: {k: {value: 70, cost: 0}}}, {name: "e", slug: "e", values: {}} ]; return CH.ScatterMath.points(rows, "k").map((p) => p.slug); })()""",
     '["a"]',
     "negative: точка только когда есть И балл, И стоимость > 0; отсутствие не рисуется нулём"),

    ("log_axis", "",
     r"""[CH.ScatterMath.logPos(1, 1, 100), CH.ScatterMath.logPos(10, 1, 100), CH.ScatterMath.logPos(100, 1, 100), CH.ScatterMath.logPos(5, 5, 5)]""",
     '[0,0.5,1,0.5]',
     "лог-ось: 1→0, 10→середина, 100→1; одна точка — середина"),

    ("log_ticks", "",
     r"""CH.ScatterMath.ticks(0.5, 100)""",
     '[1,10,100]',
     "подписи оси — степени десяти в диапазоне"),

    ("value_frontier", "",
     r"""(() => { const pts = [ {slug: "dear-weak", cost: 10, value: 30}, {slug: "cheap-mid", cost: 1, value: 50}, {slug: "dear-strong", cost: 8, value: 70}, {slug: "mid-weak", cost: 4, value: 40} ]; return CH.ScatterMath.frontier(pts).map((p) => p.slug); })()""",
     '["cheap-mid","dear-strong"]',
     "граница ценности: дорого-слабое и средне-слабое не на ней — дешевле есть лучше"),

    ("kill_zone_strict", "",
     r"""(() => { const clicked = {cost: 5, value: 60}; return [ CH.ScatterMath.inKillZone({cost: 6, value: 50}, clicked), CH.ScatterMath.inKillZone({cost: 5, value: 50}, clicked), CH.ScatterMath.inKillZone({cost: 6, value: 60}, clicked), CH.ScatterMath.inKillZone({cost: 4, value: 50}, clicked), CH.ScatterMath.inKillZone({cost: 6, value: 50}, null) ]; })()""",
     '[true,false,false,false,false]',
     "зона отсева: строго дороже И строго хуже; граница не убивает; без клика зоны нет"),

    ("cost_bars_cheap_first", "",
     r"""CH.CostBars.ranked([{slug: "b", cost: 9, value: 80}, {slug: "a", cost: 2.5, value: 70}, {slug: "c", cost: 2.5, value: 75}]).map((p) => p.slug)""",
     '["c","a","b"]',
     "полосы: дешёвые первые, при равной стоимости лучший балл первый"),

    # ---- the renderers ----
    ("scatter_markup", "",
     r"""(() => { const pts = CH.ScatterMath.points(ANSWER.readings.livebench.rows, "livebench_overall"); const h = new CH.BenchScatter({points: pts}).html(null); return [h.includes('data-t="bench-scatter-point" data-t-id="gpt-x"'), h.includes('data-t="bench-frontier"'), h.includes("bench-kill"), h.includes('data-t-id="no-cost"')]; })()""",
     '[true,true,false,false]',
     "scatter: точки и пунктир границы есть, зоны отсева без клика нет, модель без стоимости не точка"),

    ("scatter_click_kill_zone", "",
     r"""(() => { const pts = CH.ScatterMath.points(ANSWER.readings.livebench.rows, "livebench_overall"); const chart = new CH.BenchScatter({points: pts}); const clicked = chart.html("qwen3-coder"); const cleared = chart.html(null); return [clicked.includes('data-t="bench-kill-zone"'), /class="bench-point is-killed" data-t="bench-scatter-point" data-t-id="dear-weak"/.test(clicked), !cleared.includes("bench-kill")]; })()""",
     '[true,true,true]',
     "клик по средней модели рисует зону и красит дорого-слабое в серое; повторный клик (null) снимает"),

    ("scatter_empty_is_empty", "",
     r"""new CH.BenchScatter({points: []}).html(null)""",
     '""',
     "negative: нет точек — нет графика, а не пустые оси с нулём"),

    ("bars_markup", "",
     r"""(() => { const pts = CH.ScatterMath.points(ANSWER.readings.livebench.rows, "livebench_overall"); const h = new CH.BenchCostBars({points: pts}).html(); const at = (s) => h.indexOf('data-t-id="' + s + '"'); return [at("cheap-weak") < at("qwen3-coder"), at("qwen3-coder") < at("gpt-x"), h.includes("$0.50"), h.includes("$9.00")]; })()""",
     '[true,true,true,true]',
     "полосы в разметке: дешёвые выше, стоимости подписаны"),

    # ---- the page ----
    ("boot_renders_every_section", "",
     r"""await (async () => { await boot(); const h = F().benchmarksRoot.innerHTML; return [h.includes('data-t="bench-intro"'), h.includes('data-t="bench-sources"'), h.includes('data-t="bench-tabs"'), h.includes('data-t="bench-ours"'), h.includes('data-t="bench-charts"'), h.includes('data-t="bench-resources"'), document.body.dataset.tState]; })()""",
     '[true,true,true,true,true,true,"ready"]',
     "загрузка: все разделы нарисованы, страница ready"),

    # ---- when the sources are read (#776) ----
    ("opening_asks_how_the_sources_stand_once", "",
     r"""await (async () => { await boot(); await looks(); return wire(); })()""",
     '["GET page","GET page/status"]',
     "открытие: ответ страницы и один вопрос о состоянии источников; своего заказа на чтение (POST) страница не шлёт"),

    # The first opening of a caravan that has read nothing: the question has the sources read, and what they bring comes to the open page.
    ("a_source_being_read_comes_to_the_open_page", "",
     r"""await hurried(async () => { const whole = copy(ANSWER), empty = copy(ANSWER), seen = [];
       empty.sources.livebench = { state: "idle", rows: 0, snapshot: "", error: "", ageHours: null }; delete empty.readings.livebench; empty.models.forEach((m) => { delete m.values.livebench_overall; });
       const reading = copy(empty); reading.sources.livebench.state = "loading";
       const answers = [empty, reading, reading, whole];
       globalThis.__fetchReply["/api/benchmarks/page"] = () => { if (F().benchmarksRoot.innerHTML) seen.push(chip("livebench")); return answers.length > 1 ? answers.shift() : answers[0]; };
       globalThis.__fetchReply["/api/benchmarks/page/status"] = { ok: true, sources: reading.sources };
       await boot(); await looks();
       return [wire(), seen, chip("livebench"), cell("Qwen3-Coder:livebench_overall")]; })""",
     '[["GET page","GET page/status","GET page","GET page","GET page"],["loading","loading","loading"],"ready","70"]',
     "источник читается — его состояние видно сразу, страница смотрит снова каждые 4 с, числа приходят без перезагрузки; дочитан — вопросы кончились"),

    ("numbers_stay_while_a_source_is_read_again", "",
     r"""await (async () => { const said = globalThis.__fetchReply["/api/benchmarks/page/status"]; said.sources.livebench.state = "loading"; await boot(); const h = F().benchmarksRoot.innerHTML; return [chip("livebench"), chip("tbench"), h.includes('data-t="bench-scatter-point" data-t-id="gpt-x"')]; })()""",
     '["loading","ready",true]',
     "источник читают заново: сказано «читается», прежние числа на экране"),

    # The index of Artificial Analysis is no reading of the page's: a cache, whose numbers stay when its list did not come (#776).
    ("a_cache_that_was_not_read_says_why_and_keeps_its_numbers", "",
     r"""await (async () => { const said = (why) => { for (const path of ["/api/benchmarks/page", "/api/benchmarks/page/status"]) globalThis.__fetchReply[path].sources.aa.error = why; };
       const page = globalThis.__fetchReply["/api/benchmarks/page"]; page.catalogue.benches.push({ key: "aa_intelligence", group: "code", name: "AA Index", version: "v5", source: "aa", url: "", descKey: "", anchorsKey: "", unit: "", shows: [] }); page.models[0].values.aa_intelligence = { value: 41.5, version: "v5", source: "aa" };
       const look = async () => { await boot(); const h = F().benchmarksRoot.innerHTML, shown = h.match(/data-t="bench-source-chip" data-t-id="aa" title="([^"]*)".*?<small>([^<]*)</) || []; return [chip("aa"), shown[1], shown[2], cell("Qwen3-Coder:aa_intelligence"), h.includes('data-t="bench-tab" data-t-id="aa"')]; };
       const well = await look(); said("no index on the list"); return [well, await look()]; })()""",
     '[["cache","cache","cache","41.5",false],["error","failed · did not answer: no index on the list","failed","41.5",false]]',
     "список индекса не прочитан: его источник говорит «не ответил» и почему, прежнее число на экране, своей вкладки у источника по-прежнему нет"),

    ("a_source_read_to_its_end_meanwhile_is_looked_at_again", "",
     r"""await (async () => { const early = copy(ANSWER); early.sources.livebench.state = "loading"; delete early.readings.livebench; const answers = [early, copy(ANSWER)];
       globalThis.__fetchReply["/api/benchmarks/page"] = () => (answers.length > 1 ? answers.shift() : answers[0]);
       await boot(); return [wire(), chip("livebench"), F().benchmarksRoot.innerHTML.includes('data-t="bench-scatter-point" data-t-id="gpt-x"')]; })()""",
     '[["GET page","GET page/status","GET page"],"ready",true]',
     "источник дочитан между ответом страницы и вопросом о состоянии: страница берёт ответ ещё раз, числа не ждут следующего открытия"),

    ("no_answer_about_the_sources_leaves_the_page_as_it_is", 'globalThis.__fetchReply["/api/benchmarks/page/status"] = { __status: 502, error: "down" };',
     r"""await (async () => { const toast = toasted(); await boot(); await looks(); return [wire(), toast(), chip("livebench"), F().benchmarksRoot.innerHTML.includes('data-t="bench-ours"')]; })()""",
     '[["GET page","GET page/status"],"","ready",true]',
     "negative: на вопрос о состоянии ответа нет — страница показывает, что есть, и ничего об этом не пишет"),

    ("the_button_has_every_source_read_and_the_page_looks_until_they_are", "",
     r"""await hurried(async () => { await boot(); await looks(); globalThis.__fetchCalls.length = 0;
       const reading = copy(ANSWER); reading.sources.livebench.state = "loading"; reading.sources.tbench.state = "loading"; const answers = [reading, reading, copy(ANSWER)], seen = [];
       globalThis.__fetchReply["/api/benchmarks/page"] = () => { seen.push(chip("tbench")); return answers.length > 1 ? answers.shift() : answers[0]; };
       await pressRefresh(); return [wire(), seen, chip("tbench")]; })""",
     '[["POST page/refresh","GET page","GET page","GET page"],["ready","loading","loading"],"ready"]',
     "«Обновить источники»: один заказ, все источники показаны как читаемые, страница смотрит снова, пока они не прочитаны"),

    ("a_look_that_brought_nothing_takes_no_number_away", "",
     r"""await hurried(async () => { await boot(); await looks(); const reading = copy(ANSWER); reading.sources.livebench.state = "loading"; const answers = [reading, { __status: 502, error: "down" }, copy(ANSWER)], seen = [];
       globalThis.__fetchReply["/api/benchmarks/page"] = () => { seen.push([chip("livebench"), cell("Qwen3-Coder:livebench_overall")]); return answers.length > 1 ? answers.shift() : answers[0]; };
       await pressRefresh(); return [seen, chip("livebench"), cell("Qwen3-Coder:livebench_overall")]; })""",
     '[[["ready","70"],["loading","70"],["loading","70"]],"ready","70"]',
     "источник читают, и на один взгляд страницы ответа нет: прежние числа на экране, через 4 с страница смотрит снова"),

    # #769: a caravan that has not read its settings refuses what it takes for an edit, and the button said nothing of any refusal.
    ("refused_refresh_is_said_to_who_pressed", 'globalThis.__fetchReply["/api/benchmarks/page/refresh"] = { __status: 409, error: "the sources are not read now" };',
     r"""await (async () => { const toast = toasted(); await boot(); const itself = toast(); await pressRefresh(); return [itself, toast()]; })()""",
     '["","the sources are not read now"]',
     "«Обновить источники» отказано — слова отказа видны; negative: при открытии страница тоста не пишет"),

    ("absence_cells_are_blank", "",
     r"""await (async () => { const reply = globalThis.__fetchReply["/api/benchmarks/page"]; reply.models[0].values = {}; await boot(); const h = F().benchmarksRoot.innerHTML; const cells = [...h.matchAll(/data-t="bench-cell"[^>]*>([^<]*)</g)].map((m) => m[1]); return [cells.every((c) => c !== "—" && c !== "0"), h.includes(I.t("benchNoData"))]; })()""",
     '[true,true]',
     "negative: модель без значений — пустые клетки и «no data» в подсказке, не ноль и не прочерк"),

    ("cross_source_no_verdict", "",
     r"""await (async () => { await boot(); const h = F().benchmarksRoot.innerHTML; const tb = [...h.matchAll(/class="([^"]*)" data-t="bench-cell" data-t-id="[^"]*:terminal_bench"/g)]; return tb.length > 0 && tb.every((m) => !m[1].includes("is-better") && !m[1].includes("is-worse")); })()""",
     'true',
     "negative: terminal_bench 4.1 против 4.0 — числа есть, вердикта нет (разные версии)"),

    ("same_source_verdict_painted", "",
     r"""await (async () => { await boot(); const h = F().benchmarksRoot.innerHTML; return h.includes("is-better") && h.includes("is-worse"); })()""",
     'true',
     "livebench 2.0 у обеих моделей — вердикты лучше/хуже нарисованы"),

    ("center_marked", "",
     r"""await (async () => { await boot(); const h = F().benchmarksRoot.innerHTML; return h.includes('data-t="bench-model-col" data-t-id="Qwen3-Coder"') && /is-center/.test(h); })()""",
     'true',
     "центральная модель (первая) помечена is-center"),

    ("source_tab_shows_whole_board", "",
     r"""await (async () => { await boot(); const page = new P.BenchmarksPage(document); page.data = globalThis.__fetchReply["/api/benchmarks/page"]; page.tab = "livebench"; const h = page.sourceHtml("livebench"); return [h.includes('data-t-id="cheap-weak"'), h.includes('data-t-id="no-cost"'), h.includes("is-ours"), h.includes("2026-11-06")]; })()""",
     '[true,true,true,true]',
     "вкладка источника: вся доска (не только наши), наши строки помечены, снимок в подвале"),

    ("charts_footer_names_source_and_snapshot", "",
     r"""await (async () => { await boot(); const h = F().benchmarksRoot.innerHTML; const foot = h.split('data-t="bench-chart-foot"')[1] || ""; return [foot.includes("LiveBench"), foot.includes("2026-11-06"), foot.includes(I.t("benchExcluded", { n: 1 }))]; })()""",
     '[true,true,true]',
     "подвал графика: источник, дата снимка и сколько не нарисовано без стоимости"),

    # ---- the kinds of work (issue #332) ----
    ("kinds_under_each_benchmark", "",
     r"""await (async () => { await boot(); const h = F().benchmarksRoot.innerHTML; const row = h.split('data-t="bench-row" data-t-id="terminal_bench"')[1].split("</tr>")[0]; return [...row.matchAll(/data-t="bench-kind" data-t-id="([^"]+)" title="([^"]*)">([^<]*)</g)].map((m) => [m[1], m[3], m[2].replace(/&#39;/g, "'") === I.t(m[1] === "back" ? "benchKindBackDesc" : "benchKindPlanningDesc")]); })()""",
     '[["back","Back end",true],["planning","Planning",true]]',
     "под названием бенчмарка — его виды работы по порядку каталога, фраза простыми словами в подсказке"),

    ("legend_names_every_kind_and_its_benches", "",
     r"""await (async () => { await boot(); const h = F().benchmarksRoot.innerHTML; const legend = h.split('data-t="bench-kinds-legend"')[1].split("</section>")[0]; const rows = [...legend.matchAll(/data-t="bench-kind-row" data-t-id="([^"]+)" data-t-state="([^"]+)"/g)].map((m) => m[1] + ":" + m[2]); const back = legend.split('data-t-id="back"')[1].split("</tr>")[0]; const front = legend.split('data-t-id="front"')[1].split("</tr>")[0]; return [rows, back.includes("Terminal-Bench, LiveBench Coding"), front.includes(I.t("benchKindNone")), h.indexOf('data-t="bench-kinds-legend"') < h.indexOf('data-t="bench-ours"')]; })()""",
     '[["front:none","back:shown","planning:shown","overall:shown"],true,true,true]',
     "легенда: каждый вид работы и бенчмарки страницы, что его показывают; фронт, которого не меряет никто, назван вслух; легенда над таблицами"),

    ("no_vocabulary_draws_nothing", "",
     r"""await (async () => { delete globalThis.__fetchReply["/api/benchmarks/page"].catalogue.kinds; await boot(); const h = F().benchmarksRoot.innerHTML; return [h.includes('data-t="bench-kinds-legend"'), h.includes('data-t="bench-kind"'), h.includes(I.t("benchKindNone")), h.includes('data-t="bench-ours"')]; })()""",
     '[false,false,false,true]',
     "negative: каталог без словаря видов (старый контроллер) — ни легенды, ни меток, ни «не меряет»: страница не знает и не гадает"),

    ("unknown_kind_shown_not_hidden", "",
     r"""await (async () => { globalThis.__fetchReply["/api/benchmarks/page"].catalogue.benches[1].shows = ["overall", "politeness"]; await boot(); const h = F().benchmarksRoot.innerHTML; return [/class="bench-kind is-unknown" data-t="bench-kind" data-t-id="politeness">politeness</.test(h), /data-t-id="overall" title="[^"]+">Overall score</.test(h)]; })()""",
     '[true,true]',
     "negative: вид, которого нет в словаре, нарисован ключом и помечен — дефект виден, а не спрятан; соседний вид на месте"),

    ("source_tab_heads_carry_kinds", "",
     r"""await (async () => { await boot(); const page = new P.BenchmarksPage(document); page.data = globalThis.__fetchReply["/api/benchmarks/page"]; const h = page.sourceHtml("livebench"); return [...h.matchAll(/data-t="bench-kind" data-t-id="([^"]+)"/g)].map((m) => m[1]); })()""",
     '["overall","back"]',
     "вкладка источника: в шапке столбцов тоже виды работы каждого бенчмарка"),

    ("kinds_follow_the_language", "",
     r"""await (async () => { await boot(); await I.setLang("ru"); const h = F().benchmarksRoot.innerHTML; const said = [h.includes('data-t-id="back" title="' + I.t("benchKindBackDesc") + '">Бэк<'), h.includes(I.t("benchKindsTitle")), h.includes(I.t("benchKindNone"))]; await I.setLang("en"); return said; })()""",
     '[true,true,true]',
     "смена языка перерисовывает виды работы и легенду словарём"),

    ("lang_change_repaints", "",
     r"""await (async () => { await boot(); await I.setLang("ru"); const h = F().benchmarksRoot.innerHTML; const said = h.includes("Наши модели"); await I.setLang("en"); return said; })()""",
     'true',
     "смена языка перерисовывает страницу словарём"),

    ("load_failure_is_named", "",
     r"""await (async () => { globalThis.__fetchReply["/api/benchmarks/page"] = { __status: 500, error: "down" }; await boot(); const h = F().benchmarksRoot.innerHTML; return [h.includes('data-t="bench-empty"'), document.body.dataset.tState]; })()""",
     '[true,"ready"]',
     "negative: отказ API — названная ошибка в пустом разделе, страница не зависает в loading"),
]


def main():
    if len(PINS) < 20:
        print(f"js benchmarks-page FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    return run("js benchmarks-page", ".probe_js_benchmarks_page.tmp.mjs", PREAMBLE, PINS, stubs="form")


if __name__ == "__main__":
    sys.exit(main())
