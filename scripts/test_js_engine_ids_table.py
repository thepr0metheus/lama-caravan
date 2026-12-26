#!/usr/bin/env python3
"""The table «Айдишники движков» of /engines: its rows, the search in its head, the note of an engine under the mouse (issue #760, step 3).

The real page over a made-up caravan (_js_engines_page.py), one row of every kind there is. Pinned: what a row says; that any row opens and stays open over a
reading of the page, a search and another row's press; what the one search field finds — a number, a name, a version, a job, a word of the note, which is then
shown under the row —; the drag by an opened row; the words of a table that is not read; who sees which buttons; and the note of an engine as a tip, by the mouse
and by the keyboard. What an opened row holds is test_js_engine_row.py's.

    python3 scripts/test_js_engine_ids_table.py

A script of procedures, not of objects: the pins are a table in _js_pins.py's form, and nothing here keeps a state.
"""

import json
import sys

from _js_engines_page import PREAMBLE
from _js_pins import run

HERE = "везде есть"
ROWS = [["E21 · main", "🪨 Basalt", "0.10.0 точная", "1", "6", HERE], ["E33", "🪨 Basalt", "0.8.0 точная", "1", "1", HERE], ["E7", "◌ Strata", "v0.2.28 точная", "0", "5", HERE],
        ["E32", "◌ Strata", "v0.2.33 нет на alpha-pc точная", "0", "5", "нет на alpha-pc"], ["E8", "◌ Strata · DS", "v0.2.13.1 точная", "0", "4", HERE],
        ["E12", "◌ whisper.cpp", "1.8.2 по пакету", "1", "0", HERE], ["E28", "◌ poly", "v0.2.20 точная переходник v3", "0", "3", HERE],
        ["E26", "◌ Ollama", "без версии", "0", "0", "—"], ["E25", "◌ Own command", "без версии", "0", "0", "—"]]
NUMBERS = [row[0].split(" ")[0] for row in ROWS]
SUB = "9 · сборка выбирает айдишник, за айдишником стоят движок и версия"
BASALT = ["🪨 Basalt", "Main engine of the day.", "Takes the whole card."]


def said(value):
    return json.dumps(value, ensure_ascii=False)


def keyboard(steps):
    """The pin's expression: the keyboard on a control `it` of a page drawn over itself, as PageFocus keeps it. `draw(shut, late)` is one drawing: it shuts the control or
    not, and a browser that is `late` takes the keyboard off a shut one only after the drawing. `on()`: whether the keyboard is on the control."""
    return f"""await (async () => {{ const {{ PageFocus }} = await import("../static/js/page-focus.js"), body = {{}}, doc = {{ body, querySelector: () => it }}, focus = new PageFocus(doc);
        const it = {{ disabled: false, closest: () => it, getAttribute: () => "it", focus() {{ if (!it.disabled) doc.activeElement = it; }} }}, on = () => doc.activeElement === it; doc.activeElement = it;
        const draw = (shut, late) => {{ const key = focus.take(); it.disabled = shut; if (shut && !late && on()) doc.activeElement = body; focus.give(key); if (shut && on()) doc.activeElement = body; }}; {steps} }})()"""


def visit(steps, opened="engines: ROWS()"):
    """The pin's expression: a visit to the page, and `steps` done there."""
    return f"await (async () => {{ const v = await Visit.open({{ {opened} }}); {steps} }})()"


PINS = [
    # ── the rows
    ("table_rows", "", visit("return [v.count, v.table]; "), said([SUB, ROWS]), "Строка говорит номер и имя, движок со значком, версию и её пометки, счёт сборок и команд, где версии нет"),

    ("table_head", "", visit("""const words = (el) => (el.children.length ? el.children.map(words) : el.textContent); const num = v.row("E21").querySelectorAll('[role="cell"]')[4];
        return [v.doc.hit(".engine-ids-hd").children.map(words), num.textContent, num.getAttribute("data-unit")]; """),
     said([["", "Айдишник", "Движок", "Версия", ["Сборок", "Сб."], "Команд", "Машины без версии", ""], "1", "Сб."]), "Где таблице тесно, вместо «Сборок» стоит «Сб.», а без заголовка это слово стоит у самого числа"),

    ("table_foot", "", visit("""const el = v.doc.hit("#engine-ids"); return [el.contains(v.row("E21")), el.getAttribute("data-t-state"), el.querySelectorAll(".engine-ids-foot svg").length, ...el.querySelectorAll(".engine-ids-foot").map((line) => seen(line))]; """),
     said([True, "read", 1, "Порядок — как у вкладок на странице «Параметры запуска». Тяните строку за . Команд — в скольких алиасах у айдишника есть команда. Сборок — сколько сборок его взяли.",
           "Номер удалённой строки получает следующая новая строка. Старые копии файла, где караван хранит настройки, помнят номер, а не строку. Так же в вашей переписке, задачах и заметках: запись со старым номером могла относиться к прежней строке."]),
     "Адрес /engines#engine-ids ведёт к таблице. Под ней сказано про порядок, счёт и номера"),

    ("table_own_launch", "", visit("""const { launch } = v.caravan.engines.poly.versions[0].ids[0], mark = () => { const el = v.row("E28").hit('[data-t="engine-ids-launch-badge"]'); return [seen(el), el.classes.includes("is-busy")]; };
        const out = [mark()]; launch.adapter.ready = false; await v.again(); out.push(mark()); launch.adapter = null; await v.again(); return [...out, mark(), v.doc.querySelectorAll('[data-t="engine-ids-launch-badge"]').length]; """),
     said([["переходник v3", False], ["переходник не готов", True], ["свой запуск", False], 1]), "Своя строка запуска видна у версии: переходник и его ревизия, переходник не готов, запуск без переходника. У движка из пакета пометки нет"),

    ("table_opens", "", visit("""const label = () => { const el = v.row("E7").hit('button[data-engine-ids-act="toggle"]'); return [el.getAttribute("aria-expanded"), el.getAttribute("aria-label")]; };
        const out = [v.opened, label()]; await v.unfold("E7"); out.push(v.opened, label()); await v.unfold("E26"); out.push(v.opened); await v.unfold("E7"); return [...out, v.opened, label()]; """),
     said([[], ["false", "Раскрыть E7"], ["E7"], ["true", "Свернуть E7"], ["E7", "E26"], ["E26"], ["false", "Раскрыть E7"]]), "Раскрывается любая строка, и своей соседки она не закрывает"),

    ("table_opens_by_its_line", "", visit("""await v.pressed('[data-t-id="E8"] .engine-ids-line'); const out = [v.opened]; await v.pressed('[data-t-id="E8"] .engine-ids-line'); return [...out, v.opened]; """),
     said([["E8"], []]), "Нажали на саму строку, а не на стрелку: она раскрылась, потом свернулась"),

    ("table_opened_stays", "", visit("""await v.unfold("E7"); const row = v.row("E7"), arrow = v.doc.activeElement; await v.again(); return [v.opened, v.row("E7") === row, v.doc.activeElement === arrow, arrow.isConnected]; """),
     said([["E7"], True, True, True]), "Страница прочитана снова: строка открыта, это та же самая строка, клавиатура осталась на её стрелке"),

    ("table_opened_is_the_row", "", visit("""await v.unfold("E8"); v.caravan.engines["strata-ds"].versions[0].ids[0].rowId = "r-another"; await v.again(); return v.opened; """),
     said([]), "Номер достался другой строке: она закрыта, раскрыта была не она"),

    # ── the keyboard
    ("keyboard_comes_back", "", keyboard("""const out = []; for (const late of [true, false]) { draw(true, late); out.push(on()); draw(true, late); out.push(on()); draw(false); out.push(on()); } return out; """),
     said([False, False, True] * 2), "Кнопку закрыли, пока идёт запись, и браузер снял с неё клавиатуру, сразу или чуть позже: открыли — клавиатура снова на ней"),

    ("keyboard_left", "", keyboard("""const other = { disabled: false, closest: () => null }, out = []; draw(false); doc.activeElement = body; draw(false); out.push(on());
        doc.activeElement = it; draw(true); doc.activeElement = other; draw(false); out.push(doc.activeElement === other); doc.activeElement = body; draw(false); return [...out, on()]; """),
     said([False, True, False]), "Человек сам ушёл с кнопки или занялся другим полем: ни одна отрисовка не возвращает клавиатуру назад"),

    # ── the search
    ("find_by_number", "", visit("""const by = async (words) => { await v.seek(words); return [v.numbers, v.count]; }; return [await by("e7"), await by("Е21"), await by("E2"), await by(" E33 ")]; """),
     said([[["E7"], "показано 1 из 9"], [["E21"], "показано 1 из 9"], [[], "показано 0 из 9"], [["E33"], "показано 1 из 9"]]), "Номер ищется целиком, латинской и русской буквой: E2 — не E21"),

    ("find_by_words", "", visit("""const by = async (words) => { await v.seek(words); return v.numbers; }; return [await by("STRATA"), await by("strata v0.2.33"), await by("main"), await by("речь"), await by("0.8"), await by("(")]; """),
     said([["E7", "E32", "E8"], ["E32"], ["E21", "E33"], ["E12"], ["E33"], []]), "Имя движка, версия, своё имя айдишника, задача, слово заметки — одним полем, несколько слов вместе. Скобка — просто скобка"),

    ("find_in_the_note", "", visit("""await v.seek("card"); const out = [v.numbers, v.hit("E21")]; await v.seek("basalt CARD"); out.push(v.numbers, v.hit("E33")); await v.seek("harbour"); return [...out, v.numbers, v.hit("E7")]; """),
     said([["E21", "E33"], "Takes the whole [card].", ["E21", "E33"], "Takes the whole [card].", ["E7", "E32"], "… its beginning and is found there: the quiet [harbour] at night."]),
     "Слово нашлось только в заметке: её строка видна под строкой таблицы, слово отмечено, далёкое слово видно тоже"),

    ("find_marks_every_word", "", visit("""const by = async (words, note) => { if (note) v.page.engine("basalt").note = note; await v.seek(words); return v.hit("E33"); };
        return [await by("card main"), await by("card main basalt"), await by("whole card"), await by("day night", `The day begins. ${"Nothing of it is in these words. ".repeat(3)}Then the night comes.`), await by("emb ember berth", "The embers of Emberth."), await by("<b> card", "A card & a <b> tag"),
          await by("ember berth", "Emberth stands."), await by("loud quiet", "Quiet nights.\\nA loud card for quiet days.")]; """),
     said(["[Main] engine of the day. / Takes the whole [card].", "[Main] engine of the day. / Takes the whole [card].", "Takes the [whole] [card].",
           "The [day] … Nothing of it is in these words. Then the [night] comes.", "The [ember]s of Em[berth].", "A [card] & a [<b>] tag",
           "[Ember][th] stands.", "A [loud] card for [quiet] days."]),
     "Два слова нашлись в заметке: отмечены оба. Они в разных её строках — видны обе строки, в одной — одна. Слова между далёкими знаками пропущены, иначе второго не видно. "
     "Слова, которые заходят друг на друга, не повторяют букв. Строка, которую показали ради одного слова, годится и для другого"),

    ("find_in_a_line_without_spaces", "", visit("""v.page.engine("strata").note = "首".repeat(80) + "港 " + "尾".repeat(5); await v.seek("港"); return v.hit("E7"); """), said("… " + "首" * 48 + "[港] " + "尾" * 5),
     "Строка заметки без пробелов перед словом: видно его начало, а не пустое место"),

    ("find_by_itself_shows_no_note", "", visit("""await v.seek("basalt"); const out = [v.numbers, v.hit("E21")]; await v.seek("main"); return [...out, v.hit("E21"), v.hit("E33")]; """),
     said([["E21", "E33"], None, None, "[Main] engine of the day."]), "Строка подошла сама, хотя бы своим именем: заметки под ней нет"),

    ("find_every_word", "", visit("""await v.seek("card zzz"); return v.numbers; """), said([]), "Одно слово нашлось в заметке, второго нет нигде: строка не подходит"),

    ("find_nothing", "", visit("""await v.seek("zzz"); const out = [v.note, v.numbers, v.count]; await v.pressed('[data-engine-ids-act="clear"]');
        return [...out, v.numbers.length, v.doc.hit("[data-engine-ids-find]").value, v.doc.activeElement === v.doc.hit("[data-engine-ids-find]"), v.count]; """),
     said([["nothing", "Под поиск не подходит ни один айдишник. Очистить"], [], "показано 0 из 9", 9, "", True, SUB]), "Ничего не нашлось: страница говорит об этом. «Очистить» вернула все строки, курсор в поле"),

    ("find_stays", "", visit("""await v.unfold("E7"); await v.unfold("E8"); await v.seek("v0.2.28"); const field = v.doc.activeElement; field.setSelectionRange(2, 4); await v.again();
        const out = [v.numbers, v.opened, v.doc.activeElement === field, field.value, field.selectionStart, field.selectionEnd]; await v.seek(""); return [...out, v.opened]; """),
     said([["E7"], ["E7"], True, "v0.2.28", 2, 4, ["E7", "E8"]]), "Страница прочитана снова: поле, курсор и найденное стоят. После поиска раскрыто то же, что до него"),

    ("find_keeps_the_strip", "", visit("""const lines = v.lines.length; await v.seek("ollama"); return [lines > 0, v.lines.length === lines]; """), said([True, True]), "Поиск не прячет полосу над таблицей"),

    ("find_and_the_drag", "", visit("""const grips = () => [v.doc.querySelectorAll("[data-engine-id-drag]").length, v.doc.querySelectorAll(".engine-ids-grip").length, v.doc.querySelectorAll('[draggable="true"]').length];
        const out = [grips()]; await v.seek("strata"); out.push(grips()); await v.seek(" "); return [...out, grips()]; """),
     said([[9, 9, 9], [0, 0, 0], [9, 9, 9]]), "Пока идёт поиск, строки не перетаскивают: видны не все. Пробел — не поиск"),

    # ── the drag
    ("drag_by_an_opened_row", "", visit("""await v.unfold("E7"); v.doc.placed = (el) => (el.getAttribute("data-t-id") === "E7" && el.classes.includes("engine-ids-row") ? { top: 100, height: 200 } : {});
        const dataTransfer = { setData() {} }, target = v.row("E33").hit(".engine-ids-line"), over = v.row("E7").hit('[data-t="engine-row-part"]');
        v.doc.fire("dragstart", { target, dataTransfer }); v.doc.fire("dragover", { target: over, clientY: 290, dataTransfer }); const at = (number) => v.row(number).classes.filter((one) => one.startsWith("is-drop-")), marked = [at("E7")];
        v.doc.fire("dragover", { target: over, clientY: 150, dataTransfer }); marked.push(at("E7")); v.doc.fire("dragover", { target: v.row("E8").hit(".engine-ids-line"), clientY: 0, dataTransfer }); marked.push(at("E7"), at("E8")); v.doc.fire("dragover", { target: over, clientY: 290, dataTransfer }); marked.push(at("E8"));
        await v.again(); const wiped = v.row("E7").classes.includes("is-drop-after"); v.doc.fire("dragover", { target: over, clientY: 290, dataTransfer }); const back = v.row("E7").classes.includes("is-drop-after");
        v.doc.fire("drop", { target: over, clientY: 290, dataTransfer }); await settle(); return [marked, wiped, back, v.calls, v.numbers, v.opened, v.row("E7").classes.includes("is-drop-after")]; """),
     said([[["is-drop-after"], ["is-drop-before"], [], ["is-drop-before"], []], False, True, [["engine-ids/order", {"order": ["E21", "E7", "E33", *NUMBERS[3:]]}]], ["E21", "E7", "E33", *NUMBERS[3:]], ["E7"], False]),
     "Строку тянут над раскрытой: место считают по всей её высоте, черта одна. После перечитывания черта возвращается. Бросили — порядок записан, строка осталась раскрытой"),

    ("drag_refused", "", visit("""const words = () => { const el = v.doc.querySelector('[data-t="engine-ids-refusal"]'); return el && seen(el); }, drag = async () => { const dataTransfer = { setData() {} };
        v.doc.fire("dragstart", { target: v.row("E33").hit(".engine-ids-line"), dataTransfer }); v.doc.fire("drop", { target: v.row("E21").hit(".engine-ids-line"), clientY: 0, dataTransfer }); await settle(); };
        v.caravan.refuse["/api/engine-ids/order"] = { error: "engine ids changed: reload before saving their order" }; v.caravan.engines.poly.versions[0].ids = []; await drag(); const out = [words(), v.numbers];
        delete v.caravan.refuse["/api/engine-ids/order"]; await drag(); return [...out, words(), v.numbers.slice(0, 2)]; """),
     said(["Айдишники изменились. Прочитайте страницу заново.", [one for one in NUMBERS if one != "E28"], None, ["E33", "E21"]]), "Порядок не записан: таблица говорит почему, под отказом — список как он есть сейчас. Следующая запись прошла — отказа нет"),

    ("drag_before_the_last_one_is_written", "", visit("""const dataTransfer = { setData() {} }, drag = (number, over) => { v.doc.fire("dragstart", { target: v.row(number).hit(".engine-ids-line"), dataTransfer }); v.doc.fire("drop", { target: v.row(over).hit(".engine-ids-line"), clientY: 0, dataTransfer }); };
        const rest = v.hold("engine-ids/order", v.page.ids); drag("E33", "E21"); drag("E8", "E21"); drag("E28", "E7"); await rest(); return [v.calls.map(([path, { order }]) => [path, order.slice(0, 5)]), v.numbers.slice(0, 5)]; """),
     said([[["engine-ids/order", one] for one in (["E33", "E21", "E7", "E32", "E8"], ["E33", "E8", "E21", "E7", "E32"], ["E33", "E8", "E21", "E28", "E7"])], ["E33", "E8", "E21", "E28", "E7"]]),
     "Три строки перетащили подряд, пока первая ещё пишется: записаны все три, каждая — поверх порядка, что вышел до неё"),

    ("drag_refused_before_the_next_one", "", visit("""const { ids } = v.page, { call } = ids, error = "engine ids changed: reload before saving their order"; let refused = false;
        ids.call = async (path, o) => { if (refused || !path.endsWith("/order")) return call(path, o); refused = true; throw Object.assign(new Error(error), { status: 409, data: { error } }); }; void ids.move("E33", "E7"); void ids.move("E8", "E21"); await settle();
        return [seen(v.doc.hit('[data-t="engine-ids-refusal"]')), v.numbers.slice(0, 3)]; """),
     said(["Айдишники изменились. Прочитайте страницу заново.", ["E8", "E21", "E33"]]), "Из двух перестановок подряд первую Караван не принял: вторая записана, а слова о первой остались"),

    # ── who sees what, and a table that is not read
    ("table_for_an_admin", "", visit("""return [v.acts("E21"), v.acts("E28"), v.doc.hit('[data-t="engine-ids-new"]') && true]; """), said([["Имя…", "Переназначить…", "Удалить"]] * 2 + [True]),
     "Кнопки строки прежние. «Запуск…» ушла в раскрытую строку"),

    ("table_offers_in_the_row", "", visit("""v.caravan.engines.poly.versions[0].ids[0].offers = 2; v.caravan.engines.poly.versions[0].ids[0].launch.adapter.ready = false; await v.again(); return [v.acts("E28"), v.table[6][2]]; """),
     said([["Принять команды", "Имя…", "Переназначить…", "Удалить"], "v0.2.20 точная переходник не готов Агент предложил 2 команды"]), "«Переходник не готов» и «Принять команды» видны, не раскрывая строку"),

    ("table_whose_button", "", visit("""v.caravan.engines.poly.versions[0].ids[0].offers = 2; await v.again(); return v.row("E28").hit(".engine-ids-acts").querySelectorAll("button").map((b) => [b.getAttribute("aria-label"), b.getAttribute("dir")]); """),
     said([[f"{words} E28", "auto"] for words in ("Принять команды", "Имя…", "Переназначить…", "Удалить")]), "Кнопки разных строк одинаковы на вид: программа чтения с экрана называет их вместе с номером айдишника"),

    ("table_for_a_viewer", "", visit("""await v.unfold("E7"); return [v.opened, v.table.length, v.doc.hit(".engine-ids-table").querySelectorAll("button").length, v.doc.querySelectorAll('[data-engine-ids-act="new"], .engine-ids-grip, [draggable="true"]').length]; """,
                                    'engines: ROWS(), role: "viewer"'), said([["E7"], 9, 9, 0]), "Не администратор: строки раскрываются, и ни одной кнопки, кроме стрелок"),

    ("table_folds", "", visit("""await v.pressed('[data-t="engine-ids-fold"]'); const field = v.doc.querySelector("[data-engine-ids-find]"), out = [v.numbers, field, v.doc.activeElement.dataset.enginesFocus]; await v.pressed('[data-t="engine-ids-fold"]'); return [...out, v.numbers.length]; """),
     said([[], None, "engine-ids-fold", 9]), "Блок свёрнут: ни таблицы, ни поиска"),

    ("table_reading", "", """await (async () => { const v = new Visit(new MadeUpCaravan({ engines: ROWS() })), done = v.page.load(), first = v.note; await done; await settle(); return [first, v.note, v.numbers.length]; })()""",
     said([["reading", "Читаю айдишники движков…"], None, 9]), "Первая страница: пока читает, говорит, что читает"),

    ("table_under_the_incidents", "", """await (async () => { const caravan = new MadeUpCaravan({ engines: ROWS() }), doc = new Page('<div id="enginesIncidents"></div><div id="enginesIds"></div><div id="enginesEndings"></div>'); doc.defaultView = { location: { search: "" }, addEventListener() {} };
        const page = new EnginesPage(doc, caravan.call), { paint } = page, drawn = [], block = () => doc.querySelector('[data-t="engines-incidents"]'); page.paint = () => { paint.call(page); drawn.push([block() && seen(block()), doc.querySelectorAll('[data-t="engine-ids-row"]').length]); };
        const done = page.load(), first = [...drawn]; await done; await settle(); const stood = block(); await page.load(); return [first, new Set(drawn.map(([words]) => words)).size, drawn.at(-1)[1], block() === stood]; })()""",
     said([[["Инциденты весь караван — медленные или неудачные запросы через порты каравана за сутки Открыть", 0]], 1, 9, True]),
     "Блок «Инциденты» стоит над таблицей с первого рисования, вместо числа тире: таблица под мышью потом не прыгает. Новое чтение страницы его не перерисовывает"),

    ("table_unread", "", """await (async () => { const says = async (path) => { const v = await Visit.open({ engines: ROWS(), before: (c) => { c.refuse[path] = { error: "the store is locked", status: 500 }; } }); return [v.note, v.numbers.length, !!v.doc.querySelector('[data-t="engine-ids-new"]')]; };
        return [await says("/api/engine-ids"), await says("/api/engine-catalog"), await says("/api/state")]; })()""",
     said([[["failed", "Айдишники движков не прочитались. the store is locked"], 0, False]] * 3), "Айдишники, каталог или движки программы не прочитаны: вместо пустой таблицы — причина, новый айдишник не предложен"),

    ("table_catalog_is_no_list", "", """await (async () => { const v = new Visit(new MadeUpCaravan({ engines: ROWS() })), call = v.page.get; v.page.get = async (path, o) => (path === "/api/engine-catalog" ? { ok: true } : call(path, o)); await v.page.load(); await settle(); return v.note; })()""",
     said(["failed", "Айдишники движков не прочитались. Каталог движков не прочитан."]), "Ответ без списка движков — это непрочитанный каталог"),

    ("table_empty", "", visit("return [v.note, !!v.doc.querySelector('[data-t=\"engine-ids-new\"]'), v.doc.querySelector('[data-engine-ids-find]')]; ", "engines: {}"),
     said([["empty", "Айдишников пока нет."], True, None]), "Айдишников нет: так и сказано, искать негде"),

    ("table_unread_again", "", visit("""await v.unfold("E7"); v.caravan.refuse["/api/engine-ids"] = { error: "the proxy is away", status: 502 }; await v.again(); const out = [v.note, v.numbers.length, v.opened]; delete v.caravan.refuse["/api/engine-ids"]; await v.again(); return [...out, v.note]; """),
     said([["unread", "Айдишники движков не прочитались. the proxy is away"], 9, ["E7"], None]), "Прочитали один раз, а второй не вышло: прежние строки стоят, над ними причина. Прочитали снова — причина ушла"),

    # ── the note on an engine by its name
    ("tip_under_the_mouse", "", visit("""const out = [v.over(v.name("E21")), v.over(v.name("E21").hit(".engine-ids-mark")), v.over(v.name("E7"))[0], v.over(v.row("E7").hit(".engine-ids-acts")), v.over(v.name("E12"))];
        const el = v.doc.hit('[data-t="engine-tip"]'); return [...out, el.matches(":popover-open"), el.getAttribute("role"), v.doc.hit("#enginesIds").contains(el)]; """),
     said([BASALT, BASALT, "◌ Strata", None, ["◌ whisper.cpp", "не на связи"], True, "tooltip", False]),
     "Мышь на имени или значке: заметка целиком, по абзацам, вне таблицы. Мышь ушла — заметки нет. Своей заметки у движка нет — его слова о себе"),

    ("tip_none", "", visit("""return [v.over(v.name("E8")), v.over(v.row("E25").hit(".engine-ids-engine")), v.finger(v.name("E21")), v.tab(v.arrow("E8"))]; """), said([None] * 4),
     "Заметки нет — нет и подсказки. Под пальцем её тоже нет: заметка в раскрытой строке"),

    ("tip_by_the_keyboard", "", visit("""const arrow = v.arrow("E21"), is = () => arrow.getAttribute("aria-describedby"), out = [v.tab(arrow), is() === v.doc.hit('[data-t="engine-tip"]').id]; v.tab(v.arrow("E8")); out.push(v.tip, is());
        v.tab(arrow); v.tab(v.doc.hit("[data-engine-ids-find]")); out.push(v.tip, is());
        v.doc.keys = false; arrow.focus(); return [...out, v.tip]; """),
     said([BASALT, True, None, None, None, None, None]), "Клавиатура пришла на стрелку строки: заметка видна, и чтец экрана её называет. Ушла — нет. Стрелку нажали мышью — подсказки от клавиатуры нет"),

    ("tip_put_away", "", visit("""const esc = () => v.doc.fire("keydown", { key: "Escape" }), out = []; v.over(v.name("E21")); esc(); out.push(v.tip, v.over(v.name("E21").hit(".engine-ids-name")), v.over(v.row("E21")), v.over(v.name("E21")) !== null);
        v.doc.fire("pointerdown", { target: v.name("E21") }); await v.pressed('[data-t-id="E21"] .engine-ids-name'); out.push(v.tip, v.opened, v.over(v.name("E21"))); v.over(v.name("E7")); v.doc.fire("pointerout", { relatedTarget: null }); out.push(v.tip);
        v.over(v.name("E7")); v.doc.fire("scroll"); return [...out, v.tip]; """),
     said([None, None, None, True, None, ["E21"], None, None, None]), "Esc, нажатие, прокрутка и уход мыши из окна убирают подсказку. Она не возвращается, пока мышь не ушла с имени"),

    ("tip_at_the_edges", "", visit("""const at = {}; v.doc.placed = (el) => (el.getAttribute("data-t") === "engine-tip" ? at.tip : el.hasAttribute("data-engine-tip") ? at.name : {}); Object.assign(v.doc.documentElement, { clientWidth: 1000, clientHeight: 700 });
        const place = (name, tip) => { at.name = name; at.tip = tip; v.over(v.row("E21")); v.over(v.name("E21")); const { left, top } = v.doc.hit('[data-t="engine-tip"]').style; return [left, top]; };
        const box = (width, height) => ({ left: 0, right: width, top: 0, bottom: height });
        return [place({ left: 200, top: 100, bottom: 120 }, box(400, 200)), place({ left: 900, top: 100, bottom: 120 }, box(400, 200)), place({ left: 200, top: 600, bottom: 620 }, box(400, 200)), place({ left: 200, top: 300, bottom: 320 }, box(400, 600)), place({ left: 2, top: 100, bottom: 120 }, box(400, 200))]; """),
     said([["200px", "128px"], ["590px", "128px"], ["200px", "392px"], ["200px", "90px"], ["10px", "128px"]]), "У правого и нижнего края окна заметка видна целиком. Выше окна она не уходит"),

    ("tip_after_a_drawing", "", visit("""v.doc.placed = (el) => (el.hasAttribute("data-engine-tip") ? { left: 40, top: 100, bottom: at } : {}); let at = 120; const arrow = v.arrow("E21"); v.tab(arrow); const el = v.doc.hit('[data-t="engine-tip"]'), out = [el.style.top]; at = 220; await v.again();
        out.push(v.doc.hit('[data-t="engine-tip"]') === el, el.style.top, arrow.getAttribute("aria-describedby")); at = 320; v.doc.fire("scroll"); out.push(el.style.top); v.over(v.name("E7")); delete v.caravan.engines.strata; await v.again(); return [...out, v.tip]; """),
     said(["128px", True, "228px", "engine-tip", "328px", None]), "Страница прочитана или прокручена: подсказка от клавиатуры стоит у своего имени. Строки под мышью не стало — нет и подсказки"),
]


if __name__ == "__main__":
    sys.exit(run("test_js_engine_ids_table", ".probe_engine_ids_table.tmp.mjs", PREAMBLE, PINS))
