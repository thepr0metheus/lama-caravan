#!/usr/bin/env python3
"""The pools of Routing: each row with the mark of its model, the card it stands on and the row that takes the next request (issue #754).

The real page (static/js/pool-board.js) is drawn in Node with the real modules, over what the controller answers (_js_routing_page.py). The pins read
what a person sees — the triangle and the number, the mark, the name, the place, the word at the right, «nobody answers» in the head, the line over
the pools while the proxy is silent, the rows of «Напрямую» — and what is said to a screen reader. Which row takes the next request is the
controller's answer: the page only draws it, and a real request on the stand is what it is held to. The widths, the moving names and the colours are
the real browser's (scripts/test_js_routing_chrome.py).

Run: python3 scripts/test_js_pool_rows.py
"""
import json
import sys

from _js_pins import run as js_run
from _js_routing_page import PREAMBLE

# How a pin reads a pool: its rows from left to right, what its head says besides the name, and what a screen reader says of a row.
READERS = r"""
const pool = (w, name) => all(w.root, "pb-pool").find((el) => el.hit('[data-t="pb-pool-name"]').getAttribute("value") === name);
const line = (w, name, at) => all(pool(w, name), "pb-row")[at - 1];
const sign = (el) => el.querySelector(".pb-mark")?.getAttribute("title").split(":")[0] ?? (el.querySelector(".pb-cloud") ? "облако" : "");
const word = (el) => text(all(el, "pb-row-word")[0]) || "";
// The triangle and the number, the mark, the name, where the model stands, the word at the right.
const row = (el) => [(all(el, "pb-row-next").length ? "▶" : "") + (text(el.querySelector(".pb-rank")) || ""), sign(el), text(el.querySelector(".pb-row-name, .pb-target.open")), text(el.querySelector(".pb-place")) || "", word(el)];
const rows = (w, name = "pool") => all(pool(w, name), "pb-row").map(row);
const nobody = (w, name = "pool") => text(all(pool(w, name), "pb-pool-nobody")[0]);
const triangles = (w) => all(w.root, "pb-row-next").length;
const silence = (w) => text(all(w.root, "pb-proxy-silent")[0]);
const straight = (w) => all(w.root, "pb-direct-row").map((el) => [sign(el), text(el.hit(".pb-direct-name")), text(el.querySelector(".pb-place")) || "", text(el.hit(".pb-direct-who"))]);
const heard = (el) => { const said = [], walk = (one) => {
    if (one.nodeType === 3) said.push(one.data);
    else if (one.getAttribute("role") === "img") { if (one.getAttribute("aria-hidden") !== "true") said.push(one.getAttribute("aria-label")); }
    else if (one.getAttribute("aria-hidden") !== "true" && one.nodeName !== "BUTTON" && one.getAttribute("role") !== "button") one.childNodes.forEach(walk); };
  walk(el); return said.join(" ").replace(/\s+/g, " ").trim(); };

// What the row of a model says of it while another row takes the next request: the mark and the word. `said` — its row in the group's answer; null — it is in none.
const says = (models, said, over = {}, more = {}) => {
  const other = { word: "running", mem: { 0: 4096 } }, cells = said ? [cell("a", { lastRun: RUN(1, 31666, 24.8), ...said })] : [cell("z")];
  const w = ONE({ a: models, b: other }, cells, over, { next: [TAKES(2)], ...more }), [, mark, , place, said_] = rows(w)[0];
  return [mark, place, said_];
};
"""

ROPELESS = "без каната — потяните от точки к модели"
NO_POOLS = "Пулов пока нет: «+ Новый пул» создаёт пустой пул."
CABLE = " Добавьте в него строки и проведите от каждой строки канат к модели справа. Или перетащите модель справа сюда: получится пул из неё."

PINS = [
    ("a_late_reading_cannot_mark_a_deleted_row_next", "",
     """await (async () => {
       const { PoolStep } = await j("pool-step.js");
       const step = new PoolStep({ id: "a", output: "mm:iris", deletedAt: 7 },
         { pool: { id: "p" }, reading: {}, answer: { answer: "row", stepId: "a" } });
       return [step.gone, step.next];
     })()""", "[true,false]", "An old reply still names this row, but it has lost its model."),
    ("replacing_just_this_row_checks_the_version_that_was_shown", "",
     """await (async () => {
       const { PoolSwap } = await j("pool-swap.js"), { PoolEdits } = await j("pool-edits.js"), { t } = await j("i18n.js");
       const sent = [], words = [], stored = () => ({revision: "v1", steps: [{ id: "a", output: "mm:iris" }]});
       const call = async (path, opts) => {
         sent.push([path, JSON.parse(opts.body)]);
         if (sent.length === 1) return { models: [{ output: "mm:iris", pools: ["One", "Two"], choices: [{target:{ output:"mm:rose" }}] }] };
         throw { status: 409, message: "the pool models changed" };
       };
       const edits = new PoolEdits({ call, stored, read() {}, apply() {}, notify: text => words.push(text) });
       const swap = new PoolSwap({ call, actions: {stored, edits}, paintLive() {}, root: {querySelector() {}} });
       await swap.open("p", "a");
       swap.change({type:"checkbox", checked:false});
       await swap.apply({querySelector: () => ({ value: "0" })});
       return [sent, words[0] === t("poolReplacementGone")];
     })()""", json.dumps([[["/api/pools/replacements", {"poolId":"p","rowId":"a","revision":"v1"}],
         ["/api/pools/replace", {"poolId":"p","rowId":"a","revision":"v1","output":"mm:iris","target":{"output":"mm:rose"},"allPools":False}]], True]),
     "Unchecking the other pools sends one replacement with the original revision. The conflict speaks the page's language."),
    # ── the pools of 2026-12-22, with the row of each that the controller names
    ("owner_s_pools", "", '''(() => { const w = OWNER(); return POOLS.map(([name]) => [name, nobody(w, name), rows(w, name)]); })()''', json.dumps([
        ["agents", None, [["1", "", ROPELESS, "", ""], ["2", "", ROPELESS, "", ""], ["▶3", "облако", "sol", "Plan", ""]]],
        ["conductor", "отвечать некому", [["1", "", ROPELESS, "", ""], ["2", "", ROPELESS, "", ""]]],
        ["first pool", None, [["▶1", "живая", "north", "GPU 1", ""], ["2", "заглушена", "south", "GPU 1", ""], ["3", "выключена", "old-01", "sabre", "сборка выключена"], ["4", "облако", "sol", "Plan", ""]]],
        ["coder", None, [["▶1", "заглушена", "south", "GPU 1", "загрузка ≈25 с"], ["2", "живая", "north", "GPU 1", ""], ["3", "выключена", "old-01", "sabre", "сборка выключена"]]],
        ["hearing", None, [["", "живая", "ear", "GPU 0", ""]]],
        ["helper", None, [["1", "выключена", "old-01", "sabre", "сборка выключена"], ["▶2", "живая", "north", "GPU 1", ""]]],
    ], ensure_ascii=False),
     "Расклад 22.12.2026: у каждой строки значок, карта и треугольник там, где назвал сервер; в пуле из одной строки треугольника нет, у пула без канатов отвечать некому"),

    ("the_group_is_switched_off", "",
     '''(() => { const w = OWNER({ machines: [machine({ ...MODELS(), north: {} })], groups: [SMALL(), BIG({ on: false }, { south: { mark: "off" }, north: { mark: "off", card: null }, east: { mark: "off" } })],
          next: [TAKES(3), NOBODY(), TAKES(4), NOBODY(), TAKES(1), NOBODY()] });
        return [rows(w, "first pool"), rows(w, "coder"), ["first pool", "coder", "conductor"].map((name) => nobody(w, name)), pool(w, "coder").hit('[data-t="pb-pool-nobody"]').getAttribute("title")]; })()''',
     json.dumps([[["1", "группа выключена", "north", "GPU 1", "группа выключена"], ["2", "группа выключена", "south", "GPU 1", "группа выключена"], ["3", "выключена", "old-01", "sabre", "сборка выключена"],
                  ["▶4", "облако", "sol", "Plan", ""]],
                 [["1", "группа выключена", "south", "GPU 1", "группа выключена"], ["2", "группа выключена", "north", "GPU 1", "группа выключена"], ["3", "выключена", "old-01", "sabre", "сборка выключена"]],
                 [None, "отвечать некому", "отвечать некому"], "Ни одна строка пула не ответит. Клиент получит 503"], ensure_ascii=False),
     "Группу на GPU 1 выключили: первый пул уходит в подписку, во втором «отвечать некому»; у пула без единого каната та же надпись"),

    ("the_next_is_not_the_one_that_served_last", "",
     '''(() => { const w = OWNER(); w.top.poolsRuntime.pools = { p3: { selectedStepId: "r2", steps: [{ stepId: "r1", reason: "stopped" }, { stepId: "r2", reason: "ready" }] } }; w.draw();
        const said = rows(w, "coder").map((r) => r[0]); w.top.poolsRuntime.next = {}; w.draw(); return [said, rows(w, "coder").map((r) => r[0])]; })()''',
     '''[["▶1", "2", "3"], ["1", "2", "3"]]''', "Последней отвечала строка 2, а следующий запрос возьмёт строка 1: треугольник у строки 1; сервер ещё не сказал, кто следующий, — его нет ни у кого"),

    ("row_left_to_right", "",
     '''(() => { const el = line(OWNER(), "coder", 1), said = (one, name) => one.getAttribute(name);
        const next = el.hit('[data-t="pb-row-next"]'); return [el.children.map((one) => one.classes[0] || Object.keys(one.attrs)[0]), said(next, "role"), said(next, "aria-label"), said(el, "title"), said(line(OWNER(), "coder", 2), "title"), said(line(OWNER(), "hearing", 1), "title")]; })()''',
     json.dumps([["pb-next", "data-pool-grip", "pb-rank", "pb-mark", "pb-target", "pb-word", "pb-tool", "pb-dot"], "img", "Следующий запрос возьмёт эта строка", "Следующий запрос возьмёт эта строка", None, None], ensure_ascii=False),
     "Строка слева направо: треугольник, номер, значок, имя с картой, слово; подсказка о следующем запросе — у всей строки и у треугольника"),

    ("name_is_one_moving_line", "",
     '''(() => { const w = OWNER({ requests: [ask("live:mm:north", "north")], catalog: [{ id: "north", pool: "live:mm:north", output: "mm:north" }] });
        return [line(w, "coder", 1).hit(".pb-row-name"), all(w.root, "pb-direct-row")[0].hit(".pb-direct-name")].map((el) => [el.firstElementChild.matches(PathLine.LINE), el.firstElementChild.closest(PathLine.NODE)?.getAttribute("data-t-id")]); })()''',
     '''[[true, "p3/r1"], [true, "live:mm:north"]]''', "Имя — одна строка, которая едет под мышью: указать можно на любое место строки пула и строки «Напрямую»"),

    ("what_is_dim_and_what_is_green", "",
     '''(() => { const looks = (el) => el.classes.filter((one) => ["next", "dim", "run", "off", "open", "gone"].includes(one)).join(" ");
        const w = OWNER({ requests: [ask("p2/r1", "north")] }), off = ONE({ a: {} }, [cell("a")], {}, { pools: [["pool", OFF("a"), "gone", ""]], next: [NOBODY()] });
        return [["first pool", "coder"].map((name) => all(pool(w, name), "pb-row").map(looks)), all(pool(off, "pool"), "pb-row").map(looks), line(w, "hearing", 1).classes.includes("next")]; })()''',
     '''[[["next run", "dim", "dim", ""], ["next dim", "", "dim"]], ["dim off", "gone", "open"], false]''',
     "Имена моделей, которые не стоят на карте, тише; зелёная строка — та, что отвечает; рамка — у строки следующего запроса"),

    ("a_name_is_quiet_only_off_the_cards", "",
     '''[[{ word: "running", mem: { 1: 9 } }, { mark: "open", card: 1 }], [{ word: "running", mem: { 1: 9 } }, { waits: { reason: "leaving", card: 1, next: "c-b" } }], [{ word: "running", mem: { 1: 9 } }, { mark: "off" }, { on: false }], [{ word: "starting" }, { mark: "open", card: 1 }],
         [{}, {}], [{}, { mark: "failed", waits: { reason: "failed" } }], [{}, { mark: "off" }, { on: false }]].map(([model, said, over = {}]) => { const el = line(ONE({ a: model }, [cell("a", said)], over, { next: [NOBODY()] }), "pool", 1); return [sign(el), el.classes.includes("dim")]; })''',
     json.dumps([["живая", False], ["уступает карту", False], ["доводит ответы", False], ["встаёт на карту", False], ["заглушена", True], ["не встаёт", True], ["группа выключена", True]], ensure_ascii=False),
     "Тише — только имя той модели, которой нет на карте: уступающая, доводящая ответы и встающая читаются как живая"),

    ("the_hint_of_the_mark_promises_only_what_is_so", "",
     '''[[cell("a", { mark: "open", card: 1 })], [cell("z")]].map((cells) => line(ONE({ a: { word: "starting" } }, cells), "pool", 1).hit(".pb-mark").getAttribute("title"))''',
     '''["встаёт на карту: запрос дождётся её", "встаёт на карту"]''', "Подсказка значка у модели группы: запрос дождётся её; у модели вне групп этого обещания нет"),

    # ── where a model stands
    ("two_cards_and_a_model_of_both", "",
     '''(() => { const w = page({ machines: [machine({ small: { word: "running", mem: { 0: 9216 } }, giant: {}, wide: { word: "running", mem: { 0: 512, 1: 512 } } })], pools: [["pool", "small", "giant", "wide"]], next: [TAKES(1)],
          groups: [group("g1", [0, 1], [cell("small", { mark: "open", card: 0 }), cell("giant", { cardFit: { takes: [], refused: [], words: null, pair: [0, 1] } })])] });
        const card = (at) => line(w, "pool", at).hit(".pb-gpu"); return [rows(w).map((r) => r[3]), [1, 2, 3].map((at) => card(at).getAttribute("data-gpu"))]; })()''',
     '''[["GPU 0", "GPU 0 + 1", "GPU 0 + 1"], ["0", null, null]]''', "Модель на двух картах сразу: «GPU 0 + 1»; у одной карты свой цвет, у двух его нет"),

    ("several_machines", "",
     '''(() => { const second = machine({ m: { word: "running", mem: { 0: 4096 } }, cpu: { word: "running" } }, { id: "india", name: "kilo", ip: "10.0.0.6", engines: [{ kind: "ollama", state: "ok" }] });
        second.outs.push({ id: "mm:tiny", upstreamType: "engine", engine: "ollama", upstreamHost: "10.0.0.6", upstreamPort: 11434, upstreamModel: "tiny", label: "tiny · Ollama", hostId: "india" });
        const w = page({ machines: [machine({ a: { word: "running", mem: { 1: 8192 } } }), second], pools: [["pool", "a", "m", "cpu", "tiny"]], next: [TAKES(1)] }), at = (n) => line(w, "pool", n).hit(".pb-place");
        return [rows(w).map((r) => r[3]), at(2).children.map((one) => [one.nodeName, one.getAttribute("title")])]; })()''',
     '''[["sabre GPU 1", "kilo GPU 0", "kilo", "kilo :11434"], [["SPAN", "kilo"], ["B", null]]]''',
     "Машин больше одной — перед картой имя машины; не на карте — только машина, у движка с портом. Имя машины сжимается отдельно от карты и целиком стоит в подсказке"),

    # ── the words at the right, by the state of the model
    ("the_word_of_each_state_in_a_group", "",
     '''[says({ word: "running", mem: { 1: 22976 } }, { mark: "open", card: 1 }), says({}, {}), says({}, { queue: { waiting: 1, waitingSince: NOW - 3, running: 0 } }), says({ word: "starting" }, { mark: "open", card: 1 }),
         says({ word: "running", mem: { 1: 22976 } }, { waits: { reason: "leaving", card: 1, next: "c-b" } }), says({}, { mark: "failed", waits: { reason: "failed", error: "out of memory" } }), says({}, { mark: "off" }, { on: false }),
         says({ word: "running", mem: { 1: 22976 } }, { mark: "off" }, { on: false }), says({}, { goes: { card: null, reason: "none" }, cardFit: { takes: [], refused: [1], words: "no card takes it" } })]''',
     json.dumps([["живая", "GPU 1", ""], ["заглушена", "GPU 1", ""], ["заглушена, запрос уже ждёт", "GPU 1", ""], ["встаёт на карту", "GPU 1", "стартует"], ["уступает карту", "GPU 1", "уступает карту"], ["не встаёт", "GPU 1", ""],
                 ["группа выключена", "GPU 1", "группа выключена"], ["доводит ответы", "GPU 1", "доводит ответы"], ["не встаёт", "GPU 1", ""]], ensure_ascii=False),
     "Слово каждого состояния модели в группе: у живой, заглушённой и у той, что не встаёт, слов нет — говорит значок (#737)"),

    ("the_word_of_each_state_outside_the_groups", "",
     '''[says({ word: "running", mem: { 1: 22976 } }, null), says({}, null), says({ word: "starting" }, null), says({ word: "failed", crash: { count: 1, retryTry: 1 } }, null), says({ word: "failed", crash: { count: 5, gaveUp: true } }, null),
         says({ word: "running", mem: { 1: 22976 } }, null, HELD("a", { barred: "it takes no requests" })), says({}, null, {}, { said: { answer: null, error: "502" } }), says({ word: "strange" }, null), says({}, null, {}, { node: { online: false } })]''',
     json.dumps([["живая", "GPU 1", ""], ["выключена", "sabre", "сборка выключена"], ["встаёт на карту", "sabre", "стартует"], ["встаёт на карту", "sabre", "стартует"], ["не встаёт", "sabre", ""],
                 ["не принимает запросы", "GPU 1", "не принимает запросы"], ["остановлена", "sabre", "остановлена"], ["не известно", "sabre", "не известно"], ["не известно", "sabre", "машина молчит"]], ensure_ascii=False),
     "Слово каждого состояния вне групп: выключена, чужая на карте группы, группы не прочитаны, машина молчит"),

    ("the_next_row_is_parked", "",
     '''(() => { const at = (said, over = {}, more = {}) => rows(ONE({ a: {}, b: {} }, [cell("a", said), cell("b", said)], over, { next: [TAKES(1)], ...more })).map((r) => [r[0], r[4]]), run = RUN(1, 26966, 16.6);
        return [at({ lastRun: run }), at({}), at({ lastRun: { ...run, state: "stale" } }), at({ lastRun: run, goes: { card: null, reason: "held" } }, HELD("x")), at({ lastRun: run }, {}, { node: { online: false } }), at({ lastRun: run }, {}, { next: [UNKNOWN("not_counted")] })]; })()''',
     json.dumps([[["▶1", "загрузка ≈17 с"], ["2", ""]], [["▶1", "загрузка: не измеряли"], ["2", ""]], [["▶1", "загрузка: не измеряли"], ["2", ""]], [["▶1", "карта занята"], ["2", ""]],
                 [["▶1", "машина молчит"], ["2", "машина молчит"]], [["1", ""], ["2", ""]]], ensure_ascii=False),
     "Следующая строка заглушена: сколько грузится, «не измеряли», «карта занята», а у молчащей машины — «машина молчит»; у другой заглушённой слов нет"),

    ("the_next_row_does_not_start", "",
     '''(() => { const at = (said) => rows(ONE({ a: {} }, [cell("a", { lastRun: RUN(1, 31666, 24.8), ...said })], {}, { next: [TAKES(1)], pools: [["pool", "a", ""]] }))[0]; return [at({ waits: { reason: "failed", error: "out of memory" } }), at({ mark: "failed", waits: { reason: "failed", error: "out of memory" } })].map((r) => [r[0], r[1], r[4]]); })()''',
     '''[["▶1", "не встаёт", ""], ["▶1", "не встаёт", ""]]''', "Следующий запрос попробует ту, что не встала: треугольник у неё, а слов в строке нет, и загрузки тоже (#737)"),

    ("a_request_waits", "",
     '''(() => { const at = (requests, word = "stopped", over = {}) => rows(ONE({ a: { word }, b: {} }, [cell("a", { lastRun: RUN(1, 31666, 24.8) }), cell("b")], {}, { pools: [["pool", "a", "b"], ["other", "a"]], next: [TAKES(1), TAKES(1)], requests, ...over })).map((r) => r[4]);
        return [at([ask("p0/r1", "a", QUEUED(2994))]), at([ask("p0/r1", "a", QUEUED(2994)), ask("p0/r1", "b", QUEUED(59))]), at([ask("p0/r1", "a", QUEUED(null))]), at([ask("p1/r1", "a", QUEUED(2994))]), at([ask("p0/r1", "a", QUEUED(2994))], "starting")]; })()''',
     json.dumps([["ждёт · ещё 49:54", ""], ["ждут 2 · ещё 59 с", ""], ["ждёт в очереди", ""], ["загрузка ≈25 с", ""], ["ждёт · ещё 49:54", ""]], ensure_ascii=False),
     "Запрос этого пула ждёт модель: сколько ещё, сколько их, без срока; ждёт запрос другого пула — здесь слов о нём нет; ожидание важнее слова «стартует»"),

    ("answers_while_a_request_of_this_pool_is_answered", "",
     '''(() => { const at = (...requests) => { const w = OWNER({ requests }); return [rows(w, "first pool")[0][4], rows(w, "helper")[1][4], rows(w, "agents")[2][4]]; };
        return [at(), at(ask("p2/r1", "north")), at(ask("p5/r2", "north")), at(ask("p0/r3", "")), at(ask("p2/r1", "north", { finishedAt: NOW - 1 })), at(ask("live:mm:north", "north"))]; })()''',
     json.dumps([["", "", ""], ["отвечает", "", ""], ["", "отвечает", ""], ["", "", "отвечает"], ["", "", ""], ["", "", ""]], ensure_ascii=False),
     "«Отвечает» — только пока идёт ответ на запрос этого пула: чужой пул, прямой запрос и ответ, который кончился, слова не дают; у подписки так же"),

    ("a_live_model_the_pool_passes_over_says_why", "",
     '''(() => { const at = (reason, next = TAKES(2, { r1: reason })) => { const models = { a: { word: "running", mem: { 1: 4096 } }, b: { word: "running", mem: { 1: 4096 } } };
          return rows(ONE(models, [cell("a", { mark: "open", card: 1 }), cell("b", { mark: "open", card: 1 })], {}, { next: [next] }))[0].slice(0, 5).filter((_, i) => i !== 2 && i !== 3); };
        return [at("ready"), at("unavailable"), at("probe", TAKES(1, { r1: "probe" })), at("busy"), at("busy", TAKES(1, { r1: "busy" })), at("busy", UNKNOWN("limit_unread", { stepId: "r2", reasons: { r1: "busy", r2: "unread" } })), at("stopped")]; })()''',
     json.dumps([["1", "живая", ""], ["1", "живая", "Недоступен"], ["▶1", "живая", "проба — повтор"], ["1", "живая", "занята — уступает"], ["▶1", "живая", ""], ["1", "живая", ""], ["1", "живая", ""]], ensure_ascii=False),
     "Живую модель пул пропускает: она только что не ответила, её проверяет один запрос, она занята и ждать её пул не должен. Иначе зелёный круг спорил бы с треугольником"),

    ("a_busy_row_behind_the_next_one_says_nothing", "",
     '''(() => { const models = { a: { word: "running", mem: { 1: 4096 } }, b: { word: "running", mem: { 1: 4096 } }, c: { word: "running", mem: { 1: 4096 } } }, open = ["a", "b", "c"].map((id) => cell(id, { mark: "open", card: 1 }));
        return rows(ONE(models, open, {}, { pools: [["pool", "a", "b", "c"]], next: [TAKES(2, { r1: "busy", r2: "ready", r3: "busy" })] })).map((row) => [row[0], row[4]]); })()''',
     '''[["1","занята — уступает"],["▶2",""],["3",""]]''', "Занята и строка после следующей: очередь до неё не дошла, слов нет — слово есть у той, мимо которой запрос прошёл"),

    # ── «nobody», and what is not known
    ("nobody_answers", "",
     '''(() => { const at = (rows_, next) => nobody(ONE({ a: {} }, [], {}, { pools: [["pool", ...rows_]], next: [next] })); return [at(["a"], NOBODY()), at(["", ""], NOBODY()), at([], NOBODY()), at(["a", ""], NOBODY()), at(["a"], TAKES(1)), at(["a"], UNKNOWN("limit_unread", { stepId: "r1" }))]; })()''',
     '''["отвечать некому", "отвечать некому", "отвечать некому", "отвечать некому", null, null]''', "«Отвечать некому» — и у пула из одной строки; даже без строк, но не при неизвестном ответе"),

    ("the_proxy_is_silent", "",
     '''(() => { const w = OWNER({ next: POOLS.map(() => UNKNOWN("proxy_silent")) }), order = ["pb-direct", "pb-reader-block", "pb-proxy-silent", "pb-pool"].map((hook) => w.root.markup.indexOf('data-t="' + hook + '"'));
        const box = all(w.root, "pb-proxy")[0]; return [silence(w), triangles(w), rows(w, "coder"), order.every((at, i) => at > 0 && (!i || at > order[i - 1])), box.getAttribute("role"), silence(OWNER()), silence(OWNER({ next: [] })), silence(OWNER({ pools: [], next: [] }))]; })()''',
     json.dumps(["Прокси молчит: кто ответит на запрос, не известно. Значки моделей верны, их сообщает машина.", 0,
                 [["1", "заглушена", "south", "GPU 1", ""], ["2", "живая", "north", "GPU 1", ""], ["3", "выключена", "old-01", "sabre", "сборка выключена"]], True, "status", None, None, None], ensure_ascii=False),
     "Прокси молчит: одна строка над пулами, треугольников нет, значки моделей на месте; прокси ещё не дошёл до пулов — строки нет"),

    ("the_line_about_the_proxy_comes_and_goes_with_the_beat", "",
     '''(() => { const w = OWNER(), box = all(w.root, "pb-proxy")[0]; w.beat(POOLS.map(() => UNKNOWN("proxy_silent"))); const said = [silence(w), triangles(w)]; w.beat(NEXT()); return [...said, silence(w), triangles(w), all(w.root, "pb-proxy")[0] === box]; })()''',
     json.dumps(["Прокси молчит: кто ответит на запрос, не известно. Значки моделей верны, их сообщает машина.", 0, None, 4, True], ensure_ascii=False),
     "Прокси замолчал и заговорил: строка приходит и уходит на такте, место для неё стоит всегда — экранная читалка её услышит"),

    ("the_controller_does_not_answer", "",
     '''(() => { const w = OWNER(), box = all(w.root, "pb-proxy")[0], at = (since) => { w.silentSince = since; w.beat(); return [silence(w), triangles(w)]; };
        const said = [at(NOW * 1000 - 60000), at(null)]; w.beat(POOLS.map(() => UNKNOWN("proxy_silent"))); return [...said, at(NOW * 1000 - 60000)[0].split(":")[0], all(w.root, "pb-proxy")[0] === box]; })()''',
     json.dumps([[None, 4], [None, 4], "Прокси молчит", True], ensure_ascii=False),
     "Караван не отвечает (#772): над пулами об этом ни слова, треугольники и пулы стоят как были — говорит панель внизу; что он сказал о прокси последним, стоит и дальше"),

    # ── the rows that lead to an account
    ("the_words_of_an_account", "",
     '''(() => { const at = (reason, over = {}) => { const w = ONE({ b: { word: "running", mem: { 1: 4096 } } }, [cell("b", { mark: "open", card: 1 })], {}, { pools: [["pool", "@plan/sol", "b"]], accounts: [ACCOUNT("plan", "Plan", over)], next: [TAKES(2, reason ? { r1: reason } : {})] });
          return [word(line(w, "pool", 1)), all(line(w, "pool", 1), "pb-row-word")[0]?.getAttribute("data-t-state") ?? null, line(w, "pool", 1).getAttribute("data-t-state")]; };
        const keyed = { accountType: "", subscription: false };
        return Object.fromEntries([["", {}], ["ready", {}], ["switch", {}], ["reserve", {}], ["quota", {}], ["payment", {}], ["auth_rejected", {}], ["credential_missing", {}], ["model_unavailable", {}], ["usage_unknown", {}], ["unread", {}], ["unreached", {}], ["failing", {}], ["format_unsupported", {}],
          ["some_new_word", {}], ["no sign-in", { hasCredential: false }], ["no key", { hasCredential: false, ...keyed }],
          ["keys unread", { hasCredential: false, credentialUnread: true }], ["its key unread", { hasCredential: false, credentialUnread: true, ...keyed }]].map(([reason, over]) => [reason, at(reason, over)])); })()''',
     json.dumps({"": ["", None, "ready"], "ready": ["", None, "ready"], **{reason: [said, tone, reason] for reason, said, tone in (
                     ("switch", "Уровень переключения достигнут", "warn"), ("reserve", "Порог остановки достигнут", "warn"), ("quota", "Лимит исчерпан", "warn"), ("payment", "Нужна оплата", "warn"),
                     ("auth_rejected", "Вход отклонён", "warn"), ("credential_missing", "Требуется вход", "warn"), ("model_unavailable", "Модели нет в списке", "warn"), ("usage_unknown", "Лимиты неизвестны", "mute"),
                     ("unread", "Лимиты неизвестны", "mute"), ("unreached", "Недоступен", "mute"), ("failing", "Недоступен", "mute"), ("format_unsupported", "Только чат", "mute"), ("some_new_word", "Недоступен", "mute"))},
                 "no sign-in": ["Требуется вход", "warn", "login"], "no key": ["Ключа пока нет", "warn", "login"],
                 "keys unread": ["Ключи не прочитаны", "warn", "login"], "its key unread": ["Ключи не прочитаны", "warn", "login"]}, ensure_ascii=False),
     "Слова отказов у подписок и ключей прежние; у готовой строки слов нет; файл ключей не прочитан (#769) — «Ключи не прочитаны», а не «Требуется вход» и не «Ключа пока нет»"),

    ("a_limit_nobody_read", "",
     '''(() => { const w = OWNER({ next: [UNKNOWN("limit_unread", { stepId: "r3", reasons: { r3: "unread" } })] }); return [rows(w, "agents")[2], nobody(w, "agents"), silence(w)]; })()''',
     '''[["3", "облако", "sol", "Plan", "Лимиты неизвестны"], null, null]''', "Лимит подписки ещё не читали: кто возьмёт запрос, не известно — треугольника нет, у строки сказано почему"),

    ("when_the_model_left", "",
     """await (async () => {
       const {PoolTarget} = await j("pool-step.js"), {Dating} = await j("i18n-data.js");
       const date = Dating.of("ru"), year = new Date().getFullYear();
       return [year, year-1].map(y => {
         const at = new Date(y, 11, 18, 12).getTime()/1000;
         const place = new PoolTarget({output:"mm:iris", outputName:"Iris", deletedAt:at}, {}).placeHtml();
         return place.includes('title="' + date.date(at) + '"') && place.includes('>удалена ' + (y === year ? date.day(at) : date.dayYear(at)) + '<');
       });
     })()""", "[true,true]", "Короткая дата удаления, год для прошлой зимы и полная дата в подсказке."),

    ("what_is_gone", "",
     '''(() => { const w = OWNER({ pools: [["pool", "lost", "@away/sol", "north"]], next: [TAKES(3, { r1: "output_missing", r2: "credential_missing" })] }); return [rows(w), [1, 2].map((at) => [line(w, "pool", at).getAttribute("data-t-state"), line(w, "pool", at).hit(".pb-mark").getAttribute("data-look")]), heard(line(w, "pool", 1)),
        [1, 2, 3].map((at) => line(w, "pool", at).hit('[data-pb-out="row"]').classes.includes("open"))]; })()''',
     json.dumps([[["1", "такой больше нет", "—", "такой модели нет", ""], ["2", "такой больше нет", "sol", "аккаунта больше нет", ""], ["▶3", "живая", "north", "GPU 1", ""]], [["gone", "gone"], ["gone", "gone"]],
                 "1 — такой модели нет", [True, True, False]], ensure_ascii=False),
     "Имя модели неизвестно, код не показываем. У аккаунта остаётся прежняя подпись. Канат от такой строки не идёт: точка пунктирная (#775), у строки с моделью — целая."),

    ("a_row_switched_off", "",
     '''(() => { const w = OWNER({ pools: [["pool", OFF("north"), OFF("@plan/sol"), OFF(""), "south"]], next: [TAKES(4, { r1: "disabled", r2: "disabled" })] }); return rows(w).map((r, i) => [r[0], r[4], line(w, "pool", i + 1).getAttribute("data-t-state")]); })()''',
     '''[["1", "Исключён", "disabled"], ["2", "Исключён", "disabled"], ["3", "", "open"], ["▶4", "загрузка ≈25 с", "held"]]''', "Строку выключили: слово «Исключён» остаётся, треугольник её пропускает"),

    ("a_word_of_an_older_proxy", "",
     '''(() => { const w = OWNER({ next: [NOBODY({ r3: "closed" }), NOBODY(), TAKES(3, { r1: "closed" })] }); return [rows(w, "agents")[2], rows(w, "first pool")[0], ["agents", "first pool"].map((name, i) => line(w, name, i ? 1 : 3).getAttribute("data-t-state"))]; })()''',
     json.dumps([["3", "облако", "sol", "Plan", "Недоступен"], ["1", "живая", "north", "GPU 1", ""], ["closed", "live"]], ensure_ascii=False),
     "Прокси прежней версии ещё говорит «closed» — закрыта по расписанию (#766): у подписки слово незнакомой причины, у живой модели слов нет, часов нет нигде"),

    # ── what is said aloud
    ("a_screen_reader_hears_each_thing_once", "",
     '''(() => { const w = OWNER({ requests: [ask("p2/r1", "north")] }), off = ONE({ a: {} }, [], {}, { next: [NOBODY()] });
        return [heard(line(w, "first pool", 1)), heard(line(w, "coder", 1)), heard(line(w, "coder", 3)), heard(line(w, "agents", 3)), heard(line(w, "agents", 1)), heard(line(off, "pool", 1))]; })()''',
     json.dumps(["Следующий запрос возьмёт эта строка 1 живая north GPU 1 отвечает", "Следующий запрос возьмёт эта строка 1 заглушена south GPU 1 загрузка ≈25 с", "3 old-01 sabre сборка выключена",
                 "Следующий запрос возьмёт эта строка 3 sol Plan", "1 " + ROPELESS, "a sabre сборка выключена"], ensure_ascii=False),
     "Экранная читалка слышит треугольник, номер, состояние, имя, карту и слово; слово говорит о состоянии само — значок молчит"),

    # ── the beat: what changed is written in place
    ("the_triangle_moves_in_place", "",
     '''(() => { const w = OWNER(), names = ["first pool", "coder"], before = names.flatMap((name) => all(pool(w, name), "pb-row")), field = pool(w, "coder").hit('[data-t="pb-pool-name"]'), tool = line(w, "coder", 1).hit('[data-t="pb-row-remove"]');
        field.value = "coder at night"; tool.focus(); const quiet = w.beat();
        const next = NEXT(); next[3] = TAKES(2); const painted = w.beat(next), after = names.flatMap((name) => all(pool(w, name), "pb-row"));
        return [quiet, painted, rows(w, "coder").map((r) => [r[0], r[4]]), after.length === before.length && after.every((el, i) => el === before[i]), w.root.doc.activeElement === tool, field.value, w.beat()]; })()''',
     '''[0, 1, [["1", ""], ["▶2", ""], ["3", "сборка выключена"]], true, true, "coder at night", 0]''',
     "Сервер назвал другую строку: треугольник переходит на такте, строки те же самые, клавиатура и набранное имя на месте; ничего не изменилось — страница не тронута"),

    ("a_request_comes_waits_and_is_answered", "",
     '''(() => { const w = OWNER(), first = line(w, "coder", 1), said = [], look = () => said.push(rows(w, "coder")[0].filter((_, i) => i !== 2 && i !== 3)); look();
        w.requests = [ask("p3/r1", "south", QUEUED(2994))]; w.beat(); look();
        w.now += 1; w.beat(); look();
        w.requests = [ask("p3/r1", "south")]; w.top.nodes[0].entryModels.find((one) => one.id === "south").state = "running"; w.said = { answer: { ok: true, groups: [SMALL(), BIG({}, { south: { mark: "open", card: 1 }, north: { mark: "held", card: null } })] }, at: 2 }; w.beat(); look();
        w.requests = []; w.beat(); look(); return [said, line(w, "coder", 1) === first]; })()''',
     json.dumps([[["▶1", "заглушена", "загрузка ≈25 с"], ["▶1", "заглушена, запрос уже ждёт", "ждёт · ещё 49:54"], ["▶1", "заглушена, запрос уже ждёт", "ждёт · ещё 49:53"], ["▶1", "живая", "отвечает"], ["▶1", "живая", ""]], True], ensure_ascii=False),
     "Запрос пришёл, ждёт, на него отвечают, ответ кончился: слова сменяют друг друга в той же строке, секунды идут"),

    ("a_row_in_the_hand_is_left_alone", "",
     '''(() => { const w = OWNER(), next = NEXT(); next[3] = TAKES(2); w.board.drag = {}; const held = w.beat(next); w.board.drag = null; return [held, w.beat(), rows(w, "coder").map((r) => r[0])]; })()''',
     '''[0, 1, ["1", "▶2", "3"]]''', "Пока человек тянет канат или строку, пулы не трогают; отпустил — написали"),

    ("a_rope_let_go_takes_nothing_with_it", "",
     '''await (async () => { const w = OWNER(), b = w.board, live = () => w.root.querySelectorAll("[data-pb-live]").map((el) => el.getAttribute("data-t")), before = live(), ropes = () => w.root.querySelectorAll(".pb-cable.live").length, said = [];
        for (const to of [60, 10]) { const at = { pointerId: to, clientX: 10, clientY: 10 }; b.press({ ...at, target: w.root.hit('[data-pb-row="r1"] [data-pb-out="row"]'), button: 0, preventDefault() {} });
          b.follow({ ...at, clientX: to }); said.push(ropes()); await b.release({ ...at, type: "pointerup", clientX: to }); said.push(ropes(), live().join() === before.join()); }
        return [before.slice(0, 2), said]; })()''',
     '[["pb-direct", "pb-proxy"], [1, 0, true, 0, 0, true]]',
     "Канат отпустили мимо модели, и точку просто нажали: каната в руке больше нет, а блоки страницы, «Напрямую» первым, стоят все"),

    # ── «Напрямую»
    ("straight_rows", "",
     '''(() => { const catalog = [["north", "mm:north"], ["south", "mm:south"], ["old-01", "mm:old-01"]].map(([id, output]) => ({ id, output, pool: "live:" + output })).concat({ id: "sol", pool: "live:acc:plan/sol", accountId: "plan", model: "sol" });
        const w = OWNER({ catalog, proxies: [{ id: "client", kind: "consumer", label: "bot", keyTail: "0001", deny: [], models: [], calls: [] }],
          requests: [ask("live:mm:north", "north"), ask("live:mm:south", "south", { finishedAt: NOW - 2 }), ask("live:acc:plan/sol", ""), ask("live:mm:nobody-knows", "")] });
        return [straight(w), all(w.root, "pb-direct-row").map((el) => heard(el))[0]]; })()''',
     json.dumps([[["живая", "north", "GPU 1", "bot"], ["облако", "sol", "Plan", "bot"], ["", "live:mm:nobody-knows", "", "bot"], ["заглушена", "south", "GPU 1", "bot · только что"]], "живая north GPU 1 bot"], ensure_ascii=False),
     "«Напрямую»: тот же значок и та же карта, у подписки облако; модель, которую доска не знает, — без значка"),

    ("straight_rows_follow_the_beat", "",
     '''(() => { const catalog = [{ id: "north", output: "mm:north", pool: "live:mm:north" }], w = OWNER({ catalog }), block = all(w.root, "pb-direct")[0], none = straight(w);
        w.requests = [ask("live:mm:north", "north")]; w.beat(); const one = straight(w), el = all(w.root, "pb-direct-row")[0];
        w.said = { answer: { ok: true, groups: [SMALL(), BIG({}, { north: { waits: { reason: "leaving", card: 1, next: "c-south" } } })] }, at: 2 }; w.beat();
        return [none, one, straight(w), all(w.root, "pb-direct-row")[0] === el, all(w.root, "pb-direct")[0] === block, block.getAttribute("data-t-state")]; })()''',
     json.dumps([[], [["живая", "north", "GPU 1", "?"]], [["уступает карту", "north", "GPU 1", "?"]], True, True, "paths"], ensure_ascii=False),
     "Строка «Напрямую» приходит на такте, и значок меняется в ней же"),

    ("a_straight_row_stands_before_its_cables_are_drawn", "",
     '''(() => { const catalog = [{ id: "north", output: "mm:north", pool: "live:mm:north" }], w = OWNER({ catalog }), said = [w.board.paintDirect()];
        w.requests = [ask("live:mm:north", "north")]; said.push(w.board.paintDirect(), straight(w).length, w.board.paintDirect()); w.requests = []; said.push(w.board.paintDirect(), straight(w).length); return said; })()''',
     "[0, 1, 1, 0, 1, 0]", "Канаты рисуют после строки «Напрямую», к которой они идут: путь пришёл или ушёл — блок написан на месте, то же самое — не тронут"),

    # ── what stays as it was
    ("no_pools", "",
     '''(() => { const bare = { machines: [], groups: [], pools: [], next: [] }, plan = [ACCOUNT("plan", "Plan")], said = (over) => { const w = page({ ...bare, ...over }); if (over.added) { w.top.addedModels = over.added; w.draw(); } return text(all(w.root, "pb-no-pools")[0]); };
        return [text(all(OWNER({ pools: [], next: [] }).root, "pb-no-pools")[0]), said({ accounts: plan, added: { plan: ["sol"] } }), said({ accounts: plan }), said({}), all(OWNER().root, "pb-no-pools").length]; })()''',
     json.dumps([NO_POOLS + CABLE, NO_POOLS + CABLE, NO_POOLS, NO_POOLS, 0], ensure_ascii=False),
     "Пулов нет: сказано, как завести пул. Как вести к модели канат и что её можно перетащить, сказано там, где справа есть хоть одна модель — машины или аккаунта (#772); negative: аккаунт без моделей и новый Караван — этих слов нет"),

    ("a_row_is_still_carried_and_cabled", "",
     '''(() => { const el = line(OWNER(), "coder", 1), said = (name) => el.getAttribute(name), open = line(OWNER(), "agents", 1), one = line(OWNER(), "hearing", 1);
        return [["data-pool-step", "data-pb-row", "data-pb-node", "data-t-id", "data-t-state"].map(said), el.parentElement.classes, el.querySelectorAll("[data-pool-grip]").length, el.hit('[data-pb-out="row"]').classes, open.hit('[data-pb-out="row"]').classes, one.querySelectorAll("[data-pool-grip]").length,
          one.parentElement.parentElement.classes, open.getAttribute("data-t-state")]; })()''',
     '''[["r1", "r1", "row:p3/r1", "p3/r1", "held"], ["pool-rung"], 1, ["pb-dot", "out"], ["pb-dot", "out", "open"], 0, ["pool-ladder", "pb-rows"], "open"]''',
     "Канат и перетаскивание находят строку по прежним меткам; в пуле из одной строки её некуда переставить"),

    ("the_head_of_a_pool", "",
     '''(() => { const w = OWNER({ next: [NOBODY()] }); w.top.pools[0].kind = { jobs: ["llm"], inputs: ["image"], languages: [] }; w.draw(); const head = pool(w, "agents").hit(".pb-pool-head");
        return [head.children.map((one) => one.getAttribute("data-t") || one.classes[0]), text(all(head, "pb-pool-turns")[0])]; })()''',
     '''[["pb-card-grip", "pb-pool-id", "pb-pool-name", "pb-pool-nobody", "pb-pool-turns", "pb-kind", "pb-pool-copy", "pb-pool-delete"], "3 по очереди"]''',
     "Шапка пула: имя, «отвечать некому», «N по очереди», что он делает, кнопки"),
]


def main():
    return js_run("js pool-rows", "_js_pool_rows_probe.mjs", PREAMBLE + READERS, PINS)


if __name__ == "__main__":
    sys.exit(main())
