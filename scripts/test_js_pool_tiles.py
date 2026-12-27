#!/usr/bin/env python3
"""The Models column of Routing: a machine's cards, each with the models that stand on it or start there by themselves (issue #754).

The real page (static/js/pool-board.js) is drawn in Node with the real modules, over what the controller answers: the topology, the groups
(`GET /api/on-demand/groups`) and the monitor's requests. The pins read what a person sees — the count under the machine's name, the head of each
card's tile, its rows from left to right, the last tile with the ones that do not start by themselves — and what is said to a screen reader. The
rows under the mouse, the bars' real widths and the page's height are the real browser's (scripts/test_js_routing_chrome.py).

Run: python3 scripts/test_js_pool_tiles.py
"""
import json
import sys

from _js_pins import run as js_run
from _js_routing_page import PREAMBLE

# How a pin reads the column: a model's row from left to right, a tile, the count under the machine's name.
READERS = r"""
const row = (el) => [el.hit(".pb-mark").getAttribute("aria-label"), text(el.hit(".pb-model-name")), text(el.hit(".pb-chips"))];
// The tile's own buttons, not its rows'.
const tile = (el) => { const notes = all(el, "pb-tile-note").map(text), buttons = el.querySelectorAll("button").filter((one) => !one.closest(".pb-model")).map(text), rows = all(el, "pb-model").map(row);
  return { name: el.getAttribute("aria-label"), heads: all(el, "pb-tile-card").map(text), ...(notes.length ? { notes } : {}), ...(buttons.length ? { buttons } : {}), rows }; };
const count = (w, at = 0) => text(all(host(w, at), "pb-machine-cells")[0]);
// Which way a browser writes a line of `dir="auto"`: by its first letter, those in a <bdi> aside.
const letters = (el) => el.childNodes.map((one) => (one.nodeType === 3 ? one.data : one.tag === "bdi" || one.hasAttribute("dir") ? "" : letters(one))).join("");
const way = (el) => { const first = letters(el).match(/\p{L}/u)?.[0]; return el.getAttribute("dir") !== "auto" || !first ? null : /[\u0590-\u08ff]/.test(first) ? "rtl" : "ltr"; };
const tiles = (w, at = 0) => all(host(w, at), "pb-tile").map(tile);
const shown = (w) => ({ count: count(w), tiles: tiles(w) });
const heads = (w, at = 0) => tiles(w, at).map((x) => [x.name, ...x.heads]);
const bars = (w) => all(host(w), "pb-model").map((el) => { const bar = el.querySelector(".pb-room"); return bar && [text(el.hit(".pb-model-name")), bar.getAttribute("style"),
  ...bar.querySelectorAll("i").map((i) => [i.getAttribute("style"), i.querySelector("s")?.getAttribute("style") ?? null])]; }).filter(Boolean);
"""

PINS = [
    # ── the machine, its cards and its models, as on 2026-12-22
    ("owner_s_page", "", '''shown(OWNER())''', json.dumps({
        "count": "3 живые 2 заглушены 73 выключены",
        "tiles": [
            {"name": "GPU 0 · RTX 3090", "heads": ["GPU 0 RTX 3090 свободно 20,7 из 24,0 ГиБ"],
             "rows": [["живая", "ear", "0,6 ГиБ"], ["живая", "voice", "без пула 2,3 ГиБ"]]},
            {"name": "GPU 1 · RTX 5090", "heads": ["GPU 1 RTX 5090 свободно 9,0 из 31,8 ГиБ"],
             "rows": [["заглушена", "south", "30,9 ГиБ · ≈25 с"], ["живая", "north", "22,4 ГиБ"], ["заглушена", "east", "без пула 26,3 ГиБ · ≈17 с"]]},
            {"name": "Вне групп: сами не встают", "heads": ["Вне групп: сами не встают"], "buttons": ["+ 72 выключенные"], "rows": [["выключена", "old-01", ""]]},
        ]}, ensure_ascii=False),
     "Расклад 22.12.2026: счёт 3, 2 и 73, плитка на каждую карту по порядку, в конце — те, что сами не встают"),

    ("row_left_to_right", "",
     '''(() => { const el = all(host(OWNER()), "pb-model")[0], parts = (node) => node.children.flatMap((one) => [one.classes[0], ...(one.classes[0] === "pb-model-head" ? parts(one) : [])]);
        return [parts(el), el.hit(".pb-copies").getAttribute("title"), text(el.hit(".pb-copies")), el.hit(".pb-model-mark").getAttribute("title"), el.getAttribute("data-t-state")]; })()''',
     '''[["pb-dot", "pb-model-head", "pb-model-grab", "pb-mark", "pb-model-mark", "pb-model-name", "pb-copies", "pb-chips", "pb-room"], "Копий этой модели: 2", "×2", "речь → текст", "live"]''',
     "Строка слева направо: точка каната, значок состояния, значок дела, имя, «×2», справа — слова и память"),

    ("name_is_one_moving_line", "",
     '''(() => { const line = host(OWNER()).hit(".pb-model-name").firstElementChild; return [line.matches(PathLine.LINE), line.closest(PathLine.NODE)?.getAttribute("data-t-id")]; })()''', '''[true, "out:mm:ear"]''',
     "Имя — одна строка, которая едет, как в #747: указать можно на любое место строки модели"),

    ("bars", "", '''bars(OWNER())''', json.dumps([
        ["ear", "--k:0.7537", ["flex-grow:24576", "left:0%;width:2.37%"]],
        ["voice", "--k:0.7537", ["flex-grow:24576", "left:2.37%;width:9.51%"]],
        ["south", "--k:1", ["flex-grow:32607", "left:0%;width:97.11%"]],
        ["north", "--k:1", ["flex-grow:32607", "left:0%;width:70.46%"]],
        ["east", "--k:1", ["flex-grow:32607", "left:0%;width:82.7%"]],
    ]), "Полоса — память карты: живые друг за другом, остальные с начала; у карты поменьше полоса занимает 75 % ширины"),

    ("whole_list_opens_in_place", "",
     '''await (async () => { const w = OWNER(), more = '[data-t="pb-more"]', last = () => all(host(w), "pb-tile").at(-1);
        await press(w, more);
        const open = { rows: all(last(), "pb-model").length, dots: last().querySelectorAll("[data-pb-in]").length, grips: last().querySelectorAll('[data-pb-out="model"]').length, button: text(last().hit(more)), expanded: last().hit(more).getAttribute("aria-expanded"), tiles: all(host(w), "pb-tile").length };
        await press(w, more);
        return [open, all(last(), "pb-model").length, text(last().hit(more)), last().hit(more).getAttribute("aria-expanded")]; })()''',
     '''[{"rows": 73, "dots": 73, "grips": 73, "button": "Показать меньше", "expanded": "true", "tiles": 3}, 1, "+ 72 выключенные", "false"]''',
     "«+ 72 выключенные» открывает весь список на том же месте: 73 модели, у каждой точка каната; «Показать меньше» прячет"),

    ("one_hidden_is_shown", "", '''(() => { const w = page({ machines: [machine({ a: {}, b: {} })], pools: [["pool", "a"]] }); return tiles(w).at(-1); })()''',
     '''{"name": "Групп нет: модели запускают вручную", "heads": ["Групп нет: модели запускают вручную"], "rows": [["выключена", "a", ""], ["выключена", "b", "без пула"]]}''',
     "Прятать одну строку незачем: кнопки нет"),

    # ── what a model does while the models change
    ("a_fallen_model_is_never_folded", "",
     '''(() => { const w = page({ machines: [machine({ a: {}, b: { word: "failed", crash: { gaveUp: true, count: 5 } }, c: {}, d: { word: "strange" } })] }), last = tiles(w).at(-1); return [count(w), last.buttons, last.rows]; })()''',
     '''["1 не встаёт 2 выключены 1 не известно", ["+ 2 выключенные"], [["не встаёт", "b", "без пула"], ["не известно", "d", "без пула"]]]''',
     "Прячутся только выключенные: упавшая модель, которую не зовёт ни один пул, на виду, как и модель, о которой машина сказала непонятное слово; обе есть в счёте"),

    ("bars_never_leave_their_card", "",
     '''bars(ONE({ a: { word: "running", mem: { 1: 24000 } }, b: { word: "running", mem: { 1: 20000 } }, c: { word: "running", mem: { 1: 4000 } } }, ["a", "b", "c"].map((id) => cell(id, { mark: "open", card: 1 })))).map(([, , part]) => part[1])''',
     '''["left:0%;width:73.6%", "left:73.6%;width:26.4%", "left:134.94%;width:0%"]''', "Модели на карте вместе больше неё — одна ещё уходит, другая уже встаёт: полосы кончаются у края карты"),

    ("in_the_order_of_the_group", "", '''tiles(ONE({ a: {}, b: {}, c: {} }, ["c", "a", "b"].map((id) => cell(id))))[1].rows.map(([, name]) => name)''', '''["c", "a", "b"]''',
     "Модели группы стоят в её порядке, а не в порядке машины"),

    ("words_of_a_change", "",
     '''(() => { const row = (word, said, over, mem = {}) => tiles(ONE({ a: { word, mem } }, [cell("a", { lastRun: RUN(1, 31666, 24.8), ...said })], over))[1].rows[0];
        return [row("starting", { mark: "open", card: 1 }, {}, { 1: 500 }), row("running", { waits: { reason: "leaving", card: 1, next: "c-b" } }, {}, { 1: 22976 }),
          row("stopped", { mark: "failed", waits: { reason: "failed", error: "out of memory" } }), row("stopped", { mark: "off" }, { on: false }), row("running", { mark: "off" }, { on: false }, { 1: 22976 }),
          row("stopped", { queue: { waiting: 1, waitingSince: NOW - 3, running: 0 } })]; })()''',
     '''[["встаёт на карту", "a", "30,9 ГиБ · стартует"], ["уступает карту", "a", "22,4 ГиБ · уступает"], ["не встаёт", "a", "30,9 ГиБ"], ["группа выключена", "a", "30,9 ГиБ"],
         ["доводит ответы", "a", "22,4 ГиБ · доводит ответы"], ["заглушена, запрос уже ждёт", "a", "30,9 ГиБ · ≈25 с"]]''',
     "Справа память: «стартует», «уступает», у не вставшей и у модели выключенной группы — одно число"),

    ("queue_on_a_row", "",
     '''(() => { const ask = (phase, model, more = {}) => ({ id: phase + model, route: "client", phase, routedOutputId: "mm:" + model, upstream: "10.0.0.5:8092/" + model, ...more });
        const w = OWNER({ requests: [ask("streaming", "north", { slotAt: NOW - 5 }), ask("queued", "south", { queue: { since: NOW - 6, leaveAt: NOW + 2994, leaveTo: "refuse", position: 0 } })] });
        return tiles(w)[1].rows.slice(0, 2); })()''',
     '''[["заглушена, запрос уже ждёт", "south", "ждёт 1 30,9 ГиБ · ≈25 с"], ["живая", "north", "1 из ? 22,4 ГиБ"]]''',
     "Очередь модели стоит перед памятью: у остановленной — сколько ждут, без «занято 0»"),
    ("only_an_engine_that_answers_has_places", "",
     '''(() => { const waits = ask("p0/r1", "a", QUEUED(2994)), runs = { ...ask("p0/r1", "a"), id: "runs" }, up = { word: "running", mem: { 1: 9000 } }, foreign = HELD("a", { barred: "none of its assemblies" });
        const chip = (model, member, over = {}, requests = [waits]) => text(all(host(ONE({ a: model }, [member ? cell("a", member) : cell("b")], over, { requests })), "pb-queue-chip")[0]);
        return [chip(up, { mark: "open", card: 1 }), chip({ word: "starting", mem: { 1: 900 } }, { mark: "open", card: 1 }), chip({ word: "starting" }, null), chip(up, null, foreign), chip(up, null, foreign, [waits, runs])]; })()''',
     '''["0 из ? · ждут 1", "ждёт 1", "ждёт 1", "ждёт 1", "1 из ? · ждут 1"]''',
     "Стартующая и чужая сборка на карте запросов ещё не берут: сказано, сколько ждут, без «0 из ?», как на картинке «Смена»"),
    ("a_message_of_the_machines_page_waits_as_a_request_does", "",
     '''(() => { const runs = { ...ask("p0/r1", "a"), id: "runs" }, up = { word: "running", mem: { 1: 9000 } }, page = (running, waiting) => ({ running, waiting, waitingSince: waiting ? NOW - 12 : null });
        const chip = (model, member, queue, requests) => { const el = all(host(ONE({ a: model }, [cell("a", { ...member, queue: { waiting: queue.waiting, waitingSince: queue.waitingSince, running: 0, page: queue } })], {}, { requests })), "pb-queue-chip")[0]; return el ? [text(el), el.getAttribute("title")] : null; };
        const stopped = [{}, {}], open = [up, { mark: "open", card: 1 }];
        return [chip(...stopped, page(0, 2), []), chip(...stopped, page(0, 2), [ask("p0/r1", "a", QUEUED(2994))]), chip(...open, page(1, 0), []), chip(...open, page(1, 1), [runs]), chip(...stopped, page(0, 0), []), chip(...open, page(0, 0), [runs])]; })()''',
     json.dumps([["ждут 2", "Запросов в очереди модели: 2. Из них сообщений со страницы машины: 2"], ["ждут 3", "Запросов в очереди модели: 3. Из них сообщений со страницы машины: 2"],
                 ["1 из ?", "Очередь модели: занято 1 из ? слотов, ждут 0"], ["2 из ? · ждут 1", "Очередь модели: занято 2 из ? слотов, ждут 1. Из них сообщений со страницы машины: 1"], None,
                 ["1 из ?", "Очередь модели: занято 1 из ? слотов, ждут 0"]], ensure_ascii=False),
     "#772: сообщения со страницы машины сосчитаны на карточке вместе с запросами программ, как в панели; сколько их — в подсказке; отвечает на сообщение — место занято; negative: сообщений нет — число прежнее"),

    # ── the special cases of the issue
    ("a_group_of_two_cards", "",
     '''(() => { const two = [{ card: 0, mib: 20480 }, { card: 1, mib: 27648 }];
        const w = page({ machines: [machine({ small: { word: "running", mem: { 0: 9216 } }, middle: { word: "running", mem: { 1: 14336 } }, giant: {}, other: {} })], pools: [["pool", "giant"]],
          groups: [group("g1", [0, 1], [cell("small", { mark: "open", card: 0 }), cell("middle", { mark: "open", card: 1 }), cell("giant", { lastRun: { ...RUN(0, 0, 40), vramMiB: two }, cardFit: { takes: [], refused: [], words: null, pair: [0, 1] } }),
            cell("other", { goes: { card: 1, reason: "busy" }, lastRun: RUN(1, 8192, 9) })])] });
        return [tiles(w)[0], bars(w), tiles(w).length]; })()''',
     json.dumps([{"name": "GPU 0 · RTX 3090, GPU 1 · RTX 5090", "heads": ["GPU 0 RTX 3090 свободно 20,7 из 24,0 ГиБ", "GPU 1 RTX 5090 свободно 9,0 из 31,8 ГиБ"],
                  "rows": [["живая", "small", "без пула GPU 0 9,0 ГиБ"], ["живая", "middle", "без пула GPU 1 14,0 ГиБ"], ["заглушена", "giant", "GPU 0 + 1 47,0 ГиБ · ≈40 с"], ["заглушена", "other", "без пула GPU 1 8,0 ГиБ · ≈9 с"]]},
                 [["small", "--k:1", ["flex-grow:24576", "left:0%;width:37.5%"], ["flex-grow:32607", None]], ["middle", "--k:1", ["flex-grow:24576", None], ["flex-grow:32607", "left:0%;width:43.97%"]],
                  ["giant", "--k:1", ["flex-grow:24576", "left:0%;width:83.33%"], ["flex-grow:32607", "left:0%;width:84.79%"]], ["other", "--k:1", ["flex-grow:24576", None], ["flex-grow:32607", "left:0%;width:25.12%"]]], 1], ensure_ascii=False),
     "Группа на двух картах: плитка одна, в шапке 2 строки, у модели подпись карты, полоса из 2 частей; большая занимает обе"),

    ("a_group_of_two_cards_switched_off", "", '''tiles(page({ machines: [machine({ a: {} })], groups: [group("g1", [0, 1], [cell("a", { mark: "off" })], { on: false })], pools: [["pool", "a"]] }))[0]''',
     json.dumps({"name": "GPU 0 · RTX 3090, GPU 1 · RTX 5090", "heads": ["GPU 0 RTX 3090 группа выключена Включить", "GPU 1 RTX 5090 свободно 9,0 из 31,8 ГиБ"], "buttons": ["Включить"],
                 "rows": [["группа выключена", "a", "GPU 1 размер не измеряли"]]}, ensure_ascii=False),
     "Группа на двух картах выключена: слово и кнопка стоят один раз, вторая карта говорит о своей памяти"),

    ("never_started_and_changed_since", "",
     '''(() => { const w = ONE({ a: {}, b: {} }, [cell("a"), cell("b", { lastRun: { ...RUN(1, 26966, 16.6), state: "stale" } })]);
        const size = all(host(w), "pb-model-size").map((el) => el.getAttribute("title"));
        return [tiles(w)[1].rows, size, bars(w), all(host(w), "pb-model").map((el) => el.hit(".pb-room").classes)]; })()''',
     json.dumps([[["заглушена", "a", "размер не измеряли"], ["заглушена", "b", "26,3 ГиБ до изменений"]],
                 ["Размер не измеряли: Караван сначала освободит карту, потом запустит модель", "Замер прошлого запуска. С тех пор настройки поменяли"],
                 [["a", "--k:1", ["flex-grow:32607", None]], ["b", "--k:1", ["flex-grow:32607", "left:0%;width:82.7%"]]], [["pb-room", "unsaid"], ["pb-room"]]], ensure_ascii=False),
     "Не запускали — «размер не измеряли» и пустая полоса пунктиром; настройки поменяли — «до изменений»"),

    ("a_card_without_a_group", "",
     '''(() => { const w = ONE({ a: {}, x: { word: "running", mem: { 0: 582 } } }, [cell("a")]), none = ONE({ a: {} }, [cell("a")]); return [tiles(w)[0], tiles(none)[0]]; })()''',
     '''[{"name": "GPU 0 · RTX 3090", "heads": ["GPU 0 RTX 3090 · без группы свободно 20,7 из 24,0 ГиБ"], "rows": [["живая", "x", "0,6 ГиБ"]]},
         {"name": "GPU 0 · RTX 3090", "heads": ["GPU 0 RTX 3090 · без группы свободно 20,7 из 24,0 ГиБ"], "notes": ["На карте никого"], "rows": []}]''',
     "Карта без группы: на плитке только живые; живых нет — «На карте никого»"),

    ("no_groups_on_the_machine", "",
     '''(() => { const w = page({ machines: [machine({ a: {}, b: { word: "running", mem: { 1: 22976 } } })], pools: [["pool", "a", "b"]] }); return [count(w), ...heads(w).map((x) => x.slice(1))]; })()''',
     '''["1 живая 1 выключена", ["GPU 0 RTX 3090 · без группы свободно 20,7 из 24,0 ГиБ"], ["GPU 1 RTX 5090 · без группы свободно 9,0 из 31,8 ГиБ"], ["Групп нет: модели запускают вручную"]]''',
     "Групп на машине нет: последняя плитка так и называется"),

    ("a_new_empty_group", "",
     '''(() => tiles(ONE({ a: {} }, [], { on: false }))[1])()''',
     '''{"name": "GPU 1 · RTX 5090", "heads": ["GPU 1 RTX 5090 группа выключена Включить"], "notes": ["Сборок пока нет. Их добавляют на странице машины, в «Сборках»"], "buttons": ["Включить"], "rows": []}''',
     "Новая пустая группа: слова, где добавить сборки"),

    ("an_outsider_on_a_card_of_a_switched_on_group", "",
     '''(() => { const at = (over) => ONE({ a: {}, x: { word: "running", mem: { 1: 14541 } } }, [cell("a", { goes: { card: null, reason: "held" }, lastRun: RUN(1, 31666, 24.8) })], HELD("x", { barred: "it takes no requests", ...over }));
        const w = at({ stopping: true }), t1 = tiles(w)[1], say = (x) => host(x).querySelector('[data-t="pb-tile-news"]').getAttribute("title");
        return [t1.heads, t1.rows, count(w), say(w), say(at({ stopping: false }))]; })()''',
     '''[["GPU 1 RTX 5090 карту держит x"], [["не принимает запросы", "x", "14,2 ГиБ · не принимает запросы"], ["заглушена", "a", "30,9 ГиБ · ≈25 с"]], "1 заглушена 1 не принимает запросы",
         "карту держит x. Сборка вне группы стоит на карте включённой группы. Караван остановит её сам", "карту держит x. Сборка вне группы стоит на карте включённой группы. Караван её не трогает"]''',
     "Чужая сборка на карте включённой группы: стоит первой, в шапке «карту держит …», в счёте — своей строкой"),

    ("an_outsider_on_a_card_of_a_group_that_is_off", "",
     '''(() => { const t1 = tiles(ONE({ a: {}, x: { word: "running", mem: { 1: 25190 } } }, [cell("a", { mark: "off", lastRun: RUN(1, 31666, 24.8) })], { on: false, ...HELD("x") }))[1]; return [t1.heads, t1.rows]; })()''',
     '''[["GPU 1 RTX 5090 группа выключена Включить"], [["живая", "x", "24,6 ГиБ"], ["группа выключена", "a", "30,9 ГиБ"]]]''',
     "Группа выключена, её карту держит чужая сборка: чужая стоит первой, она живая"),

    ("the_head_of_a_card_is_whole_in_its_hover", "",
     '''(() => { const said = (w) => all(host(w), "pb-tile-card").slice(0, 2).map((el) => el.hit("em")), off = ONE({ a: {} }, [cell("a", { mark: "off" })], { on: false });
        return [text(said(off)[1]), ...[off, OWNER(), OWNER({ machines: [machine(MODELS(), { online: false })] })].map((w) => said(w).map((el) => el.getAttribute("title").replace(/\s+/g, " ") === text(el)))]; })()''',
     '["группа выключена", [true, true], [true, true], [true, true]]', "Слова справа в шапке плитки в узком окне обрезаются: целиком они в подсказке"),

    ("groups_still_read", "", '''(() => { const w = OWNER({ said: null }); return [count(w), tiles(w).at(-1), heads(w)[0]]; })()''',
     json.dumps(["3 живые 75 остановлено", {"name": "Читаю группы…", "heads": ["Читаю группы…"], "buttons": ["+ 73 остановленные"], "rows": [["остановлена", "south", ""], ["остановлена", "old-01", ""]]},
                 ["GPU 0 · RTX 3090", "GPU 0 RTX 3090 свободно 20,7 из 24,0 ГиБ"]], ensure_ascii=False),
     "Группы ещё читаются: в последней плитке «Читаю группы…», живые стоят на картах"),

    ("groups_not_read", "", '''(() => { const w = OWNER({ said: { answer: null, error: "Караван не ответил (502)" } }), last = tiles(w).at(-1); return [count(w), last.name, last.heads, last.rows, tiles(w)[1].rows]; })()''',
     '''["3 живые 75 остановлено", "Остановлены. Встанут ли сами — не известно", ["Остановлены. Встанут ли сами — не известно Караван не ответил (502)"], [["остановлена", "south", ""], ["остановлена", "old-01", ""]], [["живая", "north", "22,4 ГиБ"]]]''',
     "Группы не прочитаны: живые на плитках, остальные в одной плитке, рядом причина"),

    ("one_group_s_record_does_not_read", "",
     '''(() => { const bad = (hostId) => ({ id: "g9", ...(hostId ? { hostId } : {}), unreadable: "its cards do not read" });
        const other = machine({ m: {}, n: {} }, { id: "india", name: "kilo", ip: "10.0.0.6" });
        const w = (hostId) => page({ machines: [machine({ ear: { word: "running", mem: { 0: 582 } }, a: {}, b: {} }), other], groups: [group("g0", [0], [cell("ear", { mark: "open", card: 0 })]), bad(hostId)], pools: [["pool", "a", "m"]] });
        return ["hotel", "india", ""].map((id) => [0, 1].map((at) => tiles(w(id), at).at(-1).heads[0])); })()''',
     json.dumps([["Остановлены. Встанут ли сами — не известно Запись группы не читается: its cards do not read", "Групп нет: модели запускают вручную"],
                 ["Вне групп: сами не встают", "Остановлены. Встанут ли сами — не известно Запись группы не читается: its cards do not read"],
                 ["Остановлены. Встанут ли сами — не известно Запись группы не читается: its cards do not read"] * 2], ensure_ascii=False),
     "Запись одной группы не читается: «не известно» только у её машины; машина не названа — у всех"),

    ("a_silent_machine", "",
     '''(() => { const w = OWNER({ machines: [machine(MODELS(), { online: false, lastSeen: NOW - 3600 })] });
        return [count(w), tiles(w).map((x) => [x.heads, x.rows.slice(0, 2), x.buttons || []]), bars(w).length, host(w).getAttribute("data-t-state")]; })()''',
     json.dumps(["не отвечает с 09:04. Что с моделями — не известно",
                 [[["GPU 0 RTX 3090 нет связи"], [["не известно", "ear", ""], ["не известно", "voice", "без пула"]], []],
                  [["GPU 1 RTX 5090 нет связи"], [["не известно", "south", ""], ["не известно", "north", ""]], []],
                  [["Вне групп"], [["не известно", "old-01", ""]], ["+ ещё 72"]]], 0, "silent"], ensure_ascii=False),
     "Машина молчит: с какого часа, на плитках «нет связи», полос и чисел нет"),

    ("a_silent_machine_keeps_an_outsider_where_it_stood", "",
     '''(() => { const at = (over) => ONE({ a: {}, x: { word: "running", mem: { 0: 582 } } }, [cell("a")], {}, { node: { online: false, lastSeen: NOW - 200, ...over } }); return [tiles(at())[0].rows, count(at({ lastSeen: NOW - 86400 * 2 })), count(at({ waiting: true, lastSeen: null }))]; })()''',
     '''[[["не известно", "x", ""]], "не отвечает с 21.12, 10:04. Что с моделями — не известно", "ещё не отвечала. Что с моделями — не известно"]''',
     "Молчащая машина: чужая сборка остаётся на своей карте; молчит не с сегодня — стоит и число; после перезапуска ещё не отвечала"),

    ("a_card_nobody_measured", "",
     '''(() => { const w = ONE({ a: { word: "running", mem: { 1: 22976 } } }, [cell("a", { mark: "open", card: 1 })], {}, { node: { gpus: [GPUS[0], { index: 1, name: "NVIDIA GeForce RTX 5090" }] } }); return [tiles(w)[1].heads, tiles(w)[1].rows, bars(w)]; })()''',
     '''[["GPU 1 RTX 5090 скаут не сообщает память этой карты"], [["живая", "a", "22,4 ГиБ"]], []]''',
     "Карту не измерили: слова скаута вместо «свободно», полос на плитке нет"),

    ("free_space_worked_out", "", '''heads(ONE({ a: {} }, [cell("a")], {}, { node: { gpus: [{ index: 1, name: "NVIDIA GeForce RTX 5090", memoryTotalMiB: "32607", memoryUsedMiB: "23391" }] } }))[0]''',
     '''["GPU 1 · RTX 5090", "GPU 1 RTX 5090 свободно ≈9,0 из 31,8 ГиБ"]''', "Машина не сказала, сколько свободно: это «всего» без «занято», со знаком «≈», как на странице машины"),

    ("a_live_model_nobody_measured", "",
     '''(() => { const w = ONE({ a: { word: "running" } }, [cell("a", { mark: "open", card: 1, lastRun: RUN(1, 31666, 24.8) })]); return [tiles(w)[1].rows, bars(w)]; })()''',
     '''[[["живая", "a", "30,9 ГиБ"]], [["a", "--k:1", ["flex-grow:32607", "left:0%;width:97.11%"]]]]''', "Память живой не измерили: стоит память её последнего запуска"),

    ("a_live_model_on_no_card", "",
     '''(() => { const w = ONE({ a: {}, cpu: { word: "running" } }, [cell("a")]); return [tiles(w).at(-1), all(host(w), "pb-tile").at(-1).querySelectorAll(".pb-room").length, count(w)]; })()''',
     '''[{"name": "Вне групп: сами не встают", "heads": ["Вне групп: сами не встают"], "rows": [["живая", "cpu", ""]]}, 0, "1 живая 1 заглушена"]''',
     "Живая модель не на видеокарте стоит в последней плитке, полосы у неё нет"),

    ("an_outsider_on_two_cards", "",
     '''(() => { const w = page({ machines: [machine({ wide: { word: "running", mem: { 0: 2048, 1: 4096 } }, b: { word: "running", mem: { 1: 8192 } } })], pools: [["pool", "wide", "b"]] });
        return [tiles(w), bars(w)]; })()''',
     json.dumps([[{"name": "GPU 0 · RTX 3090", "heads": ["GPU 0 RTX 3090 · без группы свободно 20,7 из 24,0 ГиБ"], "rows": [["живая", "wide", "GPU 0 + 1 6,0 ГиБ"]]},
                  {"name": "GPU 1 · RTX 5090", "heads": ["GPU 1 RTX 5090 · без группы свободно 9,0 из 31,8 ГиБ"], "notes": ["карту держит wide"], "rows": [["живая", "b", "8,0 ГиБ"]]}],
                 [["wide", "--k:0.7537", ["flex-grow:24576", "left:0%;width:8.33%"]], ["b", "--k:1", ["flex-grow:32607", "left:12.56%;width:25.12%"]]]], ensure_ascii=False),
     "Живая вне групп на двух картах: строка одна, на первой карте; на второй — «карту держит …», и полоса соседа начинается за ней"),

    ("a_machine_without_a_card", "",
     '''(() => { const w = page({ machines: [machine({ a: { word: "running" }, b: {} }, { gpus: [] })], pools: [["pool", "a", "b"]] }); return tiles(w); })()''',
     '''[{"name": "Групп нет: модели запускают вручную", "heads": ["Групп нет: модели запускают вручную"], "rows": [["живая", "a", ""], ["выключена", "b", ""]]}]''',
     "На машине нет видеокарты: плитка одна, последняя"),

    ("copies_and_a_removed_assembly", "",
     '''(() => { const w = page({ machines: [machine({ a: { word: "running", cells: { "c-a": { mem: { 1: 4096 } }, "c-a2": { mem: { 1: 4096 } } } } })], pools: [["pool", "a"]],
          groups: [group("g1", [1], [cell("a", { mark: "open", card: 1 }), cell("a", { cellId: "c-a2", mark: "open", card: 1 }), { cellId: "c-gone", output: "mm:gone", gone: "its slot is gone" }])] });
        return [count(w), tiles(w)[1].rows]; })()''',
     '''["1 живая", [["живая", "a", "8,0 ГиБ"]]]''', "Две копии в одной группе — одна строка с общей памятью; удалённой сборки на плитке нет"),

    ("a_model_of_no_group_on_its_way_up_promises_nothing", "",
     '''(() => { const hints = (w) => host(w).querySelectorAll('[data-look="up"].pb-mark').map((el) => el.getAttribute("title")), up = { word: "starting", mem: { 1: 900 } };
        const starts = { waits: { reason: "starting", card: 1, since: NOW, expectSeconds: 24 } };
        return [hints(page({ machines: [machine({ a: up })], pools: [["pool", "a"]] })), hints(ONE({ a: {} }, [cell("a", starts)])), hints(ONE({ a: {}, b: up }, [cell("a", starts)]))]; })()''',
     '''[["встаёт на карту", "встаёт на карту"], ["встаёт на карту: запрос дождётся её", "встаёт на карту: запрос дождётся её"],
         ["встаёт на карту", "встаёт на карту", "встаёт на карту: запрос дождётся её"]]''',
     "Вне группы модель встаёт без обещания дождаться запроса — и в своей строке, и в счёте под именем машины"),

    ("does_not_start", "",
     '''(() => { const w = page({ machines: [machine({ a: { word: "failed", crash: { gaveUp: true, count: 5 } }, b: {}, c: {} })], pools: [["pool", "a", "b", "c"]], groups: [group("g1", [1], [cell("b", { mark: "failed", waits: { reason: "failed", error: "x" }, lastRun: RUN(1, 31666, 24.8) }), cell("c")])] });
        return [count(w), tiles(w)[1].rows[0], tiles(w).at(-1).rows, all(host(w), "pb-machine-cells")[0].querySelectorAll(".pb-mark").map((el) => [el.getAttribute("data-look"), el.getAttribute("aria-hidden"), !!el.getAttribute("title")])]; })()''',
     '''["1 заглушена 2 не встают", ["не встаёт", "b", "30,9 ГиБ"], [["не встаёт", "a", ""]], [["held", "true", true], ["bad", "true", true]]]''',
     "Не встаёт — и в группе, и вне её; в счёте значок стоит для глаза, экранная читалка слышит одно слово"),

    ("does_not_start_and_the_groups_are_not_known", "",
     '''(() => { const w = page({ machines: [machine({ a: { word: "failed", crash: { gaveUp: true, count: 5 } }, b: {}, c: { word: "running", mem: { 1: 8192 } } })], pools: [["pool", "a", "b", "c"]], said: null }), last = all(host(w), "pb-tile").at(-1);
        return [count(w), tiles(w).at(-1), all(last, "pb-model").map((el) => [el.getAttribute("data-look"), el.hit(".pb-mark").getAttribute("title")])]; })()''',
     json.dumps(["1 живая 1 не встаёт 1 остановлена", {"name": "Читаю группы…", "heads": ["Читаю группы…"], "rows": [["не встаёт", "a", ""], ["остановлена", "b", ""]]},
                 [["unsure", "не встаёт: встанет ли сама, не известно: группы не прочитаны"], ["idle", "остановлена: встанет ли сама, не известно: группы не прочитаны"]]], ensure_ascii=False),
     "Группы ещё не прочитаны, а модель упала: она стоит в счёте как «не встаёт», и никто не обещает, что она сама не запустится"),

    ("several_machines_share_the_scale", "",
     '''(() => { const small = machine({ m: { word: "running", mem: { 0: 4096 } } }, { id: "india", name: "kilo", ip: "10.0.0.6", gpus: [GPU(0, "RTX 4070", 12282, 8000)] });
        const w = page({ machines: [machine({ a: { word: "running", mem: { 1: 8192 } } }), small], pools: [["pool", "a", "m"]] });
        return [0, 1].map((at) => all(host(w, at), "pb-model")[0].hit(".pb-room").getAttribute("style")); })()''',
     '''["--k:1", "--k:0.3767"]''', "Машин несколько: мерка полос — самая большая карта на странице"),

    ("an_engine_s_models", "",
     '''(() => { const m = machine({ a: {} }); m.node.engines = [{ kind: "ollama", state: "ok" }]; m.outs.push({ id: "eng:1", upstreamType: "engine", engine: "ollama", upstreamHost: "10.0.0.5", upstreamPort: 11434, upstreamModel: "tiny", label: "tiny · Ollama", hostId: "hotel" });
        const w = page({ machines: [m], pools: [["pool", "a"]] }), last = all(host(w), "pb-tile").at(-1); return [count(w), tile(last).rows, text(last.querySelector(".pb-cell-port"))]; })()''',
     '''["1 живая 1 выключена", [["выключена", "a", ""], ["живая", "tiny · Ollama", "без пула"]], ":11434"]''', "Модели движка стоят в последней плитке со своим портом"),

    # ── the sum: every model once
    ("each_model_once", "",
     '''(() => { const worlds = [OWNER(), OWNER({ said: null }), OWNER({ groups: [SMALL(), BIG({ on: false }, { north: { mark: "off" } })] }), OWNER({ groups: [BIG({}, { east: { output: "mm:south" } })] }), OWNER({ groups: [group("g1", [0, 1], [...SMALL().cells, ...BIG().cells])] })];
        return worlds.map((w) => { w.board.expanded.add("m:hotel"); w.draw(); const names = all(host(w), "pb-model").map((el) => el.getAttribute("data-name")); return [names.length, new Set(names).size, count(w).match(/\\d+/g).map(Number).reduce((a, b) => a + b, 0)]; }); })()''',
     json.dumps([[78, 78, 78]] * 5), "Каждая модель стоит один раз, сумма счёта — число моделей машины"),

    # ── «Включить»
    ("the_group_is_switched_on_from_here", "",
     '''await (async () => { const w = OWNER({ groups: [SMALL(), BIG({ on: false }, { north: { mark: "off", card: null } })] }), on = host(w).hit('[data-t="on-demand-list-switch"]');
        const said = [text(on), on.getAttribute("aria-label"), on.getAttribute("data-t-id")];
        await press(w, '[data-t="on-demand-list-switch"]');
        return [said, w.log.calls.filter(([path]) => path.includes("on-demand"))]; })()''',
     '''[["Включить", "Включить группу · GPU 1", "g1"], [["/api/on-demand/group/switch", {"groupId": "g1", "on": true}]]]''',
     "«Включить» делает то же, что выключатель на странице машины"),

    ("the_switch_is_refused_and_offers_two_ways_out", "",
     '''await (async () => { const refuse = { key: "onDemandCardsHeld", params: { group: "g1", held: "GPU 1 — x" }, error: "held" }, admit = { cellId: "c-x", may: true, error: null, key: null, params: null };
        const w = ONE({ a: {}, x: { word: "running", mem: { 1: 25190 } } }, [cell("a", { mark: "off" })], { on: false, admits: [admit], ...HELD("x") }, { refuse });
        await press(w, '[data-t="on-demand-list-switch"]'); w.draw();
        const t1 = tiles(w)[1], ways = (word) => '[data-od-list-press="' + word + '"]';
        w.refuse = null; await press(w, ways("take-and-switch")); w.draw(); const left = tiles(w)[1];
        return [t1.heads, t1.notes, t1.buttons, w.log.calls.filter(([path]) => path.includes("on-demand/group")).at(-1), left.buttons]; })()''',
     json.dumps([["GPU 1 RTX 5090 группа выключена"], ["Карту держит сборка вне группы (GPU 1 — x)."], ["Взять её в группу и включить", "Остановить её и включить"],
                 ["/api/on-demand/group/add", {"groupId": "g1", "cellId": "c-x", "switchOn": True}], ["Включить"]], ensure_ascii=False),
     "Карту держит чужая: отказ словами страницы машины и 2 её выхода; «Включить» возвращается, когда выходы не нужны"),

    ("one_taken_in_that_waits_is_said_on_the_tile", "",
     '''await (async () => { const held = { on: false, ...HELD("x"), admits: [{ cellId: "c-x", may: true, error: null, key: null, params: null }] }, off = [cell("a", { mark: "off" })];
        const refuse = { key: "onDemandCardsHeld", params: { group: "g1", held: "GPU 1 — x" }, error: "held" }, w = ONE({ a: {}, x: { word: "running", mem: { 1: 25190 } } }, off, held, { refuse });
        const row = { cellId: "c-x", name: "x", state: "looking", switchOn: true, checking: null, why: null, refused: null }, notes = () => tiles(w)[1].notes || [],
          warned = () => all(host(w), "pb-tile-note").filter((el) => el.matches(".warn")).length;
        const reads = (joining, at) => { w.said = { answer: { ok: true, groups: [group("g1", [1], off, { ...held, joining })] }, at }; w.board.paintLive(); return notes(); };
        await press(w, '[data-t="on-demand-list-switch"]'); const before = notes().length;
        w.refuse = null; w.board.refresh = async () => reads([row], 2); await press(w, '[data-od-list-press="take-and-switch"]');
        return [before, notes(), warned(), reads([{ ...row, state: "refused", refused: { error: "no", key: "modelLibrarySilent", params: {} } }], 3), warned(), reads(undefined, 4)]; })()''',
     json.dumps([1, ["x: Ждёт входа в группу: машина ищет место на диске и сверяет старые копии с библиотекой. Сборка войдёт сама. После этого группа включится."], 0,
                 ["x: Сборка не вошла в группу: библиотека моделей не ответила машине. Машина не знает, хватит ли места для файлов этой сборки. Повторите позже."], 1, []],
                ensure_ascii=False),
     "#763: «Взять её в группу и включить» нажато, а машина ещё ищет место: плитка говорит, что сборка ждёт и что группа включится потом. Отказ стоит там же и "
     "выделен цветом. negative: ожидание не выделено, никто не ждёт — слов нет"),

    ("the_line_of_one_that_waits_reads_its_languages_way", "",
     '''await (async () => { const row = { cellId: "c-x", name: "north-35b-it-q4_k_m", state: "coming", switchOn: false, checking: null, why: null, refused: null }, said = {};
        for (const lang of ["ru", "ar"]) { await I.setLang(lang); const w = ONE({ a: {} }, [cell("a")], { joining: [row, { ...row, state: "refused", refused: { error: "no", key: "modelLibrarySilent", params: {} } }] });
          said[lang] = all(host(w), "pb-tile-note").filter((el) => text(el).startsWith(row.name)).map((el) => [text(el).startsWith(row.name + ": "), way(el)]); }
        await I.setLang("ru"); return said; })()''',
     '{"ru":[[true,"ltr"],[true,"ltr"]],"ar":[[true,"rtl"],[true,"rtl"]]}',
     "Сборка ждёт входа в группу: строка начинается с её имени, а идёт так, как пишут на языке страницы: по-арабски справа налево (#772)"),

    ("a_refusal_ends_with_its_cause", "",
     '''await (async () => { const refuse = { key: "onDemandCardsHeld", params: { group: "g1", held: "GPU 1 — x" }, error: "held" }, models = { a: {}, x: { word: "running", mem: { 1: 25190 } } };
        const off = (over) => group("g1", [1], [cell("a", { mark: "off" })], { on: false, admits: [{ cellId: "c-x", may: true, error: null, key: null, params: null }], ...over });
        const w = ONE(models, off().cells, off(HELD("x")), { refuse }), t1 = () => { const { notes = [], buttons = [] } = tiles(w)[1]; return [notes.length, buttons]; };
        await press(w, '[data-t="on-demand-list-switch"]'); const refused = t1();
        st.ui.accountRole = "viewer"; w.board.paintLive(); const viewer = t1(); st.ui.accountRole = "admin";
        w.said = { answer: { ok: true, groups: [off()] }, at: 2 }; w.board.paintLive();
        return [refused, viewer, t1()]; })()''',
     '''[[1, ["Взять её в группу и включить", "Остановить её и включить"]], [1, []], [0, ["Включить"]]]''',
     "Чужая сборка ушла с карты: слов отказа больше нет, «Включить» вернулось; у кого забрали права, тот видит слова, но не выходы"),

    ("a_refusal_does_not_come_back", "",
     '''await (async () => { const models = { a: {}, x: { word: "running", mem: { 1: 25190 } } }, off = group("g1", [1], [cell("a", { mark: "off" })], { on: false, admits: [{ cellId: "c-x", may: true, error: null, key: null, params: null }], ...HELD("x") });
        const said = [];
        for (const refuse of [{ key: "onDemandCardsHeld", params: { group: "g1", held: "GPU 1 — x" }, error: "held" }, { error: "no words of its own" }]) {
          const w = ONE(models, off.cells, off, { refuse }), t1 = () => { const { notes = [], buttons = [] } = tiles(w)[1]; return [notes.length, buttons.length]; };
          const reads = (one, at) => { w.said = { answer: { ok: true, groups: [one] }, at }; w.board.paintLive(); return t1(); };
          await press(w, '[data-t="on-demand-list-switch"]'); const refused = t1();
          said.push([refused, reads(group("g1", [1], [cell("a")]), 2), reads(off, 3)]); }
        return said; })()''',
     '''[[[1, 2], [0, 0], [0, 1]], [[1, 1], [0, 0], [0, 1]]]''', "Группу после отказа включил кто-то другой: отказ кончился и не возвращается, когда её снова выключат"),

    ("the_keyboard_after_a_press", "",
     '''await (async () => { const off = [cell("a", { mark: "off" })], w = ONE({ a: {} }, off, { on: false }), doc = w.root.doc, on = '[data-t="on-demand-list-switch"]';
        const stays = group("g1", [1], [cell("a", { waits: { reason: "starting", card: 1, since: NOW, expectSeconds: 24 } })]);
        w.board.refresh = async () => { w.said = { answer: { ok: true, groups: [stays] }, at: 2 }; };
        host(w).hit(on).focus(); await press(w, on);
        return [host(w).querySelector(on), doc.activeElement.getAttribute("data-t-id"), tiles(w)[1].heads]; })()''',
     '''[null, "gpu-1", ["GPU 1 RTX 5090 свободно 9,0 из 31,8 ГиБ"]]''', "«Включить» нажали с клавиатуры: кнопки больше нет, клавиатура стоит на плитке этой карты"),

    ("a_viewer_sees_all_but_the_buttons", "",
     '''(() => { const w = ONE({ a: {}, x: { word: "running", mem: { 1: 25190 } } }, [cell("a", { mark: "off" })], { on: false, ...HELD("x") }, { admin: false }), t1 = tiles(w)[1]; return [t1.heads, t1.buttons || [], t1.rows.length]; })()''',
     '''[["GPU 1 RTX 5090 группа выключена"], [], 2]''', "Человек без прав администратора видит всё, кроме кнопок"),

    ("a_press_that_may_not_be_made", "",
     '''await (async () => { const said = {}, off = [cell("a", { mark: "off" })];
        const tries = async (why, spoil) => { const w = ONE({ a: {} }, off, { on: false }), el = host(w).hit('[data-t="on-demand-list-switch"]'); spoil(w, el);
          await w.board.click({ target: el, preventDefault() {}, stopPropagation() {} }); await settle(); said[why] = [w.log.calls.length, w.root.doc.activeElement.getAttribute("data-t-id")]; st.ui.accountRole = "admin"; };
        await tries("may", () => {}); await tries("viewer", () => { st.ui.accountRole = "viewer"; }); await tries("grey", (_, el) => { el.disabled = true; });
        await tries("gone", (w) => { w.said = { answer: { ok: true, groups: [] }, at: 2 }; }); return said; })()''',
     '{"may":[1,"g1"],"viewer":[0,null],"grey":[0,null],"gone":[0,null]}',
     "«Включить» ещё стоит, а нажать её уже нельзя: права забрали, она серая или группы больше нет — Каравану ничего не уходит, клавиатура стоит, где стояла (#772); "
     "negative: можно — уходит один приказ, клавиатура на кнопке группы"),

    # ── the beat: what changed is written in place
    ("the_rings_turn_as_one", "",
     '''(() => { const w = OWNER(), moves = [["pb-mark-turn", 40], ["pb-mark-turn", 7], ["launch-path-line", 9]].map(([animationName, startTime]) => ({ animationName, startTime })), at = () => moves.map((one) => one.startTime);
        w.root.getAnimations = ({ subtree }) => (subtree ? moves : []); w.board.paintLive(); const still = at();
        w.said = { answer: { ok: true, groups: [SMALL(), BIG({}, { south: { waits: { reason: "starting", card: 1, since: NOW, expectSeconds: 24 } } })] }, at: 2 };
        w.board.paintLive(); const beat = at(); moves[1].startTime = 31; w.board.settle(""); return [still, beat, at()]; })()''',
     "[[40,7,9],[0,0,9],[0,0,9]]", "Кольца ожидания: перерисована одна строка или вся страница — все считают оборот от одного мига и крутятся вместе, имя под мышью едет как ехало (#772); "
     "negative: ничего не перерисовано — ход колец не тронут"),
    ("a_beat_writes_only_what_changed", "",
     '''(() => { const w = OWNER(), before = all(host(w), "pb-model"), more = host(w).hit('[data-t="pb-more"]'), count0 = count(w);
        more.focus(); const quiet = w.board.paintLive();
        w.said = { answer: { ok: true, groups: [SMALL(), BIG({}, { south: { waits: { reason: "starting", card: 1, since: NOW, expectSeconds: 24 } } })] }, at: 2 };
        const painted = w.board.paintLive(), after = all(host(w), "pb-model"), again = w.board.paintLive();
        return [quiet, painted, again, after.length === before.length && after.every((el, i) => el === before[i]), row(after[2]), count0, count(w), w.root.doc.activeElement === more]; })()''',
     '''[0, 3, 0, true, ["встаёт на карту", "south", "30,9 ГиБ · стартует"], "3 живые 2 заглушены 73 выключены", "3 живые 1 встаёт 1 заглушена 73 выключены", true]''',
     "Такт опроса пишет на месте машину и два пула, где эта модель стоит: строки те же, клавиатура остаётся на кнопке; ничего не изменилось — страница не тронута"),

    ("a_row_stays_its_own", "",
     '''(() => { const w = ONE({ a: { word: "running", mem: { 1: 4096 } }, b: {}, x: {} }, [cell("a", { mark: "open", card: 1 }), cell("b")]), of = (id) => w.root.hit('[data-t="pb-model"][data-t-id="out:mm:' + id + '"]');
        const a = of("a"), b = of("b"), line = b.hit(PathLine.LINE); line.classList.add("is-tapped"); line.setAttribute("style", "--line-run:12px");
        w.top.nodes[0].entryModels[2].state = "running"; Object.assign(w.top.nodes[0].servers[2], { phase: "running", gpuIndexes: [1], gpuMem: { 1: 8192 } });
        w.said = { answer: { ok: true, groups: [group("g1", [1], [cell("a", { mark: "open", card: 1 }), cell("b", { waits: { reason: "starting", card: 1, since: NOW, expectSeconds: 9 } })])] }, at: 2 };
        w.board.paintLive();
        return [tiles(w)[1].rows.map(([word, name]) => [word, name]), of("a") === a, of("b") === b, b.hit(PathLine.LINE).getAttribute("style"), b.hit(PathLine.LINE).classes]; })()''',
     '''[[["живая", "x"], ["живая", "a"], ["встаёт на карту", "b"]], true, true, "--line-run:12px", ["launch-path-line", "is-tapped"]]''',
     "Над строками встала ещё одна модель: прежние строки остались собой, и имя, которое ехало, едет дальше с того же места"),

    ("the_monitor_s_beat", "",
     '''(() => { const w = OWNER(), looks = () => row(all(host(w), "pb-model")[2])[0], drawn = []; ACTIVITY_SEEN.clear(); w.board.mount(Object.assign(w.root, { addEventListener() {} }));
        ACTIVITY_SEEN.forEach((tell) => tell()); const quiet = looks();
        const now = structuredClone(w.top); now.nodes[0].entryModels.find((one) => one.id === "south").state = "running"; st.setTopology(now);
        w.board.drag = {}; ACTIVITY_SEEN.forEach((tell) => tell()); const held = looks();
        w.board.drag = null; w.board.drawCables = () => drawn.push(1); w.board.ends = [[{ getBoundingClientRect: () => ({ left: 7, top: 40 }) }, 7, 12]];
        ACTIVITY_SEEN.forEach((tell) => tell()); const moved = drawn.length; w.board.ends = [[{ getBoundingClientRect: () => ({ left: 7, top: 40 }) }, 7, 40]];
        now.nodes[0].entryModels.find((one) => one.id === "south").state = "stopped"; ACTIVITY_SEEN.forEach((tell) => tell());
        return [quiet, held, looks(), moved, drawn.length]; })()''',
     '''["заглушена", "заглушена", "заглушена", 1, 1]''',
     "Плитки пишет такт монитора, по новой картине Каравана; пока человек что-то тащит, такт ждёт; канаты рисуются заново, только если их концы сдвинулись"),

    ("the_keyboard_outlives_a_drawing_of_the_whole_page", "",
     '''(() => { const w = OWNER({ groups: [SMALL(), BIG({ on: false }, { north: { mark: "off", card: null } })] }), doc = w.root.doc, out = [];
        for (const hook of ['[data-t="pb-more"]', '[data-t="on-demand-list-switch"]', '[data-pb-card-grip]']) {
          const was = host(w).hit(hook); was.focus(); w.board.redraw(); const now = host(w).hit(hook); out.push([was !== now, doc.activeElement === now]); }
        return out; })()''',
     '''[[true, true], [true, true], [true, true]]''',
     "Страницу рисуют заново, пока клавиатура стоит на кнопке плитки: она остаётся на той же кнопке"),

    ("the_role_comes_later_than_the_page", "",
     '''(() => { const w = ONE({ a: {} }, [cell("a", { mark: "off" })], { on: false }, { admin: false }), before = tiles(w)[1].buttons || []; st.ui.accountRole = "admin"; w.board.paintLive(); return [before, tiles(w)[1].buttons]; })()''',
     '''[[], ["Включить"]]''', "Права пришли позже страницы: кнопка появляется на следующем такте"),

    # ── who is not let in, and the drag
    ("who_is_closed_to_a_machine_and_a_model", "",
     '''(() => { const w = OWNER({ proxies: [{ id: "c1", kind: "consumer", label: "bot", keyTail: "0001", deny: ["host:hotel", "model:mm:north"], models: [], calls: [] }] });
        return [text(host(w).hit(".pb-src-head")), tiles(w)[1].rows[1]]; })()''',
     '''["sabre bot", ["живая", "north", "bot 22,4 ГиБ"]]''', "Отметки «кому запрещена» остались у машины и у модели"),

    ("a_model_is_still_carried", "",
     '''(() => { const el = all(host(OWNER()), "pb-model")[3], said = (name) => el.getAttribute(name); return [said("data-pb-key"), said("data-pb-node"), said("data-output"), said("data-name"), el.querySelectorAll("[data-pb-in]").length, el.querySelectorAll('[data-pb-out="model"]').length]; })()''',
     '''["out:mm:north", "model:out:mm:north", "mm:north", "north", 1, 1]''', "Канат и перетаскивание находят модель по прежним меткам"),
]


def main():
    return js_run("js pool-tiles", "_js_pool_tiles_probe.mjs", PREAMBLE + READERS, PINS)


if __name__ == "__main__":
    sys.exit(main())
