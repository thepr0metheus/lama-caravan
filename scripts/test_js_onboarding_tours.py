#!/usr/bin/env python3
"""Snapshot of static/js/onboarding-tours.js — which tour, and when.

What's pinned by value: picking the step set from the page's state (the
tr editor shown in a cell's Settings tab → the editor tour; standalone Routing → the
Routing tour; otherwise → the board tour); the board's and editor's step
anchors (this is data, and a step with a nonexistent anchor is a step nobody
will ever see); button captions from i18n; the language picker on the
welcome step calls setLang and redraws the tour; tour strings get merged into
the language table when it loads; the editor's first open starts its tour
after 0.9s — only if nothing was touched in that window, and only once (a flag).

The tour engine and i18n are stubs recording their calls; `document.getElementById`
is a dict; MutationObserver is a stub fired by hand.

Run: python3 scripts/test_js_onboarding_tours.py
"""
import functools
import json
import os
import re
import subprocess
import sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402
from _css_rules import CssRules  # noqa: E402

STUBS = "onboarding,i18n,i18n-data,board-view"

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
globalThis.__view = { isMachine: false };
globalThis.__stubValues = { "i18n-data.Counting": { of: () => ({ figure: String, tenth: value => value.toFixed(1) }) }, "board-view.BOARD_VIEW": globalThis.__view, "i18n-data.LANGS": [{ code: "en", emoji: "🍔", label: "English" }, { code: "ru", emoji: "🥟", label: "Русский" }], "i18n-data.messages": { en: {}, ru: {} }, "i18n.lang": "en" };
globalThis.__loaded = []; globalThis.__timers = []; globalThis.setTimeout = (fn, ms) => { globalThis.__timers.push({ fn, ms }); return 0; };
globalThis.__observers = []; globalThis.MutationObserver = class { constructor(cb) { this.cb = cb; this.targets = []; this.disconnected = false; globalThis.__observers.push(this); } observe(el) { this.targets.push(el); } disconnect() { this.disconnected = true; } fire() { this.cb(); } };
const docListeners = {}; document.addEventListener = (t, fn) => { (docListeners[t] ||= []).push(fn); }; document.removeEventListener = (t, fn) => { const l = docListeners[t] || []; const i = l.indexOf(fn); if (i >= 0) l.splice(i, 1); };
document.createElement = () => ({ className: "", innerHTML: "", listeners: {}, addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); } });
globalThis.__q = {}; document.querySelector = (sel) => (Object.prototype.hasOwnProperty.call(globalThis.__q, sel) ? globalThis.__q[sel] : null);
globalThis.__stubReturns = { "i18n.t": (k) => "T:" + k, "i18n-data.onLanguageLoaded": (fn) => { globalThis.__loaded.push(fn); } };
const m = await import(pathToFileURL(process.env.JS_ROOT + "/onboarding-tours.js").href);
// A machine's page as its builder draws it, to hold the machine tour's anchors to what the page draws (scripts/_tour_anchors.mjs).
const B = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href);
const MH = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href);
const { drawn } = await import("./_tour_anchors.mjs");
const S = await import(pathToFileURL(process.env.JS_ROOT + "/onboarding-strings.js").href);
const F = () => globalThis.__fields;
let tours = [], buttons = null, autos = [], langCalls = [];
const reset = () => { globalThis.__view.isMachine = false; tours = []; buttons = null; autos = []; langCalls = []; localStorage.clear(); globalThis.__timers.length = 0; globalThis.__observers.length = 0; globalThis.__q = {}; globalThis.__fields = {}; delete globalThis.ROUTER_STANDALONE; for (const k of Object.keys(docListeners)) delete docListeners[k];
  globalThis.__stubReturns = { "i18n.t": (k) => "T:" + k, "i18n.setLang": async (c) => { langCalls.push(c); }, "i18n-data.onLanguageLoaded": (fn) => { globalThis.__loaded.push(fn); },
    "onboarding.createTour": (cfg) => { const t = { cfg, started: 0, start() { this.started += 1; }, stop() {} }; tours.push(t); return t; }, "onboarding.initTourButtons": (o) => { buttons = o; }, "onboarding.autoStartOnce": (key, ready, fn) => { autos.push({ key, ready, fn }); } }; };
reset();
const steps = () => tours.at(-1).cfg.steps();
const out = {};
"""

PINS = [
    ("tour_strings_merge_into_language_table", '', '(() => { const table = {}; globalThis.__loaded[0]("ru", table); const en = {}; globalThis.__loaded[0]("en", en); const none = {}; globalThis.__loaded[0]("xx", none); return [Object.keys(table).length > 10, table.tourNext === S.TOUR_STRINGS.ru.tourNext, Object.keys(en).length > 10, Object.keys(none).length]; })()',
     '[true,true,true,0]', "строки туров вливаются в таблицу языка при её загрузке; языку без своих строк ничего не подмешивается (t() отдаст английский)"),
    ("index_tour_by_default", '', '(() => { m.initOnboarding(); buttons.onClick(); const st = steps(); out.indexAnchors = st.map((x) => x.anchor).filter(Boolean); return [st.length, st[0].center, st[0].title, typeof st[0].onRender, st[2].anchor, st[3].anchor, st.at(-1).center, tours.at(-1).started]; })()',
     '[11,true,"T:tourIxWelcomeT","function",".topology-board",".board-col:has(#topologyClients)",true,1]', "по умолчанию — тур доски: 11 шагов (шаг пулов ушёл: пулы в Маршрутизации, 2026-10-12; жизнь ячейки и новая ячейка — на странице машины, 2026-10-27), приветствие с пикером языка, якоря лейн, финальный центрированный; кнопка запускает тур"),
    ("routing_tour_when_standalone", 'globalThis.ROUTER_STANDALONE = true;', '(() => { m.initOnboarding(); buttons.onClick(); const st = steps(); return [st.length, st[1].anchor, st[2].anchor, autos[0].key]; })()',
     '[6,"[data-t=\'pb-clients\']","[data-t=\'pb-direct\']","routing"]', "standalone-Маршрутизация — свой тур: приветствие, клиенты, «Напрямую», пулы, модели, очередь — и свой ключ автостарта (наборов нет с 1.3.675)"),
    ("editor_tour_when_shown_in_the_tab", 'globalThis.__fields = { cellEditor: { closest: () => null } };', '(() => { m.initOnboarding(); buttons.onClick(); const st = steps(); return [st.length, st[0].anchor, st[0].title]; })()',
     json.dumps([12, ".setting-back > [data-cell-settings-fields]", "T:tourCfgValuesT"]),
     "редактор показан на шаге «Настройки» (узел вне скрытого дома) — тур редактора, 12 шагов; первый стоит на кнопке «Назад к "
     "настройкам» и говорит, где таблица настроек и айдишник движка (#650 круг 3, #752)"),
    ("no_editor_tour_while_the_node_is_home", 'globalThis.__fields = { cellEditor: { closest: (sel) => (sel === "[hidden]" ? {} : null) }, cellEditorHome: { hidden: true } };', '(() => { m.initOnboarding(); buttons.onClick(); const st = steps(); return [st.length, st.some((x) => String(x.anchor || "").includes("llamaRemoteEditForm"))]; })()',
     '[11,false]', "negative: узел редактора в своём скрытом доме — тур доски, не редактора (issue #195: диалога, который узнавали по открытому оверлею, больше нет)"),
    ("no_editor_tour_for_the_retired_overlay", 'globalThis.__fields = { topologyLlamaEditOverlay: { hidden: false } };', '(() => { m.initOnboarding(); buttons.onClick(); const st = steps(); return [st.length, st.some((x) => String(x.anchor || "").includes("te-") || String(x.anchor || "").includes("topologyLlamaEdit"))]; })()',
     '[11,false]', "negative: оверлей прежнего редактора ячеек контроллера (ушёл в шаге 6.9) тур не узнаёт — тур доски, без его якорей"),
    ("remote_editor_tour_prefix", 'globalThis.__fields = { cellEditor: { closest: () => null } };', '(() => { m.initOnboarding(); buttons.onClick(); const st = steps(); return [st[2].anchor, st.at(-1).anchor, st.filter((x) => x.end).map((x) => x.title)]; })()',
     '["#llamaRemoteEditForm .model-file-field",".launch-stage:has(#cellEditor)",["T:tourCfgStartT"]]', "редактор (tr) — те же шаги с префиксом tr; последний шаг стоит на всём шаге «Настройки»: «Применить» и «Отменить» — "
     "под командой запуска, они появляются только с правками (issue #195), и на низком окне виден этот конец (#669: рамка обводила всю страницу)"),
    ("heads_of_the_fields_hold_their_blocks", 'globalThis.__fields = { cellEditor: { closest: () => null } };', '(() => { m.initOnboarding(); buttons.onClick(); const st = steps(); return [...new Set(st.filter((x) => x.until).map((x) => x.until)), st.filter((x) => x.until).map((x) => x.title), Object.entries(m.TOURS).filter(([name]) => name !== "config").flatMap(([, of]) => of()).filter((x) => x.until || x.end).length]; })()',
     '["#llamaRemoteEditForm .tr-block-head",["T:tourCfgServiceT","T:tourCfgBuildT","T:tourCfgOwnT"],0]',
     "#669: шаги «Служебные поля», «Поля сборки» и «Свои слова» говорят о полях под заголовком — рамка держит блок до следующего заголовка; negative: других шагов на заголовке без его полей нет ни в одном туре"),
    ("machine_tour_on_a_machines_page", 'globalThis.__view.isMachine = true;',
     '(() => { m.initOnboarding(); buttons.onClick(); const st = steps(); return [st.length, typeof st[0].onRender, st.map((x) => x.center ? null : x.anchor), autos[0].key]; })()',
     json.dumps([11, "function", [None, ".machine-tools", "[data-machine-map]", '[data-t="machine-build"]', "#machine-edge-builds", "#machine-edge-models",
                 None, "#machine-edge-disk", None, "#machine-edge-disk", None],
                "machine"]),
     "страница машины — свой тур из 11 шагов по её частям (владелец, 2026-10-27: «проверь работу тура на этой странице»: там шёл тур главной "
     "доски — клиенты и Маршрутизация, которых на ней нет, и кольцо вокруг всей страницы); свой ключ автостарта. Шаг о списке у стойки "
     "(вариант Б владельца, 2026-11-08: блок выбранной модели ушёл, его строки раскрываются в этом списке) стоит перед шагом о списке моделей; "
     "шага о «Добавить модель» нет — кнопка и визард удалены (issue #11); шаги о движках и об инцидентах центрированы и говорят про /engines — "
     "блоки переехали туда (владелец, 2026-11-17), якорей на странице нет; шаг снятого блока «По запросу» убран (#458)"),
    ("machine_tour_anchors_are_drawn", '',
     '(() => { const node = { id: "h1", name: "h1", role: "host", online: true, platform: "linux", ip: "10.0.0.5", cpu: { ram: { totalGb: 64, usedGb: 8 } },'
     ' gpus: [{ index: 0, name: "RTX", memoryTotalMiB: 24576, memoryUsedMiB: 2000 }], servers: [{ port: 22001, phase: "running", gpuMem: { "0": 2048 } }, { port: 22002, phase: "stopped" }] };'
     ' const cells = new Map([["22001", { key: "h1:22001", name: "a", window: true, group: "holds", stop: "x", launch: "", jobs: ["llm"], runner: "llama.cpp", fit: {} }],'
     ' ["22002", { key: "h1:22002", name: "b", window: true, group: "bench", stop: "", launch: "y", jobs: ["llm"], runner: "llama.cpp", fit: {} }]]);'
     ' const sd = new MH.MachineSide({ disk: "<div>d</div>", activity: "<div>a</div>" }); const side = sd.html();'
     ' const html = new MH.MachineHead(node, { cells, side }).html() + B.MACHINE_BUILD.html(null, "h1", { runners: { rows: [], takes: () => ({ok: false}) } });'
     ' return [m.TOURS.machine().filter((x) => x.anchor && !drawn(html, x.anchor)).map((x) => x.anchor), drawn(html, "[data-machine-legend]"), '
     ' drawn(html, \'[data-t="machine-chosen"]\'), drawn(html, \'[data-t="machine-nope"]\'), drawn(html, "#topologyClients")]; })()',
     '[[],true,false,false,false]',
     "страница машины рисует каждый якорь тура, включая язычки «Модели» и «Диск»; "
     "список у стойки рисуется всегда; negative: блока выбранной модели нет (вариант Б, 2026-11-08), якорь, которого страница не рисует "
     "(выдуманный, клиенты главной доски), не находится"),
    ("machine_auto_start_ready", 'globalThis.__view.isMachine = true;',
     '(() => { m.initOnboarding(); const a = autos[0]; const before = a.ready(); globalThis.__fields = { appLoader: null }; globalThis.__q["[data-machine-head]"] = {}; return [a.key, before, a.ready()]; })()',
     '["machine",false,true]',
     "автостарт страницы машины: готово, когда лоадер ушёл и голова машины нарисована; negative: раньше — нет"),
    ("editor_anchors_stand_on_what_the_form_shows", 'globalThis.__fields = { cellEditor: { closest: () => null } };',
     '(() => { m.initOnboarding(); buttons.onClick(); out.editorAnchors = steps().map((x) => x.anchor); const st = steps(); return [st[7].anchor, st[8].anchor, st[10].anchor, st.map((x) => x.title)]; })()',
     json.dumps(["#llamaRemoteEditForm .companion-field:has(#tr-MMPROJ_FILE)", "#llamaRemoteEditForm .companion-field:has(#tr-SPEC_DRAFT_MODEL_FILE)",
                 '.settings-room[data-cws-half="fields"] .setting-command',
                 [f"T:tourCfg{name}T" for name in ("Values", "Service", "Model", "Compute", "Insight", "Vram", "Build", "Mmproj",
                                                   "Spec", "Own", "Line", "Start")]]),
     "шаги формы стоят на том, что форма показывает, в её порядке: дорога к таблице настроек, служебные поля, поля сборки, свои слова, команда, "
     "«Применить»; пара — на своей строке, а не на select за переключателем (2026-10-27); команда — на команде запуска под полями, а не на "
     "старых панелях, которые вторая половина прячет (#650 круг 3, #752)"),
    ("labels_from_i18n", '', '(() => { m.initOnboarding(); buttons.onClick(); const L = tours.at(-1).cfg.labels; return [typeof L === "function" ? L() : L, buttons.title()]; })()',
     '[{"next":"T:tourNext","back":"T:tourBack","done":"T:tourDone","skip":"T:tourSkip"},"T:tourBtnTitle"]', "подписи кнопок и заголовок кнопки тура — из i18n"),
    ("auto_start_ready_and_guard", '', '(() => { m.initOnboarding(); const a = autos[0]; const notReady = a.ready(); globalThis.__fields = { appLoader: null }; globalThis.__q[".topology-board"] = {}; const ready = a.ready(); globalThis.__q[".ob-root"] = {}; a.fn(); const skipped = tours.length; delete globalThis.__q[".ob-root"]; a.fn(); return [a.key, notReady, ready, skipped, tours.length]; })()',
     '["index",false,true,0,1]', "автостарт доски: готовность = лоадер ушёл и доска есть; если тур уже открыт — не мешает"),
    ("auto_start_ready_with_loader_present", 'globalThis.__fields = { appLoader: {} }; globalThis.__q[".topology-board"] = {};', '(() => { m.initOnboarding(); return autos[0].ready(); })()', 'false', "negative: пока лоадер на месте — не готово"),
    # The words of a language are a file of its own (i18n.js setLang waits for it): the card is drawn in them, not in the words that stood before (#669).
    ("lang_picker_switches_and_rerenders", '', 'await (async () => { let read, spoken = "en"; const file = new Promise((come) => { read = come; }); globalThis.__stubReturns["i18n.setLang"] = async (c) => { langCalls.push(c); await file; spoken = c; };'
     ' m.initOnboarding(); buttons.onClick(); const body = { appended: null, appendChild(el) { this.appended = el; } }; const drawn = []; steps()[0].onRender(body, { rerender: () => drawn.push(spoken) }); const wrap = body.appended; const html = wrap.innerHTML;'
     ' const chosen = wrap.listeners.click[0]({ target: { closest: () => ({ dataset: { obLang: "ru" } }) } }); await wrap.listeners.click[0]({ target: { closest: () => null } }); await new Promise((r) => setImmediate(r)); const early = [...drawn]; read(); await chosen;'
     ' return [wrap.className, html.includes(\'data-ob-lang="ru"\'), html.includes(\'ob-lang selected" data-ob-lang="en"\'), html.split(\'data-icon="language"\').length - 1, /🍔|🥟/.test(html), langCalls, early, drawn]; })()',
     '["ob-langs",true,true,2,false,["ru"],[],["ru"]]', "пикер языка: кнопка на язык, текущий отмечен, клик переключает язык, и карточка рисуется, когда слова языка прочитаны, уже на нём; клик мимо — ничего; "
     "negative: пока файла слов нет, карточка не рисуется (раньше она отставала на один выбор); картинки языков — только в меню шапки (#700), в обучении прежний значок"),
    ("editor_first_open_starts_tour_once", 'globalThis.__homeHas = true; globalThis.__fields = { cellEditorHome: { contains: () => globalThis.__homeHas }, cellEditor: { closest: () => null } };', '(() => { m.initOnboarding(); const obs = globalThis.__observers[0]; obs.fire(); const closedYet = [tours.length, localStorage.getItem("caravanTourSeen:config")]; globalThis.__homeHas = false; obs.fire(); const armed = [(docListeners.pointerdown || []).length, localStorage.getItem("caravanTourSeen:config"), globalThis.__timers.at(-1)?.ms]; globalThis.__timers.at(-1).fn(); return [...closedYet, ...armed, tours.length, obs.disconnected, (docListeners.pointerdown || []).length]; })()',
     '[0,null,1,"1",900,1,true,0]', "первое открытие редактора: пока узел в доме — ничего; вкладка взяла узел (он вышел из дома) — флаг, слушатели, через 0.9 с тур; наблюдатель отключён, слушатели сняты"),
    ("editor_first_open_cancelled_by_interaction", 'globalThis.__fields = { cellEditorHome: { contains: () => false }, cellEditor: { closest: () => null } };', '(() => { m.initOnboarding(); globalThis.__observers[0].fire(); docListeners.pointerdown[0](); globalThis.__timers.at(-1).fn(); return [tours.length, localStorage.getItem("caravanTourSeen:config")]; })()',
     '[0,"1"]', "клик за 0.9 с отменяет тур редактора, флаг всё равно записан — второй раз не предложит"),
    ("editor_tour_names_what_the_page_has", '',
     'await (async () => { const pages = {}; for (const lang of ["en", "zh", "es", "de", "ru", "ar"]) { const one = await import(pathToFileURL(process.env.JS_ROOT + "/i18n/" + lang + ".js").href); pages[lang] = new Set(Object.values(one.default ?? Object.values(one)[0])); }'
     ' const lost = (tours) => Object.entries(tours).flatMap(([lang, texts]) => Object.entries(texts).filter(([key]) => key.startsWith("tourCfg")).flatMap(([key, text]) =>'
     ' [...text.matchAll(/«([^»]+)»|„([^“]+)“|「([^」]+)」/g)].map(([, ...said]) => said.find(Boolean)).filter((name) => !pages[lang].has(name)).map((name) => `${lang} ${key}: ${name}`)));'
     ' return [lost(S.TOUR_STRINGS), lost({ ru: { tourCfgMadeUpB: "Нажмите «Такой кнопки нет», потом «Применить»." } })]; })()',
     json.dumps([[], ["ru tourCfgMadeUpB: Такой кнопки нет"]], ensure_ascii=False),
     "каждое имя, которое тур редактора берёт в кавычки, есть на странице — слово словаря того же языка (#752: шаг о полях сборки звал включить "
     "галочку «Только заданные и с советом», которой на странице больше нет); negative: выдуманная кнопка названа"),
    ("editor_watch_skipped_when_seen_or_no_home", '', '(() => { localStorage.setItem("caravanTourSeen:config", "1"); globalThis.__fields = { cellEditorHome: { contains: () => true } }; m.initOnboarding(); const a = globalThis.__observers.length; localStorage.clear(); globalThis.__fields = { topologyLlamaEditOverlay: { hidden: true } }; m.initOnboarding(); return [a, globalThis.__observers.length]; })()',
     '[0,0]', "negative: тур редактора уже виден или дома редактора на странице нет (только оверлей прежнего редактора контроллера — не в счёт) — наблюдатель не ставится"),
]


_fail = []


class Markup(HTMLParser):
    """index.html as a tree, to find the editor tour's anchors in it the way a browser does: the editor's form is static
    markup, so a step that stands on nothing in it stands on nothing on the page."""

    VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}

    class Node:
        def __init__(self, tag, attrs, parent):
            self.tag, self.attrs, self.parent, self.children = tag, attrs, parent, []
            self.text = False

    def __init__(self, text):
        super().__init__()
        self.root = self.cur = Markup.Node("#root", {}, None)
        self.feed(text)

    def handle_starttag(self, tag, attrs):
        node = Markup.Node(tag, {k: v or "" for k, v in attrs}, self.cur)
        self.cur.children.append(node)
        if tag not in self.VOID:
            self.cur = node

    def handle_data(self, data):
        if data.strip():
            self.cur.text = True

    def handle_endtag(self, tag):
        node = self.cur
        while node is not self.root and node.tag != tag:
            node = node.parent
        if node is not self.root:
            self.cur = node.parent

    @staticmethod
    def walk(node):
        for child in node.children:
            yield child
            yield from Markup.walk(child)

    COMPOUND = re.compile(r"^([a-z][\w-]*)?((?:[#.][\w-]+|\[[\w-]+(?:=(?:\"[^\"]*\"|'[^']*'))?\])*)(?::has\((.+)\))?$")

    def fits(self, node, compound):
        m = self.COMPOUND.match(compound)
        if not m:
            raise ValueError(f"an anchor this check cannot read: {compound}")
        tag, parts, has = m.groups()
        if tag and node.tag != tag:
            return False
        for part in re.findall(r"[#.][\w-]+|\[[^\]]+\]", parts or ""):
            if part[0] == "#" and node.attrs.get("id") != part[1:]:
                return False
            if part[0] == "." and part[1:] not in node.attrs.get("class", "").split():
                return False
            if part[0] == "[":
                key, _, value = part[1:-1].partition("=")
                if key not in node.attrs or (value and node.attrs[key] != value.strip("\"'")):
                    return False
        return not has or bool(self.select(has, node))

    def select(self, selector, scope=None):
        """What `selector` matches under `scope`: a list of selectors ("A, B"), each compounds with descendants."""
        scope = scope or self.root
        found = []
        for one in [x.strip() for x in re.split(r",(?![^(]*\))", selector)]:
            parts = one.split()
            for node in self.walk(scope):
                if not self.fits(node, parts[-1]):
                    continue
                need, up = parts[:-1][::-1], node.parent
                while need and up is not None and up is not scope:
                    if self.fits(up, need[0]):
                        need.pop(0)
                    up = up.parent
                if not need:
                    found.append(node)
        return found


class Selectors:
    """CSS selectors read for matching against a `Markup` tree, as far as the host's rules of the second half need them: compounds of a
    tag, ids, classes and attributes, `:is()`, `:where()`, `:not()`, `:has()` (a relative selector in it too), `:empty`, `:first-child`,
    `:last-child`, `:disabled`, `:checked`, and the combinators ` `, `>`, `+`, `~`. A state the page is not in at rest (`:hover`,
    `:focus-visible`, ...) matches nothing, and a rule about a pseudo-element (`::before`) styles no element. Anything else is refused by
    name: a rule this reading cannot read must not pass for a rule that does not apply."""

    AT_REST = {"hover", "focus", "focus-visible", "focus-within", "active", "visited", "target"}
    ELEMENTS = {"before", "after", "first-line", "first-letter", "placeholder", "marker", "selection", "backdrop"}

    @staticmethod
    def split(text):
        """`text` split at the commas outside parentheses, brackets and quotes: `:is(a, b)` stays one selector's part."""
        out, depth, start, quote = [], 0, 0, None
        for i, ch in enumerate(text):
            if quote:
                quote = None if ch == quote else quote
            elif ch in "\"'":
                quote = ch
            elif ch in "([":
                depth += 1
            elif ch in ")]":
                depth -= 1
            elif ch == "," and depth == 0:
                out.append(text[start:i])
                start = i + 1
        out.append(text[start:])
        return [one.strip() for one in out if one.strip()]

    @staticmethod
    @functools.lru_cache(maxsize=None)
    def steps(selector):
        """((combinator, compound), ...) left to right; the first combinator is "" — or a relative selector's own (`:has(> x)`)."""
        out, buf, comb, depth, quote, i = [], "", "", 0, None, 0
        text = selector.strip()
        while i < len(text):
            ch = text[i]
            if quote:
                buf += ch
                quote = None if ch == quote else quote
            elif ch in "\"'":
                quote = ch
                buf += ch
            elif ch in "([":
                depth += 1
                buf += ch
            elif ch in ")]":
                depth -= 1
                buf += ch
            elif depth == 0 and (ch.isspace() or ch in ">+~"):
                if buf:
                    out.append((comb, buf))
                    buf = ""
                comb = " "
                while i < len(text) and (text[i].isspace() or text[i] in ">+~"):
                    comb = text[i] if text[i] in ">+~" else comb
                    i += 1
                continue
            else:
                buf += ch
            i += 1
        if buf:
            out.append((comb, buf))
        return tuple(out)

    @classmethod
    @functools.lru_cache(maxsize=None)
    def simples(cls, compound):
        """The simple selectors of one compound: ("tag", name), ("#", id), (".", class), ("[", name, operator, value),
        (":", pseudo-class, argument), ("::", pseudo-element, argument)."""
        out, i = [], 0
        head = re.match(r"\*|[a-zA-Z][\w-]*", compound)
        if head:
            if head.group(0) != "*":
                out.append(("tag", head.group(0).lower()))
            i = head.end()
        while i < len(compound):
            ch = compound[i]
            if ch in "#.":
                name = re.compile(r"[\w-]+").match(compound, i + 1)
                out.append((ch, name.group(0)))
                i = name.end()
            elif ch == "[":
                end = compound.index("]", i)
                attr = re.fullmatch(r"\s*([\w-]+)\s*(?:([~^$*|]?=)\s*(\"[^\"]*\"|'[^']*'|[^\s\]]+))?\s*", compound[i + 1:end])
                if not attr:
                    raise ValueError(f"an attribute this reading cannot read: {compound}")
                value = attr.group(3)
                out.append(("[", attr.group(1), attr.group(2), value.strip("\"'") if value else None))
                i = end + 1
            elif ch == ":":
                pseudo = re.compile(r"(::?)([\w-]+)").match(compound, i)
                kind, name, i = pseudo.group(1), pseudo.group(2).lower(), pseudo.end()
                argument = None
                if i < len(compound) and compound[i] == "(":
                    depth, end = 0, i
                    while True:
                        depth += {"(": 1, ")": -1}.get(compound[end], 0)
                        if depth == 0:
                            break
                        end += 1
                    argument, i = compound[i + 1:end], end + 1
                out.append(("::" if kind == "::" or name in cls.ELEMENTS else ":", name, argument))
            else:
                raise ValueError(f"a selector this reading cannot read: {compound}")
        return tuple(out)

    @staticmethod
    def before(node):
        """The element just before `node` among its parent's children; None for the first."""
        siblings = node.parent.children if node.parent is not None else []
        at = next((i for i, one in enumerate(siblings) if one is node), 0)
        return siblings[at - 1] if at > 0 else None

    @classmethod
    def fits(cls, node, compound):
        for part in cls.simples(compound):
            kind = part[0]
            if kind == "tag" and node.tag != part[1]:
                return False
            if kind == "#" and node.attrs.get("id") != part[1]:
                return False
            if kind == "." and part[1] not in node.attrs.get("class", "").split():
                return False
            if kind == "[" and not cls.attribute(node, *part[1:]):
                return False
            if kind == "::":
                return False
            if kind == ":" and not cls.pseudo(node, part[1], part[2]):
                return False
        return True

    @staticmethod
    def attribute(node, name, operator, value):
        if name not in node.attrs:
            return False
        have = node.attrs[name]
        return {None: True, "=": have == value, "~=": value in have.split(), "^=": have.startswith(value or "\0"),
                "$=": have.endswith(value or "\0"), "*=": (value or "\0") in have,
                "|=": have == value or have.startswith(f"{value}-")}[operator]

    @classmethod
    def pseudo(cls, node, name, argument):
        if name in ("is", "where", "matches"):
            return any(cls.matches(node, one) for one in cls.split(argument))
        if name == "not":
            return not any(cls.matches(node, one) for one in cls.split(argument))
        if name == "has":
            return any(cls.has(node, one) for one in cls.split(argument))
        if name == "empty":
            return not node.children and not node.text
        if name == "first-child":
            return cls.before(node) is None
        if name == "last-child":
            return node.parent is not None and node.parent.children[-1] is node
        if name in ("disabled", "checked"):
            return name in node.attrs
        if name in cls.AT_REST:
            return False
        raise ValueError(f"a pseudo-class this reading cannot read: :{name}")

    @classmethod
    def matches(cls, node, selector, anchor=None):
        """Whether `node` is what `selector` names; with `anchor`, `selector` is relative to it (the argument of `:has()`)."""
        steps = cls.steps(selector)
        return cls.step(node, steps, len(steps) - 1, anchor)

    @classmethod
    def step(cls, node, steps, k, anchor):
        comb, compound = steps[k]
        if node is None or node.tag == "#root" or not cls.fits(node, compound):
            return False
        if k == 0:
            return anchor is None or cls.related(anchor, node, comb or " ")
        if comb == ">":
            return cls.step(node.parent, steps, k - 1, anchor)
        if comb == "+":
            return cls.step(cls.before(node), steps, k - 1, anchor)
        up = node.parent if comb == " " else cls.before(node)
        while up is not None and up.tag != "#root":
            if cls.step(up, steps, k - 1, anchor):
                return True
            up = up.parent if comb == " " else cls.before(up)
        return False

    @classmethod
    def related(cls, anchor, node, comb):
        if comb == ">":
            return node.parent is anchor
        if comb == "+":
            return cls.before(node) is anchor
        if comb == "~":
            sibling = cls.before(node)
            while sibling is not None and sibling is not anchor:
                sibling = cls.before(sibling)
            return sibling is anchor
        up = node.parent
        while up is not None and up is not anchor:
            up = up.parent
        return up is anchor

    @classmethod
    def has(cls, node, relative):
        scope = node.parent if cls.steps(relative)[0][0] in ("+", "~") else node
        return any(cls.matches(one, relative, anchor=node) for one in Markup.walk(scope))

    @classmethod
    def weight(cls, selector):
        """(ids, classes, types) as the cascade weighs a selector: `:is()`, `:not()` and `:has()` as their heaviest argument,
        `:where()` as nothing, an attribute and a pseudo-class as a class, a pseudo-element as a type."""
        total = [0, 0, 0]
        for _comb, compound in cls.steps(selector):
            for part in cls.simples(compound):
                kind = part[0]
                if kind == ":" and part[1] in ("is", "not", "has", "matches"):
                    best = max((cls.weight(one) for one in cls.split(part[2])), default=(0, 0, 0))
                    total = [total[i] + best[i] for i in range(3)]
                elif kind != ":" or part[1] != "where":
                    total[{"#": 0, ".": 1, "[": 1, ":": 1, "tag": 2, "::": 2}[kind]] += 1
        return tuple(total)


class SecondHalfView:
    """The Settings step of a build with «Service fields» in the place of its table, as the browser shows it on a llama.cpp build (#650, #752):
    the one editor node of index.html taken out of its hidden home into the step's host, the parts of the step around it, the tabs form.js
    builds into the field grid at the opening, and the rules that hide or unbox a part there — the page's own (fold.css and settings-step.css
    at rest), the step's style that puts away the runner's switch (cell-settings.js `hideHtml`), and the markup's `hidden` and inline `display`.

    The tour drops a step whose anchor finds no shown part without a word (tour-place.js TourTarget.shown passes over a part under `[hidden]`,
    of `display: none` itself or above it, or with no box of its own — `display: contents`), and the tour gets shorter: round 2 of #650
    hid four of the editor tour's twelve anchors and its test stayed green. The step's markup and the built tabs are written here as the
    code draws them, each tied to the line that draws it (`DRAWN`): a change there fails the tie, not the page. Not read: the other
    stylesheets, @media and @container blocks, sizes, the fields put away by alias (they carry no step), and what the form's script shows or
    hides by runner after the opening — the steps stand on parts the markup shows at rest."""

    HOST = "cws-engine-k"
    FRAME = ('<section class="machine-build"><div class="launch-path">x</div><div class="launch-stage cw" data-build-stage data-t="machine-build-stage" data-t-id="params" role="region">'
             '<section class="settings-room" data-setting-room data-cell-settings-view="k" data-t-state="open" data-cws-half="fields">'
             '<div class="stage-facts"><button type="button" class="setting-id" data-cell-settings-picker="k">x</button></div>'
             '<div class="setting-card">'
             '<div class="setting-back"><button type="button" class="ui-btn" data-cell-settings-fields="k" data-t-state="open">x</button><b>x</b></div>'
             '<div class="setting-list" data-setting-list>'
             '<div class="cws-engine" id="cws-engine-k" data-t="cell-settings-fields-host"></div></div>'
             '<section class="setting-command"><div class="setting-command-row"><b>x</b><code class="setting-command-words">x</code></div></section>'
             '</div></section>'
             '<div class="cw-foot" data-setting-foot><button type="button" data-t="cell-window-discard">x</button><button type="button" data-t="cell-window-apply">x</button></div></div></section>')
    #: The tab's own style while it holds a build on an engine ID: the runner's switch put away (the fields of the aliases as well).
    HIDE = "#cws-engine-k .cell-kind-row{display:none}"
    #: The tabs form.js builds into the field grid at the opening (renderFields): their bar, their body, the panel of the stars.
    BUILT = ('<div class="advanced-tabs"><div class="advanced-tab-bar"><button class="advanced-tab-btn">x</button></div>'
             '<div class="advanced-tab-body"><div class="advanced-tab-panel active" data-adv-panel="fav">'
             '<section class="advanced-group extra-args-group"><h3>x</h3><div class="advanced-grid extra-args-grid"></div></section>'
             '<div class="fav-mirrors"></div></div></div></div>')
    DRAWN = (
        ("static/js/machine-build.js", 'const stage = `<div class="launch-stage${inspection ? " cw" : ""}" data-build-stage data-t="machine-build-stage"'),
        ("static/js/settings-bar.js", 'return `<div class="cw-foot" ${attrs} data-setting-foot'),
        ("static/js/cell-settings-step.js", '<section class="${SETTINGS_FIT.roomClass}" data-setting-room data-cell-settings-view="${this.k}"'),
        ("static/js/settings-fit.js", 'return `settings-room${'),
        ("static/js/cell-settings-step.js", 'data-cws-half="${this.half}">${this.headHtml()}'),
        ("static/js/cell-settings.js", 'return this.fieldsOpen(key) ? "fields" : "values";'),
        ("static/js/cell-settings-step.js", '<div class="setting-card">${this.half === "fields" ? this.backHtml() : this.saysHtml()}'),
        ("static/js/cell-settings-step.js", '<div class="setting-back"><button type="button" class="ui-btn" data-cell-settings-fields="${k}"'),
        ("static/js/cell-settings-step.js", '<div class="setting-list" data-setting-list>${this.half === "fields" ? "" : '),
        ("static/js/cell-settings-step.js", '<div class="cws-engine" id="${escapeHtml(CellSettings.engineHost(this.key))}" data-in-place="engine"'),
        ("static/js/cell-settings-step.js", '</div></div>${this.commandHtml()}</div>'),
        ("static/js/settings-command.js", '<section class="setting-command${open ? " is-open" : ""}'),
        ("static/js/settings-command.js", '<div class="setting-command-row"><b title="${escapeHtml(name)}">'),
        ("static/js/cell-settings.js", 'static ENGINE = "cws-engine-";'),
        ("static/js/cell-settings.js", 'rules.push(`${host} .cell-kind-row`);'),
        ("static/js/cell-settings.js", '{display:none}</style>'),
        ("static/js/form.js", 'const wrap = $(pfx + "dynamicFields");'),
        ("static/js/form.js", 'tabsEl.className = "advanced-tabs";'),
        ("static/js/form.js", 'bar.className = "advanced-tab-bar";'),
        ("static/js/form.js", 'body.className = "advanced-tab-body";'),
        ("static/js/form.js", 'favPanel.className = "advanced-tab-panel"'),
        ("static/js/form.js", 'favExtraSection.className = "advanced-group extra-args-group";'),
        ("static/js/form.js", 'favMirrors.className = "fav-mirrors";'),
        ("static/js/form.js", "  tabsEl.appendChild(bar);\n  tabsEl.appendChild(body);"),
        ("static/js/form.js", "  wrap.appendChild(tabsEl);"),
    )

    def __init__(self, page_html, fold_css):
        frame = Markup(self.FRAME)
        self.root = frame.root
        page = Markup(page_html)
        editor = page.select("#cellEditor")[0]
        self.move(editor, frame.select(f"#{self.HOST}")[0])
        built = Markup(self.BUILT)
        for node in list(built.root.children):
            self.move(node, self.first("#tr-dynamicFields"))
        rest, _blocks = CssRules.split(fold_css)
        self.rules = []
        for head, body in [*CssRules.RULE.findall(rest), *CssRules.RULE.findall(self.HIDE)]:
            display = re.search(r"(?:^|;)\s*display\s*:\s*([\w-]+)", body)
            if display:
                for selector in Selectors.split(head):
                    self.rules.append((Selectors.weight(selector), len(self.rules), selector, display.group(1).lower()))

    @staticmethod
    def move(node, into):
        node.parent.children = [one for one in node.parent.children if one is not node]
        node.parent = into
        into.children.append(node)

    def first(self, selector):
        return next((node for node in Markup.walk(self.root) if Selectors.matches(node, selector)), None)

    def display(self, node):
        """The `display` the cascade gives `node`: its inline style first, then the heaviest of the matching rules, the later of two of
        one weight; None where nothing says one — the element's own, a box."""
        inline = re.search(r"(?:^|;)\s*display\s*:\s*([\w-]+)", node.attrs.get("style", ""))
        if inline:
            return inline.group(1).lower()
        won = max((rule for rule in self.rules if Selectors.matches(node, rule[2])), default=None)
        return won[3] if won else None

    def shown(self, node):
        """Whether the tour stands a step on `node` (tour-place.js TourTarget.shown): a box of its own, nothing `hidden` or `display: none` on it
        or above it."""
        if self.display(node) == "contents":
            return False
        up = node
        while up is not None and up.tag != "#root":
            if "hidden" in up.attrs or self.display(up) == "none":
                return False
            up = up.parent
        return True

    def matched(self, anchor):
        return [node for node in Markup.walk(self.root) if any(Selectors.matches(node, one) for one in Selectors.split(anchor))]

    def find(self, anchor):
        """The part a step on `anchor` stands on: the first shown match in the page's order; None where every match is put away."""
        return next((node for node in self.matched(anchor) if self.shown(node)), None)


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 10:
        print(f"js onboarding-tours FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js onboarding-tours: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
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
    path = ROOT / "scripts" / ".probe_js_onboarding_tours.tmp.mjs"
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
        print(f"js onboarding-tours FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("туры онбординга: выбор набора шагов, подписи, первое открытие редактора:")
    for pid, _s, _e, expected, msg in PINS:
        want, have = json.loads(expected), got.get(pid, "\0missing")
        check(have == want, msg if have == want else
              f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:200]}"
              f"\n        получено  {json.dumps(have, ensure_ascii=False)[:200]}")
        if have != rev.get(pid, "\0missing"):
            _fail.append(f"пин {pid} зависит от порядка")
    print(f"порядок: {len(PINS)} пинов дают те же значения в обратном порядке" if not _fail else "")
    print()

    print("якоря тура главной доски — в её разметке (index.html):")
    page = Markup((ROOT / "static" / "index.html").read_text(encoding="utf-8"))
    # A machine's glance is drawn by the board (machine-lane.js, cut out of topology-nodes.js in #687) into the lane index.html holds.
    glance = {"#topologyLlamaServers .node-card": ("static/js/machine-lane.js", '<section class="node-card machine-glance ')}
    index = got.get("indexAnchors") or []
    check(len(index) == 8 and not [a for a in index if a not in glance and not page.select(a)]
          and bool(page.select("#topologyLlamaServers"))
          and all(snippet in (ROOT / path).read_text(encoding="utf-8") for path, snippet in glance.values()),
          "каждый из 8 якорей тура доски — в её разметке, а карточка машины — в полосе, которую та держит; "
          "negative: шагов «жизнь ячейки» и «новая ячейка» нет — их кнопок на главной доске нет с переезда ячеек на страницу машины")
    print()

    clients = page.select(index[1])[0] if len(index) > 1 and page.select(index[1]) else None
    holds = lambda node, *inside: bool(node) and all(page.select(one, node) for one in inside)   # noqa: E731
    check(holds(clients, "#boardClientsHead", "#topologyClientAddBtn", "#topologyClients") and not holds(page.select("#topologyClients")[0], "#topologyClientAddBtn"),
          "#669: шаг «Клиенты» держит всю колонку: заголовок, кнопку «Добавить клиента», о которой говорит, и карточки; negative: в самой дорожке карточек кнопки нет")
    print()

    print("якоря тура формы — на том, что показывает шаг «Настройки» с открытыми «Служебными полями» (index.html, fold.css, settings-step.css, части шага):")
    html = (ROOT / "static" / "index.html").read_text(encoding="utf-8")
    fold = "\n".join((ROOT / "static" / "css" / name).read_text(encoding="utf-8") for name in ("fold.css", "settings-step.css"))
    view = SecondHalfView(html, fold)
    untied = [snippet for path, snippet in SecondHalfView.DRAWN if snippet not in (ROOT / path).read_text(encoding="utf-8")]
    check(not untied, f"части шага и вкладки полей в модели — как их рисует код (cell-settings-step.js, settings-command.js, form.js); не найдены: {untied}")
    anchors = got.get("editorAnchors") or []
    unseen = [a for a in anchors if not view.find(a)]
    check(len(anchors) == 12 and not unseen,
          "#650 круг 3: каждый из 12 шагов тура редактора стоит на части, которую шаг показывает: ни под [hidden], "
          f"ни под display: none, и со своим боксом; negative: на коде круга 2 четыре шага из 12 тур выбрасывал молча (не видны: {unseen})")
    hold = lambda anchor, *inside: all(any(Selectors.matches(one, need) for one in Markup.walk(view.find(anchor))) for need in inside) if view.find(anchor) else False   # noqa: E731
    vram, start = (anchors + [""] * 12)[5], (anchors + [""] * 12)[11]
    buttons = ('[data-t="cell-window-discard"]', '[data-t="cell-window-apply"]')
    check(hold(start, "#cellEditor", ".setting-command", *buttons) and not hold(start, ".launch-path") and not hold("#cellEditor", ".setting-command") and not hold("#cellEditor", *buttons),
          "#669: шаг «Применить» держит настройки, команду запуска и кнопки «Отменить» и «Применить» под ней, без пути слева и без верха страницы; negative: в узле редактора нет ни команды, ни кнопок")
    check(hold(vram, '[data-i18n="memoryEstimateHead"]', "#tr-asideVramBar") and not hold(vram, "#tr-cacheList"),
          "#669: шаг «Влезет ли?» держит оценку памяти с её заголовком; negative: кэша модели под ней в рамке нет")
    heads = [a for a in anchors if "tr-block-head" in a]
    check(len(heads) == 3 and [view.find(a) for a in heads] == [n for n in view.matched("#llamaRemoteEditForm .tr-block-head") if view.shown(n)],
          "#669: заголовков у полей ровно три, и на каждом стоит свой шаг: конец блока — следующий из них")
    on_selects = [a for a in anchors if any(n.tag == "select" for n in view.matched(a))]
    check(not on_selects,
          f"ни один шаг не стоит на select: select модели и пары спрятаны за выбором и переключателем, такой шаг не показывался "
          f"(на select: {on_selects})")
    gone = {"#llamaRemoteEditForm .cell-kind-toggle": "переключатель раннера — стиль вкладки прячет его ряд",
            "#llamaRemoteEditForm .advanced-tab-bar": "вкладки полей — fold.css прячет их полосу",
            "#tr-dynamicFields": "сетка полей — display: contents, своего бокса нет",
            "#tr-previewCmdline, #tr-cmdPreview": "старые панели команды — fold.css прячет одну, другая скрыта разметкой"}
    found = {anchor: bool(view.matched(anchor)) and view.find(anchor) is None for anchor in gone}
    check(all(found.values()),
          "negative: модель видит, что вторая половина прячет: " + "; ".join(why for anchor, why in gone.items() if found[anchor])
          + (f" (не так: {[a for a, ok in found.items() if not ok]})" if not all(found.values()) else ""))
    check(not view.matched("#llamaRemoteEditForm .nope-field") and not view.matched("[data-setting-row]") and len(view.matched("#tr-previewCmdline, #tr-cmdPreview")) == 2,
          "negative: якорь, которого в разметке нет, не находится — и строки настроек тоже: на месте таблицы стоят поля; список «A, B» находит оба")
    lost = SecondHalfView(html, fold.replace(".cws-engine #cellEditor .tr-block-head {", ".cws-engine #cellEditor .tr-block-off {", 1))
    home = SecondHalfView(html.replace('<div id="cellEditor"', '<div hidden id="cellEditor"', 1), fold)
    check(".cws-engine #cellEditor .tr-block-head {" in fold
          and [a for a in anchors if not lost.find(a)] == [a for a in anchors if "tr-block-head" in a]
          and [a for a in anchors if home.find(a)] == [anchors[0], anchors[10], anchors[11]],
          "negative: без правила, что ставит заголовки блоков во второй половине, три шага на них не видны (общее правило их прячет); "
          "редактор, скрытый сам, уносит все шаги на нём — остаются кнопка «Назад к настройкам», команда запуска и «Применить» под ней")
    print()

    print("шаг тура страницы машины про модели:")
    strings = (ROOT / "static" / "js" / "onboarding-strings.js").read_text(encoding="utf-8")
    bodies = re.findall(r'^  tourMcModelsB: "(.*)",$', strings, re.M)
    check(len(bodies) == 6 and len(set(bodies)) == 6 and all("[[trained]]" in body for body in bodies) and all("[[models]]" not in body for body in bodies),
          "шаг говорит, что там теперь: модели, их работа, 🎓 контекст, размер и отметка; столбца с 📦 нет (issue #260); на всех шести языках, и каждый по-своему")
    check("tourMcBench" not in strings, "negative: слов про блок «Ячейки», которого нет, не осталось ни на одном языке")
    print()

    print("шаг тура страницы машины про движки:")
    pages = {path.stem: path.read_text(encoding="utf-8") for path in (ROOT / "static" / "js" / "i18n").glob("*.js")}
    title = {code: re.search(r'"engineIdsTitle": "(.*)",', page).group(1) for code, page in pages.items()}
    step = {code: re.search(r'^  tourMcEnginesB: "(.*)",$', words, re.M).group(1) for code, words in re.findall(r"^(\w+): \{\n(.*?)\n\},", strings, re.S | re.M)}
    lost = {code: words for code, words in step.items() if title[code] not in words or "[[update]]" in words}
    check(len(step) == 6 and not lost,
          f"шаг ведёт в таблицу айдишников движков, по её имени на каждом из шести языков; кнопки обновления llama.cpp на /engines нет с #760, и шаг её не называет (не так: {lost})")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print(f"js onboarding-tours OK: настоящий модуль в node, {len(PINS)} пинов туров значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
