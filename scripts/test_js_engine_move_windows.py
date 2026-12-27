#!/usr/bin/env python3
"""Two windows of the strip over the engine IDs of /engines: «Перевести сборки…» and «Удалить старые версии…» (issue #760).

Each is opened from its line as a person does it, over a made-up caravan of a real one's shape (_js_engine_moves.mjs, the page by _js_engines_page.py). Pinned:
which versions can be chosen and why the others cannot, which builds are ticked and which a person looks at first, what the notes promise, what is written; which
old versions can be deleted, by each state of the note's table; and what a refusal, a second hand and the keyboard come to.

    python3 scripts/test_js_engine_move_windows.py

A script of procedures, not of objects: the pins are a table in _js_pins.py's form, and nothing here keeps a state.
"""

import json
import sys

from _js_engines_page import PREAMBLE
from _js_pins import run

TO_NEW = {"number": "E21", "rowId": "r-E21", "version": "0.10.0"}
BASALT_ROWS = [["+", "north-7b", "работает · 0.8.0"], ["+", "harbor-12b c331a", "работает · 0.8.0"], ["+", "harbor-12b c332a", "работает · 0.8.0"]]
FRESH = """(c) => { c.arrives("llama-server", "v1.1.2", ["E37", 78], 671088640); for (const name of ["gale-07", "gale-31"]) c.lost[name] = [{ alias: "cache-type", name: "Тип KV-кэша", value: "q8_0", known: false }]; }"""
NEXT_RUN = "v1.1.2 заработает со следующего запуска."
#: No build stands on the new version: it can grow old and free.
EMPTY_NEW = """(c) => { c.engines.basalt.builds = c.engines.basalt.builds.filter((build) => build.on !== "E21"); }"""
RUNS = "Basalt: старые версии сейчас удаляются. Дождитесь конца."
OFFERS_WAIT = "У айдишника E21 ждут команды от агента. Сначала примите или отклоните их."
NO_RETURN = "Вернуть сборки на эту версию будет нельзя. Поставить её снова может только агент."
NO_RETURNS = "Вернуть сборки на эти версии будет нельзя. Поставить их снова может только агент."


def said(value):
    return json.dumps(value, ensure_ascii=False)


def moving(engine="basalt", before="null", more=""):
    """The pin's setup: a visit with the window «Перевести сборки…» of `engine` open."""
    return f"""await (async () => {{ const v = await Visit.open({{ before: {before} }}); {more} await v.press("open", "{engine}"); """


def removing(engine="basalt", before="null", more=""):
    return f"""await (async () => {{ const v = await Visit.open({{ before: {before} }}); {more} await v.press("remove", "{engine}"); """


PINS = [
    # ── «Перевести сборки …»: what it opens with
    ("move_opens", "", moving() + "return [v.title, v.choices, seen(v.win.hit('.engine-move-to')), v.all, v.rows, v.notes, v.deed, v.win.querySelectorAll('[data-engine-ticks=\"find\"]').length]; })()",
     said(["Перевести сборки Basalt", ["> 0.10.0 · E21 · новая", "0.8.0 · E33", "0.6.0 · E22"], "На версию 0.10.0 · E21 · новая 0.8.0 · E33 0.6.0 · E22 стоит на alpha-pc", ["+", "Все сборки со старых версий", "3 из 3"], BASALT_ROWS,
           ["Настройки переедут все.", "Перезапустятся на 0.10.0 по очереди (3). Начатые ответы завершатся. Новые запросы подождут."], "Перевести 3 сборки", 0]),
     "Окно открыто на новой версии, все сборки старых версий отмечены; одно имя у двух сборок — рядом стоит, какая это; окно называет число перезапусков и объясняет ожидание"),

    ("move_of_a_silent_machine", "", moving(before="""(c) => { c.build("basalt", "north-7b").silent = "beta-pc"; const [, one, two] = c.engines.basalt.builds; Object.assign(two, { run: false, silent: "beta-pc" }); Object.assign(one, { run: false, fell: true }); }""")
     + "return [v.rows, v.win.querySelectorAll('.engine-ticks-side.is-lit').length, v.notes]; })()",
     said([[["+", "north-7b", "машина молчит · 0.8.0"], ["+", "harbor-12b c331a", "не запустилась · 0.8.0"], ["+", "harbor-12b c332a", "машина молчит · 0.8.0"]], 0,
           ["Настройки переедут все.", "Перезапустятся на 0.10.0 по очереди (1). Начатые ответы завершатся. Новые запросы подождут.",
            "Нет ответа: beta-pc. Когда ответ придёт, сборки, которые там ещё работают, перезапустятся на 0.10.0 (1)."]]),
     "Машина молчит: сборка не названа работающей, и перезапуск обещан, только когда машина ответит. Сборку, которая не запустилась, перевод запускает: она в числе перезапусков"),

    ("move_from_two_versions", "", moving("ik-llama-cpp") + "return [v.choices, v.rows, v.notes, v.deed]; })()",
     said([["> 23.12 · E35 · новая", "22.12 · E29", "t0002 · E30"], [["+", "quartz-9b", "t0002"], ["+", "quartz-20b", "22.12"]],
           ["Настройки переедут все. Доступных настроек станет 34, было 31 и 2.", "23.12 заработает со следующего запуска."], "Перевести 2 сборки"]),
     "Сборки с двух версий в одном списке, у каждой её версия; настроек станет больше — окно говорит сколько"),

    ("move_44_and_two_lose", "", moving("llama-server", FRESH) + """const seenNow = () => [seen(v.win.hit(".engine-ticks-cap")), v.rows.slice(0, 3), v.all, v.rows.length, v.notes, v.deed], out = [seenNow()];
        await v.tick("c036a"); return [...out, v.rows[0], v.all, v.notes, v.deed, v.win.querySelectorAll('[data-engine-ticks="find"]').length]; })()""",
     said([["Проверьте сами: 2", [["-", "gale-07", "v1.1.1", "у v1.1.2 нет команды для настройки «Тип KV-кэша»"], ["-", "gale-31", "v1.1.1", "у v1.1.2 нет команды для настройки «Тип KV-кэша»"], ["+", "gale-01", "v1.1.1"]],
            ["+", "Переедут без потерь", "42 из 42"], 44, ["У отмеченных сборок настройки переедут все.", NEXT_RUN], "Перевести 42 сборки"],
           ["+", "gale-07", "v1.1.1", "у v1.1.2 нет команды для настройки «Тип KV-кэша»"], ["+", "Переедут без потерь", "42 из 42"],
           ["! 1 отмеченная сборка потеряет названные настройки. «Вернуть» возвратит и их.", NEXT_RUN], "Перевести 43 сборки", 1]),
     "Кто теряет настройку, стоит отдельно, без галочки и с причиной; отметили — окно предупреждает. Больше девяти сборок — есть поиск"),

    ("move_reasons", "", """await (async () => { const v = await Visit.open({ before: (c) => { c.lost["north-7b"] = [{ alias: "a", name: "Ступень", value: "17", known: true }, { alias: "b", name: "Слои", value: "4", known: false }];
        c.same["harbor-12b"] = { cellId: "c210a", name: "ember-30b", stands: true }; c.refused["quartz-9b"] = { error: "no", key: "engineMoveOffersWait", params: { number: "E35" } }; c.same["quartz-20b"] = { cellId: "c300a", name: "", stands: false }; } });
        await v.press("open", "basalt"); const out = [v.rows, v.all, v.deed]; await v.tick("c331a"); await v.go(); out.push(v.calls.at(-1)[1].builds); await v.press("open", "ik-llama-cpp"); return [...out, v.rows, v.deed]; })()""",
     said([[["-", "north-7b", "работает · 0.8.0", "у 0.10.0 настройка «Ступень» не принимает значение «17»", "у 0.10.0 нет команды для настройки «Слои»"],
            ["-", "harbor-12b c331a", "работает · 0.8.0", "на 0.10.0 уже есть такая же сборка: ember-30b"], ["-", "harbor-12b c332a", "работает · 0.8.0", "на 0.10.0 уже есть такая же сборка: ember-30b"]], None, "Отметьте сборки (выкл)",
           [{"cellId": "c331a", "rowId": "r-E33", "lost": [], "woken": [], "same": "c210a"}],
           [["×", "quartz-9b", "t0002", "У айдишника E35 ждут команды от агента. Сначала примите или отклоните их."], ["-", "quartz-20b", "22.12", "после перевода станет такой же, как c300a"]], "Отметьте сборки (выкл)"]),
     "Причины, по которым сборку смотрит человек: значение не берут, команды нет, такая же уже есть, станет такой же, перевести нельзя. Что человек видел, уходит в запись"),

    # The setting has a command there, and the start line of the version writes no command: one reason, said once, whatever the setting is.
    ("move_to_a_line_that_takes_no_settings", "", moving("basalt", """(c) => { c.bareLines = ["E21"]; const lost = (name) => ({ alias: name, name, value: "17", known: false });
        c.lost["north-7b"] = [lost("Ступень"), lost("Слои")]; c.build("basalt", "c331a").name = "opal-3b"; c.lost["opal-3b"] = [lost("Слои")]; }""")
     + """const out = [v.rows, v.notes[0]]; await v.tick("c330a"); await v.choose("r-E22"); out.push(v.rows.map((row) => row.slice(3))); await v.choose("r-E21"); await v.go(); return [...out, v.calls.at(-1)[1].builds[0].lost]; })()""",
     said([[["-", "north-7b", "работает · 0.8.0", "строка запуска 0.10.0 не берёт настроек, сборка потеряет: Ступень и Слои"], ["-", "opal-3b", "работает · 0.8.0", "строка запуска 0.10.0 не берёт настроек, сборка потеряет: Слои"],
            ["+", "harbor-12b", "работает · 0.8.0"]], "У отмеченных сборок настройки переедут все.",
           [["у 0.6.0 нет команды для настройки «Ступень»", "у 0.6.0 нет команды для настройки «Слои»"], ["у 0.6.0 нет команды для настройки «Слои»"], [], [], []], ["Ступень", "Слои"]]),
     "У версии своя строка запуска, и настроек она не пишет: причина одна на сборку и названа по имени, все потери стоят в ней. negative: у версии с обычной строкой причина своя у каждой настройки"),

    ("move_says_what_begins_to_act", "", moving("basalt", """(c) => { c.woken["north-7b"] = [{ alias: "a", name: "Ступень", value: "17" }, { alias: "b", name: "Быстрый путь", value: false }]; }""")
     + """const out = [v.rows[0], v.win.querySelectorAll(".engine-ticks-why.is-soft").length, v.all, v.notes[1], v.deed]; await v.go(); return [...out, v.calls.at(-1)[1].builds[0]]; })()""",
     said([["+", "north-7b", "работает · 0.8.0", "на 0.10.0 начнёт действовать настройка «Ступень» со значением «17»", "на 0.10.0 начнёт действовать настройка «Быстрый путь» со значением «выкл»"], 2,
           ["+", "Все сборки со старых версий", "3 из 3"], "Сборки, в которых начнут действовать настройки (1).", "Перевести 3 сборки", {"cellId": "c330a", "rowId": "r-E33", "lost": [], "woken": ["a", "b"], "same": None}]),
     "Настройка молчала на старой версии и заработает на новой: окно называет её и значение. Терять нечего, поэтому галочка стоит и строка не жёлтая"),

    ("move_says_a_value_that_is_a_place", "", moving("basalt", """(c) => { const lost = (name, value) => ({ alias: name, name, value, known: true });
        c.lost["north-7b"] = [lost("Черновик", { place: "card", card: 1, value: "aux.gguf" }), lost("Эксперты", { place: "ram" }), lost("Слои экспертов", { place: "card", followLayers: true, value: "0" })]; }""") + """return v.rows[0].slice(3); })()""",
     said(["у 0.10.0 настройка «Черновик» не принимает значение «aux.gguf · GPU 1»", "у 0.10.0 настройка «Эксперты» не принимает значение «ОЗУ»", "у 0.10.0 настройка «Слои экспертов» не принимает значение «0»"]),
     "Значение части модели — файл и место: окно говорит их словами"),

    ("move_one_build", "", """await (async () => { const v = await Visit.open({ before: (c) => { c.engines.basalt.builds.splice(1, 2); } }); await v.press("open", "basalt"); return [v.all, v.rows, v.deed]; })()""",
     said([None, [["+", "north-7b", "работает · 0.8.0"]], "Перевести 1 сборку"]), "Одна сборка — строки «Все» нет"),

    ("move_grouped", "", """await (async () => { const v = await Visit.open({ before: (c) => { c.grouped = ["quartz-9b"]; } }); await v.press("open", "ik-llama-cpp"); const all = v.notes; await v.tick("c300a", false); return [all, v.notes]; })()""",
     said([["Настройки переедут все. Доступных настроек станет 34, было 31 и 2.", "23.12 заработает со следующего запуска.",
            "1 сборка группы «По запросу» займёт карту целиком при первом запуске на 23.12: память там ещё не измерена."], ["Настройки переедут все. Доступных настроек станет 34, было 31.", "23.12 заработает со следующего запуска."]]),
     "Сборка группы «По запросу»: одна фраза о первом запуске, пока сборка отмечена"),

    ("move_no_card", "", """await (async () => { const v = await Visit.open({ before: (c) => { c.grouped = ["quartz-9b"]; c.nowhere = ["quartz-20b"]; } }); await v.press("open", "ik-llama-cpp"); const out = [v.rows, v.all, v.notes, v.deed];
        await v.tick("c290a"); out.push(v.notes.at(-1), v.deed); await v.go(); return [...out, v.calls.at(-1)[1].builds.length, v.words("ik-llama-cpp")]; })()""",
     said([[["-", "quartz-20b", "22.12", "после перевода группа «По запросу» не поставит её ни на одну карту: её настройки ставят её на GPU 0, а не на GPU 1. Выберите в её настройках карту группы."], ["+", "quartz-9b", "t0002"]], None,
           ["У отмеченных сборок настройки переедут все.", "23.12 заработает со следующего запуска.", "1 сборка группы «По запросу» займёт карту целиком при первом запуске на 23.12: память там ещё не измерена."], "Перевести 1 сборку",
           "1 сборка группы «По запросу» займёт карту целиком при первом запуске на 23.12: память там ещё не измерена.", "Перевести 2 сборки", 2, "ik_llama.cpp: 2 сборки переведены на 23.12. Запустились: 0 из 2"]),
     "Сборку, которую группа после перевода не поставит ни на одну карту, окно называет среди «Проверьте сами»: без галочки и с причиной. Карту целиком она не займёт, и в той фразе её нет"),

    # ── the version it goes to
    ("move_choices", "", """await (async () => { const v = await Visit.open({ before: (c) => { const { versions } = c.engines.basalt, id = (number, more) => ({ number, rowId: `r-${number}`, commands: 6, name: null, offers: 0, refusal: null, ...more });
        versions.push({ version: "0.15.0", state: "installed", bytes: 0, ids: [id("E45")] }, { version: "0.14.0", state: "interrupted", bytes: 9, ids: [id("E44")] }, { version: "0.13.0", state: "installed", bytes: 9, ids: [id("E43", { refusal: "noAdapter" })] },
                      { version: "0.12.0", state: "installed", bytes: 9, ids: [id("E42", { refusal: "unreviewed" })] }); versions.find((one) => one.version === "0.10.0").ids.push(id("E41", { offers: 2 })); } });
        await v.press("open", "basalt"); return v.choices; })()""",
     said(["× 0.15.0 · E45 · нет на машине", "× 0.14.0 · E44 · папка не целая", "× 0.13.0 · E43 · нет переходника", "× 0.12.0 · E42 · переходник не проверен", "> 0.10.0 · E21 · новая", "× 0.10.0 · E41 · новая · ждут команды агента", "0.8.0 · E33", "0.6.0 · E22"]),
     "Версии, на которых сборка не запустится, видны, но выбрать их нельзя, и причина стоит рядом"),

    ("move_to_an_older_one", "", moving() + """const out = []; await v.choose("r-E22"); out.push(v.choices[2], v.all, v.rows.map((row) => row.slice(0, 2)), v.notes, v.deed); await v.tick("all"); out.push(v.all, v.deed); await v.go();
        return [...out, v.title, v.words("basalt")]; })()""",
     said(["> 0.6.0 · E22", ["-", "Все сборки движка", "0 из 5"], [["-", "north-7b"], ["-", "harbor-12b c331a"], ["-", "harbor-12b c332a"], ["-", "ember-30b"], ["-", "delta-4b"]], ["Настройки переедут все.", "0.6.0 заработает со следующего запуска."],
           "Отметьте сборки (выкл)", ["+", "Все сборки движка", "5 из 5"], "Перевести 5 сборок", None, "Basalt: 5 сборок переведены на 0.6.0. Запустились: 0 из 5"]),
     "Назад, на старую версию: видны все сборки движка, ни одна не отмечена"),

    ("move_to_another_id_of_the_version", "", moving("basalt", """(c) => { c.engines.basalt.versions[0].ids.push({ number: "E9", rowId: "r-E9", commands: 6, name: null, offers: 0, refusal: null }); }""") + """await v.choose("r-E9"); const out = [v.choices.slice(0, 2), v.rows.length]; await v.go();
        return [...out, v.calls.at(-1)[1].to]; })()""",
     said([["0.10.0 · E21 · новая", "> 0.10.0 · E9 · новая"], 3, {"number": "E9", "rowId": "r-E9", "version": "0.10.0"}]), "Два айдишника новой версии: выбирают любой, сборки другого айдишника той же версии в списке не стоят"),

    ("move_rest", "", """await (async () => { const v = await Visit.open({ before: """ + FRESH + """ }); await v.moved("llama-server"); await v.press("rest", "llama-server"); return [v.choices[0], v.rows, v.all, v.deed]; })()""",
     said(["> v1.1.2 · E37 · новая", [["-", "gale-07", "v1.1.1", "у v1.1.2 нет команды для настройки «Тип KV-кэша»"], ["-", "gale-31", "v1.1.1", "у v1.1.2 нет команды для настройки «Тип KV-кэша»"]], None, "Отметьте сборки (выкл)"]),
     "«Перевести остальные…» открывает то же окно с теми, кто остался"),

    ("move_rest_goes_where_the_others_went", "", """await (async () => { const v = await Visit.open(); await v.press("open", "basalt"); await v.choose("r-E22"); await v.tick("c330a"); await v.go(); const words = v.words("basalt");
        v.caravan.engines.basalt.versions.push({ version: "0.5.0", state: "installed", bytes: 9, ids: [{ number: "E50", rowId: "r-E50", commands: 6, name: null, offers: 0, refusal: null }] }); v.caravan.engines.basalt.builds.at(-1).on = "E50"; await v.again();
        await v.press("rest", "basalt"); const out = [words, v.words("basalt"), v.choices, v.rows]; await v.shut(); const { ids } = v.caravan.engines.basalt.versions.find((one) => one.version === "0.6.0"); ids[0].offers = 1; ids.push({ ...ids[0], number: "E23", rowId: "r-E23", offers: 0 }); await v.again();
        await v.press("rest", "basalt"); return [...out, v.choices.slice(2, 4)]; })()""",
     said(["Basalt: 1 сборка переведена на 0.6.0. Запустились: 0 из 1", "Basalt: 1 сборка переведена на 0.6.0. Запустились: 0 из 1. На 0.5.0 ещё 1", ["0.10.0 · E21 · новая", "0.8.0 · E33", "> 0.6.0 · E22", "0.5.0 · E50"], [["+", "delta-4b", "0.5.0"]], ["× 0.6.0 · E22 · ждут команды агента", "> 0.6.0 · E23"]]),
     "Остальных ведут туда же, куда увели первых, а не на новую версию. Тот айдишник сборок не берёт — ведут на другой той же версии"),

    ("move_rest_on_the_same_id", "", """await (async () => { const v = await Visit.open({ before: (c) => { c.engines.basalt.versions[0].ids.push({ number: "E9", rowId: "r-E9", commands: 6, name: null, offers: 0, refusal: null }); } }), to = () => v.calls.at(-1)[1].to.number, out = [];
        await v.press("open", "basalt"); await v.choose("r-E9"); await v.tick("all", false); await v.tick("c330a"); await v.go(); await v.press("rest", "basalt"); out.push(v.choices.slice(0, 2)); await v.tick("c332a", false); await v.go(); out.push(to(), v.words("basalt"));
        const { ids } = v.caravan.engines.basalt.versions[0]; ids[1].offers = 1; await v.again(); await v.press("rest", "basalt"); return [...out, v.choices.slice(0, 2)]; })()""",
     said([["0.10.0 · E21 · новая", "> 0.10.0 · E9 · новая"], "E9", "Basalt: 2 сборки переведены на 0.10.0. Запустились: 0 из 2. На 0.8.0 ещё 1", ["> 0.10.0 · E21 · новая", "× 0.10.0 · E9 · новая · ждут команды агента"]]),
     "«Перевести остальные…» открыто на том же айдишнике, на который переводили: итог остаётся одним. Этот айдишник сборок не берёт — предложен другой той же версии"),

    ("move_rest_with_commands_waiting", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt", null, ["north-7b"]); v.caravan.engines.basalt.versions[0].ids[0].offers = 2; await v.again(); const before = v.calls.length; await v.press("rest", "basalt");
        return [v.gone, v.refusal, v.choices, v.win.querySelectorAll("li").length, v.deed, v.calls.length - before]; })()""",
     said(["Перевести на 0.10.0 · E21 уже нельзя: ждут команды агента.", None, ["> 0.10.0 · E21 · новая · ждут команды агента", "0.8.0 · E33", "0.6.0 · E22"], 0, "Отметьте сборки (выкл)", 0]),
     "У новой версии ждут команды агента: окно «Перевести остальные…» говорит это само и Каравана не спрашивает"),

    ("move_ticks_of_the_hand_stay", "", moving("basalt", """(c) => { c.arrives("basalt", "0.9.0", ["E43"], 9); c.lost["harbor-12b"] = [{ alias: "a", name: "Ступень", value: "17", known: true }]; const all = c.preview.bind(c);
        c.preview = (body) => { const answer = all(body); if (body.to.version !== "0.10.0") for (const build of answer.builds) build.lost = []; return answer; }; }""") + """const out = [], look = () => out.push(v.rows.map(([box, name]) => box + name.split(" ").at(-1))), at = async (id) => { await v.choose(`r-${id}`); look(); };
        look(); await v.tick("c330a", false); await v.tick("c331a"); look(); await at("E43"); await at("E22"); await at("E21"); await v.choose("r-E43"); await v.tick("all", false); await v.tick("c330a"); await at("E21"); await at("E22"); await v.shut(); await v.press("open", "basalt"); look(); return out; })()""",
     said([["-c331a", "-c332a", "+north-7b"], ["+c331a", "-c332a", "-north-7b"], ["-north-7b", "+c331a", "+c332a"], ["-north-7b", "-c331a", "-c332a", "-ember-30b", "-delta-4b"], ["+c331a", "-c332a", "-north-7b"],
           ["-c331a", "-c332a", "+north-7b"], ["+north-7b", "-c331a", "-c332a", "-ember-30b", "-delta-4b"], ["-c331a", "-c332a", "+north-7b"]]),
     "Человек снял и поставил галочки, посмотрел другую версию и вернулся: галочки его. Снятая сборка не отмечена нигде. Поставленная — там, где он видел о сборке то же самое. Окно открыли заново — галочки снова ставит оно"),

    ("move_ticks_after_a_refusal_stay", "", moving() + """v.caravan.refuse["/api/engine-moves/move"] = { error: "x", key: "engineMoveChanged", params: { build: "north-7b" }, status: 409 }; v.caravan.woken["north-7b"] = [{ alias: "a", name: "Слои", value: "4" }]; await v.go(); const boxes = () => v.rows.map((row) => row[0]), out = [boxes()];
        await v.choose("r-E22"); out.push(boxes()); await v.choose("r-E21"); return [...out, boxes()]; })()""",
     said([["-", "+", "+"], ["-", "+", "+", "-", "-"], ["-", "+", "+"]]),
     "После отказа у изменившейся сборки галочки нет. Посмотрели другую версию и вернулись — нет и теперь: человек её ещё не отметил. Остальные, с которыми нажимали, отмечены на обеих"),

    # ── the version it goes to is gone while the window is open
    ("move_version_is_gone", "", moving() + """const { basalt } = v.caravan.engines, [newest] = basalt.versions, out = [], look = () => out.push([v.gone, v.choices, v.rows.length, v.deed]);
        newest.bytes = 0; await v.again(); look(); newest.bytes = 9; newest.state = "failed"; await v.again(); look(); newest.state = "installed"; const [id] = newest.ids; newest.ids = []; await v.again(); look();
        basalt.versions.push({ version: "0.11.0", state: "installed", bytes: 9, ids: [id] }); await v.again(); look(); basalt.versions.pop(); newest.ids = [id]; await v.again(); look(); newest.bytes = 0; await v.again(); await v.choose("r-E22"); await v.choose("r-E33"); look(); return out; })()""",
     said([["Перевести на 0.10.0 · E21 уже нельзя: нет на машине.", ["> 0.10.0 · E21 · нет на машине", "0.8.0 · E33 · новая", "0.6.0 · E22"], 3, "Перевести 3 сборки (выкл)"],
           ["Перевести на 0.10.0 · E21 уже нельзя: папка не целая.", ["> 0.10.0 · E21 · папка не целая", "0.8.0 · E33 · новая", "0.6.0 · E22"], 3, "Перевести 3 сборки (выкл)"],
           ["Перевести на 0.10.0 · E21 уже нельзя: айдишник изменился или удалён.", ["> 0.10.0 · E21 · айдишник изменился или удалён", "0.8.0 · E33 · новая", "0.6.0 · E22"], 3, "Перевести 3 сборки (выкл)"],
           ["Перевести на 0.10.0 · E21 уже нельзя: айдишник изменился или удалён.", ["> 0.10.0 · E21 · айдишник изменился или удалён", "0.11.0 · E21 · новая", "0.8.0 · E33", "0.6.0 · E22"], 3, "Перевести 3 сборки (выкл)"],
           [None, ["> 0.10.0 · E21 · новая", "0.8.0 · E33", "0.6.0 · E22"], 3, "Перевести 3 сборки"], [None, ["× 0.10.0 · E21 · нет на машине", "> 0.8.0 · E33 · новая", "0.6.0 · E22"], 2, "Отметьте сборки (выкл)"]]),
     "Пока окно открыто, новая версия пропала с машины, её папка сломалась, айдишник удалили или переназначили: окно говорит что, выбранной стоит она же, кнопка выключена. Вернулась — кнопка снова работает. Можно выбрать другую"),

    ("move_no_version_is_left", "", moving() + """const { versions } = v.caravan.engines.basalt; for (const one of versions) one.bytes = 0; await v.again(); const out = [v.title, v.gone, v.choices, v.deed]; await v.shut();
        const other = await Visit.open(); await other.press("open", "basalt"); for (const one of other.caravan.engines.basalt.versions) one.bytes = 0; other.caravan.refuse["/api/engine-moves/move"] = { error: "gone", key: "engineMoveTargetGone", params: { number: "E21", engine: "basalt", version: "0.10.0" }, status: 409 };
        await other.go(); return [...out, other.title, other.refusal, other.gone, other.deed, other.calls.filter(([path]) => path.endsWith("preview")).length]; })()""",
     said(["Перевести сборки Basalt", "Перевести на 0.10.0 · E21 уже нельзя: нет на машине.", ["> 0.10.0 · E21 · нет на машине", "× 0.8.0 · E33 · нет на машине", "× 0.6.0 · E22 · нет на машине"], "Перевести 3 сборки (выкл)",
           "Перевести сборки Basalt", "Айдишник E21 для Basalt 0.10.0 изменился или удалён. Караван ничего не записал.", "Перевести на 0.10.0 · E21 уже нельзя: нет на машине.", "Перевести 3 сборки (выкл)", 1]),
     "Ни одной версии, на которую можно перевести, не осталось: окно не закрывается, а говорит об этом, и после отказа на нажатие тоже. Лишнего вопроса Каравану нет"),

    # ── the write
    ("move_writes", "", moving() + "await v.tick('c330a', false); const out = [v.all, v.deed]; await v.go(); return [...out, v.title, v.calls, v.words('basalt'), v.at]; })()",
     said([["-", "Все сборки со старых версий", "2 из 3"], "Перевести 2 сборки", None, [["engine-moves/preview", {"engine": "basalt", "to": TO_NEW}],
           ["engine-moves/move", {"engine": "basalt", "to": TO_NEW, "newest": "0.10.0", "builds": [{"cellId": "c331a", "rowId": "r-E33", "lost": [], "woken": [], "same": None}, {"cellId": "c332a", "rowId": "r-E33", "lost": [], "woken": [], "same": None}]}]],
           "Basalt: 2 сборки переведены на 0.10.0. Запустились: 0 из 2. На 0.8.0 ещё 1", "engine-moves-line:basalt"]),
     "Одна запись на все отмеченные сборки, со строкой, на которой каждая стояла; окно закрыто, строка говорит итог, клавиатура на ней"),

    ("move_names_what_is_lost", "", moving("llama-server", FRESH) + "await v.tick('all', false); await v.tick('c036a'); await v.go(); return v.calls.at(-1)[1].builds; })()",
     said([{"cellId": "c036a", "rowId": "r-E3", "lost": ["cache-type"], "woken": [], "same": None}]), "Что сборка теряет, уходит в запись: Караван сверит, что человек видел то же"),

    ("move_all_box", "", moving() + "await v.tick('all', false); const out = [v.all, v.deed]; await v.tick('all'); return [...out, v.all, v.deed]; })()",
     said([["-", "Все сборки со старых версий", "0 из 3"], "Отметьте сборки (выкл)", ["+", "Все сборки со старых версий", "3 из 3"], "Перевести 3 сборки"]), "Галочка «Все» снимает и ставит все"),

    ("move_all_safe_box", "", moving("llama-server", FRESH) + "await v.tick('all', false); await v.tick('all'); return [v.all, v.rows.slice(0, 2).map((row) => row[0]), v.deed]; })()",
     said([["+", "Переедут без потерь", "42 из 42"], ["-", "-"], "Перевести 42 сборки"]), "Галочка «Переедут без потерь» не отмечает тех, кто что-то теряет"),

    # ── the search
    ("move_search", "", moving("llama-server", FRESH) + """const box = v.win.hit('[data-engine-ticks="find"]'), none = v.win.hit("[data-engine-ticks-none]"), list = v.win.hit("[data-engine-ticks-scroll]"), out = []; list.scrollTop = 900; v.find(" GALE-3 "); out.push(list.scrollTop, v.rows.map((row) => row[1]), v.all[2], box === v.win.hit('[data-engine-ticks="find"]'), none.hidden);
        await v.tick("c0329a", false); out.push(v.rows.length, v.win.hit('[data-engine-ticks="find"]').value, v.all[2], v.at); v.find("nobody"); out.push(v.rows.length, v.win.hit("[data-engine-ticks-none]").hidden, seen(v.win.hit("[data-engine-ticks-none]")));
        v.find("c0310"); out.push(v.rows.map((row) => row[1])); await v.tick("all", false); v.find(""); return [...out, v.rows.length, v.all[2], v.deed]; })()""",
     said([0, ["gale-31", "gale-30", "gale-32", "gale-33", "gale-34", "gale-35", "gale-36", "gale-37", "gale-38", "gale-39"], "42 из 42", True, True, 10, " GALE-3 ", "41 из 42", "c0329a", 0, False, "Ничего не найдено. Измените поиск.",
           ["gale-11"], 44, "0 из 42", "Отметьте сборки (выкл)"]),
     "Поиск прячет строки на месте и показывает найденное с начала, ищет по имени и по номеру сборки; галочка «Все» меняет всех, что бы поиск ни показывал"),

    ("move_search_caret", "", moving("llama-server", FRESH) + """v.find("gale"); v.doc.activeElement.setSelectionRange(2, 2); v.caravan.arrives("llama-server", "v1.1.3", ["E38", 78], 5); await v.again();
        const box = v.doc.activeElement; return [v.at, box.value, box.selectionStart, v.choices[0]]; })()""",
     said(["find", "gale", 2, "v1.1.3 · E38 · новая"]), "Окно перерисовалось, пока человек пишет в поиске: слова, клавиатура и место ввода на месте"),

    # ── somebody else, a refusal
    ("move_refused_and_read_again", "", moving() + """v.caravan.refuse["/api/engine-moves/move"] = { error: "north-7b changed", key: "engineMoveChanged", params: { build: "north-7b" }, status: 409 }; v.caravan.build("basalt", "north-7b").on = "E22"; await v.tick("c332a", false); await v.go();
        const out = [v.refusal, v.rows, v.deed, v.at]; delete v.caravan.refuse["/api/engine-moves/move"]; await v.go(); return [...out, v.title, v.calls.at(-1)[1].builds.map((b) => b.cellId)]; })()""",
     said(["Сборка north-7b изменилась, пока окно было открыто. Караван ничего не записал. Проверьте список и отметьте снова.", [["-", "north-7b", "работает · 0.6.0"], ["+", "harbor-12b c331a", "работает · 0.8.0"], ["-", "harbor-12b c332a", "работает · 0.8.0"]],
           "Перевести 1 сборку", "do", None, ["c331a"]]),
     "Кто-то переставил сборку, пока окно открыто: отказ в окне, список прочитан заново, галочки остались у тех, кто не изменился"),

    ("move_and_unread_settings", "", moving() + """v.caravan.refuse["/api/engine-moves/move"] = { error: "x", key: "settingsUnread", params: { file: "admin.json", why: "the file is empty" }, status: 409 }; v.caravan.engines = {}; await v.tick("c332a", false); await v.go();
        return [v.title, v.win && [v.refusal, v.rows.map(([box, name]) => [box, name]), v.deed]]; })()""",
     said(["Перевести сборки Basalt", ["Караван не прочёл файл настроек admin.json: the file is empty. Ничего не изменено. Исправьте файл и перезапустите Караван или загрузите настройки из файла на странице «Система».",
           [["+", "north-7b"], ["+", "harbor-12b c331a"], ["-", "harbor-12b c332a"]], "Перевести 2 сборки"]]),
     "Н103: Караван не прочёл свои настройки и движков не знает. Окно стоит, говорит почему и помнит галочки: по этому отказу список не читается заново, иначе окно закрылось бы молча"),

    ("move_refused_on_an_older_one", "", moving() + """await v.choose("r-E22"); await v.tick("c330a"); v.caravan.refuse["/api/engine-moves/move"] = { error: "x", key: "engineMoveChanged", params: { build: "north-7b" }, status: 409 }; await v.go(); return [v.refusal !== null, v.choices, v.rows[0], v.deed]; })()""",
     said([True, ["0.10.0 · E21 · новая", "0.8.0 · E33", "> 0.6.0 · E22"], ["+", "north-7b", "работает · 0.8.0"], "Перевести 1 сборку"]), "Отказ о сборке: версия, которую выбрал человек, на месте"),

    ("move_a_build_is_gone", "", moving() + """v.caravan.refuse["/api/engine-moves/move"] = { error: "c332a is not what it was", key: "engineMoveChanged", params: { build: "c332a" }, status: 409 }; const { basalt } = v.caravan.engines; basalt.builds = basalt.builds.filter((build) => build.cellId !== "c332a");
        await v.go(); return [v.refusal, v.rows.map((row) => row[1])]; })()""",
     said(["Сборка harbor-12b (c332a) изменилась, пока окно было открыто. Караван ничего не записал. Проверьте список и отметьте снова.", ["north-7b", "harbor-12b"]]),
     "Сборку удалили, пока окно открыто: Караван знает о ней только номер, окно называет её именем, которое человек видел"),

    ("move_shut_while_read_again", "", moving() + """v.caravan.refuse["/api/engine-moves/move"] = { error: "x", key: "engineMoveChanged", params: { build: "north-7b" }, status: 409 }; v.caravan.build("basalt", "north-7b").on = "E22"; const later = v.hold("engine-moves");
        await v.go(); const out = [v.refusal, v.deed]; v.win.hit("header [data-win-close]").focus(); await later(); return [...out, v.deed, v.at]; })()""",
     said(["Сборка north-7b изменилась, пока окно было открыто. Караван ничего не записал. Проверьте список и отметьте снова.", "Перевести 3 сборки (выкл)", "Перевести 2 сборки", "close"]),
     "Отказ виден сразу, а кнопка выключена, пока список читается заново: по прежнему списку второй раз не нажать. Человек ушёл тем временем на «✕» — клавиатура осталась там"),

    ("refused_and_the_page_under_it", "", """await (async () => { const at = async (press, path, build) => { const v = await Visit.open(); await v.press(press, "basalt"); v.caravan.refuse[path] = { error: "x", key: "engineMoveChanged", params: { build }, status: 409 };
            v.caravan.build("basalt", build).on = "E22"; await v.go(); const out = [v.words("basalt"), ...["E21", "E33", "E22"].map((number) => v.counts(number))]; await v.shut(); await v.press("open", "basalt"); return [...out, v.title]; };
        return [await at("open", "/api/engine-moves/move", "north-7b"), await at("remove", "/api/engine-moves/remove", "ember-30b")]; })()""",
     said([["Basalt: 3 сборки на версиях 0.8.0 и 0.6.0, а уже стоит 0.10.0", "2", "2", "1", "Перевести сборки Basalt"], ["Basalt: 4 сборки на версиях 0.8.0 и 0.6.0, а уже стоит 0.10.0", "1", "3", "1", "Перевести сборки Basalt"]]),
     "После отказа строка полосы и таблица под окном говорят о чужой правке то же, что окно; окно закрыли — первое же нажатие открывает его снова"),

    ("move_refused_and_another_by_now", "", """await (async () => { const at = async (change) => { const v = await Visit.open({ before: (c) => { c.grouped = ["quartz-20b"]; c.engines["ik-llama-cpp"].builds.push({ cellId: "c291a", name: "quartz-4b", on: "E29", run: false, began: null }); } });
            await v.press("open", "ik-llama-cpp"); const before = v.deed; v.caravan.refuse["/api/engine-moves/move"] = { error: "x", key: "engineMoveChanged", params: { build: "quartz-9b" }, status: 409 }; change(v.caravan); await v.go(); return [before, v.rows.map(([box, name]) => [box, name]), v.deed]; };
        return [await at((c) => { c.lost["quartz-9b"] = [{ alias: "a", name: "Слои", value: "4", known: false }]; c.same["quartz-20b"] = { cellId: "c300a", name: "", stands: true }; }),
                await at((c) => { c.woken["quartz-9b"] = [{ alias: "a", name: "Слои", value: "4" }]; }),
                await at((c) => { c.refused["quartz-9b"] = { error: "no", key: "engineMoveOffersWait", params: { number: "E35" } }; Object.assign(c, { grouped: [], nowhere: ["quartz-20b"] }); })]; })()""",
     said([["Перевести 3 сборки", [["-", "quartz-9b"], ["-", "quartz-20b"], ["+", "quartz-4b"]], "Перевести 1 сборку"], ["Перевести 3 сборки", [["-", "quartz-9b"], ["+", "quartz-20b"], ["+", "quartz-4b"]], "Перевести 2 сборки"],
           ["Перевести 3 сборки", [["×", "quartz-9b"], ["-", "quartz-20b"], ["+", "quartz-4b"]], "Перевести 1 сборку"]]),
     "Пока окно было открыто, сборка стала терять настройку, стала такой же, как другая, у неё заработает ещё одна настройка, её нельзя переводить или ей не нашлось карты в группе: после отказа каждая такая без галочки, человек этого не видел"),

    ("move_opened_anew", "", moving() + """v.caravan.refuse["/api/engine-moves/move"] = { error: "x", key: "engineRemovalRuns", params: { engine: "basalt" }, status: 409 }; await v.go(); const out = [v.refusal]; await v.shut(); await v.press("open", "basalt"); return [...out, v.refusal]; })()""",
     said(["Basalt: старые версии сейчас удаляются. Дождитесь конца.", None]), "Окно закрыли и открыли снова: прошлого отказа в нём нет"),

    ("move_target_is_gone", "", moving() + """v.caravan.refuse["/api/engine-moves/move"] = { error: "gone", key: "engineMoveTargetGone", params: { number: "E21", engine: "basalt", version: "0.10.0" }, status: 409 };
        v.caravan.engines.basalt.builds = v.caravan.engines.basalt.builds.filter((b) => b.on !== "E21"); v.caravan.engines.basalt.versions.find((one) => one.version === "0.10.0").ids = []; await v.go(); return [v.refusal, v.gone, v.choices, v.rows, v.deed]; })()""",
     said(["Айдишник E21 для Basalt 0.10.0 изменился или удалён. Караван ничего не записал.", "Перевести на 0.10.0 · E21 уже нельзя: айдишник изменился или удалён.",
           ["> 0.10.0 · E21 · айдишник изменился или удалён", "0.8.0 · E33 · новая", "0.6.0 · E22"], BASALT_ROWS, "Перевести 3 сборки (выкл)"]),
     "Айдишник, на который переводили, удалили: отказ, выбранной стоит та же версия, и кнопка выключена. Другую версию выбирает человек, а не окно"),

    ("move_to_an_older_one_that_is_gone", "", moving() + """const { basalt } = v.caravan.engines, out = [], look = () => out.push(v.choices, v.rows.map(([box, name]) => box + name.split(" ").at(-1)), v.deed);
        await v.choose("r-E22"); for (const cell of ["c330a", "c331a", "c210a", "c211a"]) await v.tick(cell); const old = basalt.versions.find((one) => one.version === "0.6.0"); basalt.versions.push({ version: "0.7.0", state: "installed", bytes: 9, ids: old.ids }); old.ids = [];
        v.caravan.build("basalt", "ember-30b").on = "E33"; v.caravan.refuse["/api/engine-moves/move"] = { error: "gone", key: "engineMoveTargetGone", params: { number: "E22", engine: "basalt", version: "0.6.0" }, status: 409 };
        await v.go(); out.push(v.refusal, v.gone); look(); const sent = v.calls.length; out.push(await v.go().then(() => "written", (shut) => shut.message), v.calls.length - sent); v.caravan.refuse = {}; await v.choose("r-E21"); look(); await v.choose("r-E22"); look(); await v.go(); const { to, builds = [] } = v.calls.at(-1)[1];
        return [...out, to, builds.map((one) => one.cellId), v.words("basalt")]; })()""",
     said(["Айдишник E22 для Basalt 0.6.0 изменился или удалён. Караван ничего не записал.", "Перевести на 0.6.0 · E22 уже нельзя: айдишник изменился или удалён.",
           ["> 0.6.0 · E22 · айдишник изменился или удалён", "0.10.0 · E21 · новая", "0.8.0 · E33", "0.7.0 · E22"], ["+north-7b", "+c331a", "-c332a", "+ember-30b", "+delta-4b"], "Перевести 4 сборки (выкл)", "the main button is shut", 0,
           ["> 0.10.0 · E21 · новая", "0.8.0 · E33", "0.7.0 · E22"], ["+north-7b", "+c331a", "-c332a", "+ember-30b"], "Перевести 3 сборки",
           ["0.10.0 · E21 · новая", "0.8.0 · E33", "> 0.7.0 · E22"], ["+north-7b", "+c331a", "-c332a", "-ember-30b", "+delta-4b"], "Перевести 3 сборки", {"number": "E22", "rowId": "r-E22", "version": "0.7.0"}, ["c330a", "c331a", "c211a"],
           "Basalt: 3 сборки переведены на 0.7.0. Запустились: 0 из 3"]),
     "Человек выбрал старую версию, её айдишник тем временем переставили: после отказа в списке та же версия, кнопка выключена, второе нажатие ничего не шлёт. Выбрал другую — кнопка включена, галочки его: сама после отказа не отмечается ни одна, и на новой версии тоже"),

    ("move_none_joins_after_a_refusal", "", moving("basalt", """(c) => { c.build("basalt", "north-7b").on = "E22"; }""") + """const { basalt } = v.caravan.engines, boxes = () => v.rows.map(([box, name]) => box + name.split(" ").at(-1)), out = [];
        await v.choose("r-E33"); out.push(boxes()); const mid = basalt.versions.find((one) => one.version === "0.8.0"); basalt.versions.push({ version: "0.7.0", state: "installed", bytes: 9, ids: mid.ids }); mid.ids = [];
        v.caravan.refuse["/api/engine-moves/move"] = { error: "gone", key: "engineMoveTargetGone", params: { number: "E33", engine: "basalt", version: "0.8.0" }, status: 409 }; await v.go(); await v.choose("r-E21"); out.push(boxes(), v.deed);
        await v.shut(); await v.press("open", "basalt"); return [...out, boxes()]; })()""",
     said([["+north-7b"], ["+north-7b", "-c331a", "-c332a"], "Перевести 1 сборку", ["+north-7b", "+c331a", "+c332a"]]),
     "Нажали с одной сборкой и получили отказ. На другой версии в списке есть и те, которых при нажатии не было: окно их не отмечает. Открыли заново — отмечает снова само"),

    ("move_rest_refused_where_commands_wait", "", """await (async () => { const v = await Visit.open({ before: (c) => { c.engines.basalt.versions[0].ids.push({ number: "E9", rowId: "r-E9", commands: 6, name: null, offers: 0, refusal: null }); } });
        await v.press("open", "basalt"); await v.choose("r-E9"); await v.tick("all", false); await v.tick("c330a"); await v.go(); await v.press("rest", "basalt"); v.caravan.engines.basalt.versions[0].ids[1].offers = 1;
        v.caravan.refuse["/api/engine-moves/move"] = { error: "x", key: "engineMoveOffersWait", params: { number: "E9" }, status: 409 }; await v.go(); return [v.refusal, v.gone, v.choices.slice(0, 2), v.deed]; })()""",
     said([OFFERS_WAIT.replace("E21", "E9"), "Перевести на 0.10.0 · E9 уже нельзя: ждут команды агента.", ["0.10.0 · E21 · новая", "> 0.10.0 · E9 · новая · ждут команды агента"], "Перевести 2 сборки (выкл)"]),
     "«Перевести остальные…»: пока окно открыто, агент предложил команды. После отказа выбранным стоит тот же айдишник, хотя у версии есть другой, и кнопка выключена"),

    ("move_refused_and_the_engine_is_gone", "", moving() + """delete v.caravan.engines.basalt; v.caravan.refuse["/api/engine-moves/move"] = { error: "gone", key: "engineMoveTargetGone", params: { number: "E21", engine: "basalt", version: "0.10.0" }, status: 409 };
        await v.go(); return [v.title, v.lines.length, v.calls.filter(([path]) => path.endsWith("preview")).length]; })()""",
     said([None, 2, 1]), "Движка больше нет, и нажатие получило отказ: окно закрывается и ни о чём больше не спрашивает"),

    ("move_nothing_left", "", moving() + """for (const b of v.caravan.engines.basalt.builds) b.on = "E21"; await v.choose("r-E21"); return [seen(v.win.hit('[data-t="engine-move-says"]')), v.win.querySelectorAll("li").length, v.deed]; })()""",
     said(["Переводить нечего: все сборки движка уже на 0.10.0.", 0, "Отметьте сборки (выкл)"]), "Все сборки уже там: окно так и говорит"),

    ("move_preview_refused", "", moving("basalt", """(c) => { c.refuse["/api/engine-moves/preview"] = { error: "x", key: "engineMoveOffersWait", params: { number: "E21" } }; }""") + """const out = [v.refusal, v.win.querySelectorAll("li").length, v.deed]; delete v.caravan.refuse["/api/engine-moves/preview"];
        v.caravan.build("basalt", "north-7b").on = "E21"; await v.again(); out.push(v.refusal); await v.choose("r-E22"); await v.choose("r-E21"); return [...out, v.refusal, v.rows.length]; })()""",
     said([OFFERS_WAIT, 0, "Отметьте сборки (выкл)", OFFERS_WAIT, None, 2]), "Просмотр отказал: окно говорит почему, списка нет. Новое чтение отказ не снимает: без него окно было бы пустым; выбрали версию снова — отказ ушёл"),

    ("move_refused_and_no_preview", "", moving() + """v.caravan.refuse["/api/engine-moves/move"] = { error: "x", key: "engineMoveChanged", params: { build: "north-7b" }, status: 409 }; v.caravan.refuse["/api/engine-moves/preview"] = { error: "x", key: "engineMoveOffersWait", params: { number: "E21" } };
        await v.go(); const out = [v.refusal, v.win.querySelectorAll("li").length]; v.caravan.build("basalt", "north-7b").on = "E21"; await v.again(); return [...out, v.refusal]; })()""",
     said([OFFERS_WAIT, 0, OFFERS_WAIT]), "После отказа на запись отказал и просмотр: окно говорит о нём, и новое чтение этого не снимает"),

    ("move_a_late_preview", "", moving() + """const late = v.hold("engine-moves/preview"); await v.choose("r-E22"); const out = [v.deed, v.rows.length, v.win.querySelectorAll('[data-t-state="reading"]').length]; await v.choose("r-E21"); out.push(v.choices[0], v.rows, v.deed); await late(); return [...out, v.choices[0], v.rows, v.deed]; })()""",
     said(["Перевести 3 сборки (выкл)", 3, 0, "> 0.10.0 · E21 · новая", BASALT_ROWS, "Перевести 3 сборки", "> 0.10.0 · E21 · новая", BASALT_ROWS, "Перевести 3 сборки"]),
     "Пока читается другая версия, кнопка выключена; ответ, который пришёл позже следующего, список не меняет"),

    ("move_a_late_list_of_another_engine", "", """await (async () => { const v = await Visit.open(), out = [], look = () => [v.title, v.rows, v.notes, v.deed, v.refusal, v.win.querySelectorAll('[data-t-state="reading"]').length];
        await v.moved("basalt", null, ["north-7b"]); v.caravan.engines.basalt.versions[0].ids[0].offers = 2; await v.again(); for (const refused of [false, true]) { if (refused) v.caravan.refuse["/api/engine-moves/preview"] = { error: "Failed to fetch", status: 0 };
            const rest = v.hold("engine-moves/preview"); await v.press("open", "ik-llama-cpp"); await v.shut(); await v.press("rest", "basalt"); out.push(look()); await rest(); out.push(look()); await v.shut(); } return out; })()""",
     said([["Перевести сборки Basalt", [], [], "Отметьте сборки (выкл)", None, 0]] * 4),
     "#787: окно ik_llama.cpp закрыли, не дождавшись списка, и открыли «Перевести остальные…» Basalt, где ждут команды агента: чужие сборки, чужой отказ и чужое ожидание в нём не появляются"),

    ("move_first_reading", "", """await (async () => { const v = await Visit.open(), answers = v.hold("engine-moves/preview"); await v.press("open", "basalt"); const out = [seen(v.win.hit('[data-t="engine-move-says"]')), v.deed]; await answers(); return [...out, v.rows.length]; })()""",
     said(["Читаю, что переедет…", "Отметьте сборки (выкл)", 3]), "Окно открыто сразу, список приходит после"),

    ("no_answer_at_all", "", """await (async () => { const at = async (press, path, shut) => { const v = await Visit.open(); await v.press(press, "basalt"); v.caravan.refuse[path] = { error: "the caravan does not answer", status: 0 }; const reads = () => v.caravan.calls.filter(([, asked]) => asked === "/api/engine-ids").length, were = reads(), answers = v.hold(path.replace("/api/", ""));
            await v.go(); if (shut) await v.shut(); await answers(); return shut ? v.doc.querySelectorAll(".engine-moves-answer").map((p) => seen(p)) : [v.refusal, v.rows.length, v.deed, v.at, reads() - were]; };
        return [await at("open", "/api/engine-moves/move"), await at("remove", "/api/engine-moves/remove"), await at("open", "/api/engine-moves/move", true)]; })()""",
     said([["the caravan does not answer", 3, "Перевести 3 сборки", "do", 0], ["the caravan does not answer", 2, "Удалить 1 версию · 291 МиБ", "do", 0], ["the caravan does not answer"]]),
     "Караван не ответил: окно говорит об этом, список прежний, нажать можно снова; окно уже закрыли — говорит строка"),

    ("refused_till_the_end", "", """await (async () => { const at = async (press, path) => { const v = await Visit.open(); await v.press(press, "basalt"); v.caravan.remove({ engine: "basalt", versions: [{ version: "0.6.0" }] }); v.caravan.refuse[path] = { error: "x", key: "engineRemovalRuns", params: { engine: "basalt" }, status: 409 };
            await v.go(); const out = [v.refusal, v.deed]; await v.clock.tick(); out.push(v.refusal); v.caravan.removed("basalt"); await v.clock.tick(); return [...out, v.refusal, v.deed, v.rows.length]; };
        return [await at("open", "/api/engine-moves/move"), await at("remove", "/api/engine-moves/remove")]; })()""",
     said([[RUNS, "Перевести 3 сборки", RUNS, None, "Перевести 3 сборки", 3], [RUNS, "Удалить 1 версию · 291 МиБ (выкл)", RUNS, None, "Отметьте версии (выкл)", 1]]),
     "Отказ «дождитесь конца» стоит в открытом окне, пока удаление идёт, и уходит вместе с ним"),

    ("move_shut_while_it_goes", "", moving() + """v.caravan.refuse["/api/engine-moves/move"] = { error: "busy", key: "engineRemovalRuns", params: { engine: "basalt" }, status: 409 }; const answers = v.hold("engine-moves/move"); await v.go(); const out = [v.deed, v.at]; await v.shut(); await answers();
        return [...out, v.title, seen(v.line("basalt").hit(".engine-moves-answer")), v.words("basalt")]; })()""",
     said(["Перевести 3 сборки (выкл)", "body", None, "Basalt: старые версии сейчас удаляются. Дождитесь конца.", "Basalt: 3 сборки на 0.8.0, а уже стоит 0.10.0"]), "Окно закрыли, не дождавшись ответа: отказ говорит строка"),

    ("move_shut", "", moving() + """await v.shut(); const out = [v.title, v.at, v.calls.length]; await v.press("open", "basalt"); v.doc.press("dialog [data-win-close]"); await settle(); out.push(v.title, v.at); await v.press("open", "basalt"); v.doc.press('[data-engine-ticks="cancel"]'); await settle(); return [...out, v.title, v.calls.map(([path]) => path)]; })()""",
     said([None, "engine-moves-open:basalt", 1, None, "engine-moves-open:basalt", None, ["engine-moves/preview"] * 3]), "Escape, ✕ и «Отмена» закрывают окно без записи, клавиатура возвращается на кнопку строки"),

    ("move_engine_is_gone", "", moving() + "delete v.caravan.engines.basalt; await v.again(); return [v.title, v.lines.length]; })()", said([None, 2]), "Движка в Караване больше нет: окно закрывается"),

    ("move_pressed_as_its_engine_goes", "", moving() + "delete v.caravan.engines.basalt; await v.half(); await v.go(); return [v.title, v.calls.length]; })()", said([None, 1]),
     "Движка уже нет, окно ещё стоит: нажатие закрывает его и ничего не пишет"),

    # ── «Удалить старые версии …»: every state of the table
    ("remove_opens", "", removing() + "return [v.title, v.win.className.includes('is-danger'), v.rows, v.notes, v.deed]; })()",
     said(["Удалить старые версии Basalt", True, [["×", "0.8.0 E33", "347 МиБ", "на ней 3 сборки, сначала переведите их"], ["+", "0.6.0 E22", "291 МиБ"]],
           ["С alpha-pc уйдёт папка версии 0.6.0.", "Из Каравана уйдёт айдишник E22 с его командами.", NO_RETURN], "Удалить 1 версию · 291 МиБ"]),
     "До перевода: версию со сборками отметить нельзя, свободная отмечена; окно называет, что уйдёт и чего не вернуть"),

    ("restart_a_run_left_behind", "", removing(more="""await v.moved("basalt");""") + """
        const buttons = v.win.querySelectorAll('[data-t="engine-restart"]'), first = buttons[0];
        v.caravan.move = () => {};
        v.doc.fire("click", { target: first }); await settle();
        return [buttons.length, seen(first), v.calls.at(-1)]; })()""",
     said([3, "Перезапустить на 0.10.0", ["engine-moves/move", {"engine": "basalt", "restart": "c330a", "to": TO_NEW}]]),
     "У прежнего процесса кнопка называет сохранённую версию и просит перезапустить одну сборку"),

    ("silent_restart_button", "", removing(more="""await v.moved("basalt");""") + """
        const ages=v.page.moves.of("basalt");
        ages.restarts=[{cellId:"c330a",phase:"queued",silent:true,to:ages.last.to}]; v.page.moves.paint();
        return [...v.win.querySelectorAll('[data-t="engine-restart"]')].map(b=>!!b.disabled); })()""",
     said([True,False,False]), "Молчащая машина не выключает кнопки перезапуска других сборок"),

    ("live_restart_first", "", """await (async () => {
        const v=await Visit.open(); await v.moved("basalt"); const a=v.page.moves.of("basalt");
        const sleeping={cellId:"c330a",name:"quiet",phase:"queued",silent:true,to:a.last.to};
        const waiting={cellId:"c331a",name:"waiting",phase:"queued",to:a.last.to};
        const running={cellId:"c332a",name:"working",phase:"draining",to:a.last.to};
        a.restarts=[sleeping,waiting,running]; v.page.moves.paint();
        const first=v.words("basalt").includes("working");
        a.restarts=[sleeping,waiting]; const second=a.restarting.name;
        a.restarts=[sleeping]; return [first,second,a.restarting.name]; })()""",
     said([True,"waiting","quiet"]), "Полоса показывает текущую сборку и только потом молчащую машину"),

    ("restart_time", "", moving(before="""(c) => { const preview = c.preview.bind(c); c.preview = (args) => {
        const plan = preview(args); plan.builds[0].healthSeconds = 16.7; return plan; }; }""")
     + """return v.rows.flat().filter((line) => line.includes("загружалась")); })()""",
     said(["north-7b загружалась около 17 с."]), "Срок загрузки есть только у сборки с замером"),

    ("restart_and_two_failures", "", """await (async () => {
        const results = [];
        for (const act of ["undoRestart", "undoFailed"]) {
          const v = await Visit.open(); await v.moved("basalt"); const a = v.page.moves.of("basalt");
          a.restarts = a.last.builds.slice(0,3).map((b,i) => ({...b, to:a.last.to, phase:i ? "failed" : "draining", why:i ? {error:"exit "+i} : null}));
          v.page.moves.paint();
          const text=v.words("basalt"), tip=v.line("basalt").hit(".engine-moves-words").getAttribute("title") || "";
          results.push([text.includes("north-7b дописывает"),text.includes("Не запустились"),text.includes("c331a"),text.includes("c332a"),tip.includes("exit 1"),tip.includes("exit 2")]);
          if (v.line("basalt").querySelector('[data-engine-moves-act="'+act+'"]')) await v.press(act,"basalt");
          results.push(v.calls.at(-1)?.[1].cells || []);
        }
        return results; })()""", said([[True]*6, ["c330a"], [True]*6, ["c331a","c332a"]]),
     "У идущей работы и двух отказов свои кнопки возврата и причины"),

    ("restart_stayed_together", "", """await (async () => {
        const v = await Visit.open(); await v.moved("basalt"); const a = v.page.moves.of("basalt");
        a.restarts = a.last.builds.slice(0,3).map((b,i) => ({...b, to:a.last.to, phase:i ? "stayed" : "failed",
          why:i ? {error:"x",key:"engineRestartSpared",params:{name:"north-7b",version:"0.10.0"}} : {error:"exit 1"}}));
        for (const b of a.last.builds) b.state="failed";
        for (const engine of v.page.moves.engines) if (engine!==a) engine.last=null;
        v.page.moves.paint(); v.page.moves.wait();
        const text=v.words("basalt"), tip=v.line("basalt").hit(".engine-moves-words").getAttribute("title") || "";
        const result=[text.includes("Не запустилась"),text.includes("Остались на прежней версии"),text.includes("c331a"),text.includes("c332a"),tip.includes("не запустилась на"),v.clock.next?.ms];
        if (v.line("basalt").querySelector('[data-engine-moves-act="undoFailed"]')) await v.press("undoFailed","basalt");
        return [...result,v.calls.at(-1)?.[1].cells || []]; })()""", said([True,True,True,True,True,15000,["c330a"]]),
     "Отказ и оставшиеся сборки названы, возврат только упавшей и опрос до ручного исправления"),

    ("restart_newer_version", "", """await (async () => {
        const result=[];
        for (const phase of ["failed","draining"]) {
          const v=await Visit.open(); await v.moved("basalt"); v.caravan.arrives("basalt","0.12.0",["E40"],371872202); await v.again();
          const a=v.page.moves.of("basalt");
          a.restarts=[{...a.last.builds[0],to:a.last.to,phase,why:phase==="failed"?{error:"exit 1"}:null}];
          v.page.moves.paint();
          const act=phase==="failed"?"undoFailed":"undoRestart";
          result.push([a.newest.version,!!a.moved,v.says("basalt")[1].includes("Вернуть её на 0.8.0")]);
          if (v.line("basalt").querySelector('[data-engine-moves-act="'+act+'"]')) await v.press(act,"basalt");
          result.push(v.calls.at(-1)?.[1].cells || []);
        }
        return result; })()""", said([["0.12.0",False,True],["c330a"]]*2),
     "После появления 0.12.0 прежний перевод на 0.10.0 можно вернуть и после отказа, и во время ожидания ответа"),

    ("restart_of_a_silent_machine", "", """await (async () => {
        const v = await Visit.open(); await v.moved("basalt"); const ages = v.page.moves.of("basalt"), out = [];
        for (const silent of [false, true]) out.push(["queued", "draining", "stopping", "starting", "loading"].filter((phase) => {
          ages.restarts = [{ ...ages.last.builds[0], to: ages.last.to, phase, silent }]; v.page.moves.paint();
          return v.line("basalt").querySelector('[data-engine-moves-act="undoRestart"]'); }));
        out.push(v.says("basalt").slice(0, 2)); await v.press("undoRestart", "basalt"); return [...out, v.calls.at(-1)[0], v.calls.at(-1)[1].cells]; })()""",
     said([["queued", "draining"], ["queued", "draining", "stopping", "starting", "loading"],
           ["Basalt · Машина не отвечает. Перезапуск north-7b на 0.10.0 продолжится, когда она ответит", ["Вернуть её на 0.8.0", "Удалить старые версии…"]], "engine-moves/back", ["c330a"]]),
     "Машина замолчала посреди перезапуска: вернуть сборку можно на любом его шаге. Пока машина отвечает, начатую остановку доводят до конца"),

    ("restart_of_two_alike", "", """await (async () => {
        const v = await Visit.open(); await v.moved("basalt"); const ages = v.page.moves.of("basalt");
        return ["harbor-12b", "harbor-12b (c331a)"].map((name) => { ages.restarts = [{ cellId: "c331a", name, to: ages.last.to, phase: "loading" }]; v.page.moves.paint(); return v.words("basalt"); }); })()""",
     said(["Basalt · Перезапускаем harbor-12b (c331a) на 0.10.0"] * 2),
     "Две сборки с одним именем: строка называет ячейку один раз — и когда Караван сказал одно имя, и когда сказал имя с ячейкой"),

    ("restart_progress", "", """await (async () => {
        const v = await Visit.open(); await v.moved("basalt");
        const ages = v.page.moves.of("basalt"), job = { cellId:"c330a",name:"north-7b",to:ages.last.to,phase:"draining" };
        ages.restarts = [job]; v.page.moves.paint();
        const draining = v.words("basalt"); job.phase="failed";job.why={error:"missing", key:"engineRestartFile", params:{file:"a.gguf"}}; v.page.moves.paint();
        return [draining,v.words("basalt")]; })()""",
     said(["Basalt · north-7b дописывает ответы перед перезапуском на 0.10.0", "Basalt · north-7b не запустилась на 0.10.0. Причина — Файл a.gguf не найден."]),
     "Полоса называет сборку и причину неудачи"),

    ("remove_still_runs", "", removing(more="""await v.moved("basalt");""") + "return [v.rows, v.deed]; })()",
     said([[["×", "0.8.0 E33", "347 МиБ", "на ней ещё работают north-7b, harbor-12b (c331a) и harbor-12b (c332a)"], ["+", "0.6.0 E22", "291 МиБ"]], "Удалить 1 версию · 291 МиБ"]), "Процессы ещё работают из папки версии: отметить нельзя, названы все"),

    ("remove_after_all_started", "", removing(more="""await v.moved("basalt"); v.caravan.start("basalt"); await v.again();""") + "const out = [v.rows, v.notes, v.deed]; await v.tick('0.6.0', false); out.push(v.notes, v.deed); await v.go(); return [...out, v.title, v.calls.at(-1), v.words('basalt'), v.at]; })()",
     said([[["+", "0.8.0 E33", "347 МиБ"], ["+", "0.6.0 E22", "291 МиБ"]], ["С alpha-pc уйдут папки версий 0.8.0 и 0.6.0.", "Из Каравана уйдут айдишники E33 и E22 с их командами.", NO_RETURNS], "Удалить 2 версии · 638 МиБ",
           ["С alpha-pc уйдёт папка версии 0.8.0.", "Из Каравана уйдёт айдишник E33 с его командами.", NO_RETURN], "Удалить 1 версию · 347 МиБ", None,
           ["engine-moves/remove", {"engine": "basalt", "versions": [{"version": "0.8.0", "rowIds": ["r-E33"]}]}], "Basalt: удаляю 0.8.0…", "engine-moves-line:basalt"]),
     "Все запустились на новой: отмечены обе. Удаляют без второго вопроса; окно закрыто, строка говорит, что идёт"),

    ("remove_dated_versions", "", removing("ik-llama-cpp", more="""await v.moved("ik-llama-cpp"); v.caravan.start("ik-llama-cpp"); await v.again();""") + "return [v.rows.map(([box, name]) => [box, name]), v.notes[0]]; })()",
     said([[["+", "2026-12-22-1a2b3c4 E29"], ["+", "t0002 E30"]], "С alpha-pc уйдут папки версий 22.12 и t0002."]), "Версию, названную днём, фраза под списком зовёт днём, как и полоса"),

    ("remove_not_proved_yet", "", removing(more="""for (const b of v.caravan.engines.basalt.builds) Object.assign(b, { run: false, began: null }); await v.moved("basalt");""") + "const out = [v.rows, v.deed]; await v.tick('0.8.0'); return [...out, v.rows[0][0], v.notes, v.deed]; })()",
     said([[["-", "0.8.0 E33", "347 МиБ", "3 сборки ушли с неё и ещё не запустились на 0.10.0"], ["+", "0.6.0 E22", "291 МиБ"]], "Удалить 1 версию · 291 МиБ", "+",
           ["С alpha-pc уйдут папки версий 0.8.0 и 0.6.0.", "Из Каравана уйдут айдишники E33 и E22 с их командами.", "! Если сборка не запустится на 0.10.0, вернуть её будет некуда."], "Удалить 2 версии · 638 МиБ"]),
     "Сборки ушли, но на новой ещё не запускались: галочки нет, поставить можно, и окно предупреждает"),

    ("remove_not_proved_and_a_newer_came", "", removing(more="""for (const b of v.caravan.engines.basalt.builds) Object.assign(b, { run: false, began: null }); await v.moved("basalt"); v.caravan.arrives("basalt", "0.11.0", ["E40"], 5); await v.again();""") + "return v.rows.map(([, name, , why]) => [name, why ?? null]); })()",
     said([["0.10.0 E21", "на ней 5 сборок, сначала переведите их"], ["0.8.0 E33", "3 сборки ушли с неё и ещё не запустились на 0.10.0"], ["0.6.0 E22", None]]),
     "Поставили версию ещё новее: сборки не запускались на той, куда их перевели, её строка и называет"),

    ("remove_after_a_fall_put_away", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.start("basalt", { fell: ["north-7b"] }); await v.again(); await v.press("close", "basalt"); await v.press("remove", "basalt");
        const out = [v.rows, v.deed]; await v.tick("0.8.0"); return [...out, v.notes.at(-1)]; })()""",
     said([[["-", "0.8.0 E33", "347 МиБ", "1 сборка ушла с неё и ещё не запустилась на 0.10.0"], ["+", "0.6.0 E22", "291 МиБ"]], "Удалить 1 версию · 291 МиБ", "! Если сборка не запустится на 0.10.0, вернуть её будет некуда."]),
     "Сборка упала на новой, строку об этом убрали «✕»: окно всё равно знает, что работала она только на 0.8.0"),

    ("remove_after_a_fall_and_a_newer_one", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.start("basalt", { fell: ["north-7b", "harbor-12b"] }); await v.again(); await v.press("close", "basalt"); v.caravan.arrives("basalt", "0.11.0", ["E40"], 5); await v.again();
        await v.press("remove", "basalt"); await v.tick("0.8.0"); const out = [v.rows[1], v.notes.at(-1)]; v.caravan.build("basalt", "c331a").on = "E40"; Object.assign(v.caravan.build("basalt", "ember-30b"), { began: "0.6.0", proved: "0.6.0" }); await v.again(); out.push(v.rows[1], v.notes.at(-1));
        await v.tick("0.8.0", false); await v.tick("0.6.0"); return [...out, v.rows[2], v.notes.at(-1)]; })()""",
     said([["+", "0.8.0 E33", "347 МиБ", "3 сборки ушли с неё и ещё не запустились на 0.10.0"], "! Если сборка не запустится на 0.10.0, вернуть её будет некуда.",
           ["+", "0.8.0 E33", "347 МиБ", "3 сборки ушли с неё и ещё не запустились на 0.11.0 и 0.10.0"], "! Если сборка не запустится на 0.11.0 и 0.10.0, вернуть её будет некуда.",
           ["+", "0.6.0 E22", "291 МиБ", "1 сборка ушла с неё и ещё не запустилась на 0.10.0"], "! Если сборка не запустится на 0.10.0, вернуть её будет некуда."]),
     "Сборки упали на 0.10.0 и стоят на ней, потом вышла 0.11.0: окно называет 0.10.0, пока на 0.11.0 их никто не перевёл. Стоят на разных версиях — названы обе, а под списком — только у отмеченной"),

    ("remove_left_by_a_build_that_stands_nowhere", "", removing(more="""await v.moved("basalt"); v.caravan.start("basalt"); Object.assign(v.caravan.build("basalt", "north-7b"), { on: "", run: false, proved: "0.8.0" }); await v.again();""") + "return v.rows[0]; })()",
     said(["-", "0.8.0 E33", "347 МиБ", "1 сборка ушла с неё и ещё не запустилась на 0.10.0"]), "Сборка не названа ни одной версией: окно говорит о той, куда переводили последней"),

    ("remove_after_a_fall_and_the_next_move", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.start("basalt", { fell: ["north-7b"] }); v.caravan.arrives("basalt", "0.12.0", ["E40"], 5); await v.again(); await v.moved("basalt"); await v.press("remove", "basalt"); return [v.rows, v.deed]; })()""",
     said([[["×", "0.10.0 E21", "355 МиБ", "на ней ещё работают harbor-12b (c331a) и harbor-12b (c332a)"], ["-", "0.8.0 E33", "347 МиБ", "1 сборка ушла с неё и ещё не запустилась на 0.12.0"], ["+", "0.6.0 E22", "291 МиБ"]], "Удалить 1 версию · 291 МиБ"]),
     "Сборка упала на 0.10.0, пришла 0.12.0, и перевели всех ещё раз: 0.8.0, где упавшая работала, не отмечена"),

    ("remove_strata", "", removing("strata") + "return [v.rows, v.notes, v.deed]; })()",
     said([[["+", "v0.2.28 E7", "1,8 ГиБ"], ["+", "v0.2.24 без айдишника", "840 МиБ"], ["+", "v0.2.19 E6", "—", "папки на alpha-pc нет, уйдёт только айдишник"]],
           ["С alpha-pc уйдут папки версий v0.2.28 и v0.2.24.", "Из Каравана уйдут айдишники E7 и E6 с их командами.", NO_RETURNS], "Удалить 3 версии · 2,6 ГиБ"]),
     "Папка без айдишника и айдишник без папки: обе отмечены, строка говорит, чего нет"),

    ("remove_takes_their_own_launch", "", removing("strata", """(c) => { const own = (name, adapter) => { c.engines.strata.versions.find((one) => one.version === name).ids[0].launch = { command: "{home}/run.sh", health: "/ready", adapter }; };
        own("v0.2.28", { current: 1, ready: true, files: [], revisions: [] }); own("v0.2.19", null); }""") + """const said = () => v.notes.slice(2, -1), out = [said()]; await v.tick("v0.2.28", false); out.push(said()); await v.tick("v0.2.28");
        v.caravan.engines.strata.versions.find((one) => one.version === "v0.2.19").ids[0].launch.adapter = { current: 1, ready: false, files: [], revisions: [] }; await v.again(); return [...out, said()]; })()""",
     said([["Вместе с айдишником E7 уйдут его строка запуска и переходник.", "Вместе с айдишником E6 уйдёт его строка запуска."], ["Вместе с айдишником E6 уйдёт его строка запуска."],
           ["Вместе с айдишниками E7 и E6 уйдут их строки запуска и переходники."]]),
     "Удаляют несколько версий: окно называет айдишники, с которыми уйдут строка запуска и переходник, — только отмеченные"),

    ("remove_named_and_not_whole", "", removing("strata", """(c) => { const at = (name) => c.engines.strata.versions.find((one) => one.version === name); at("v0.2.28").named = [{ number: null, builds: [{ cellId: "c310a", name: "dune-8b", hostId: "alpha", running: false }], places: [{ kind: "field", name: "COMMAND" }, { kind: "field", name: "WORKDIR" }] },
                                                                       { number: "E31", builds: [], places: [{ kind: "line", name: null }] }];
        at("v0.2.24").state = "interrupted"; at("v0.2.19").ids.push({ number: "E60", rowId: "r-E60", commands: 0, name: null, offers: 0, refusal: null }); }""") + "const out = [v.rows, v.deed]; await v.tick('v0.2.24'); return [...out, v.rows[1][0], v.deed]; })()",
     said([[["×", "v0.2.28 E7", "1,8 ГиБ", "её папку называют dune-8b (поле COMMAND и поле WORKDIR) и E31 (строка запуска): сначала уберите путь"], ["-", "v0.2.24 без айдишника", "840 МиБ", "папка не целая: установка прервана"],
            ["+", "v0.2.19 E6, E60", "—", "папки на alpha-pc нет, уйдут только айдишники"]], "Удалить 1 версию", "+", "Удалить 2 версии · 840 МиБ"]),
     "Папку называют путём — отметить нельзя, названы сборка и айдишник, и у каждого место пути; папка не целая — без галочки, но можно; у версии два айдишника — уйдут оба"),

    # What a build says in a field that its form has no input for: nobody finds the field there, so the window says it.
    ("remove_named_in_a_field_nobody_sees", "", removing("strata", """(c) => { c.engines.polystrata.registry = { start: { fields: ["CTX_SIZE"], extra: false } };
        const field = (name, kept = true) => ({ kind: "field", name, kept }), named = (name, engine, ...places) => ({ number: null, builds: [{ cellId: `c-${name}`, name, engine }], places });
        c.engines.strata.versions.find((one) => one.version === "v0.2.28").named = [named("gale", "llama-server", field("ENV"), field("EXTRA_ARGS")), named("dune", "polystrata", field("EXTRA_ARGS")),
          named("mesa", "polystrata", field("ENV"), { kind: "value", name: "Шаблон" }), named("opal", "llama-server", field("CHAT_TEMPLATE_FILE", false)), named("quartz", "custom", field("COMMAND"))]; }""") + "return v.rows[0][3]; })()",
     said("её папку называют gale (поле EXTRA_ARGS и поле ENV, которого нет в форме сборки), dune (поле EXTRA_ARGS, которого нет в форме сборки), mesa (поле ENV и настройка «Шаблон»), "
          "opal (поле CHAT_TEMPLATE_FILE, которого нет в форме сборки) и quartz (поле COMMAND): сначала уберите путь"),
     "Путь стоит в поле, которого форма сборки не показывает: у движка нет такого поля или сборка на настройках его не хранит. Окно так и говорит. negative: поле в форме есть — о нём ни слова больше"),

    ("remove_named_place_by_place", "", """await (async () => { const { EngineAges } = await j("engine-ages.js"), { EngineVersionNeed } = await j("engine-version-need.js"), place = (kind, name = null) => ({ kind, name }), said = [];
        const build = { cellId: "c310a", name: "<b>dune</b>", hostId: "alpha", running: false }, one = { version: "0.2.28", ids: [], folders: [{ hostId: "alpha", name: "alpha-pc", bytes: 1 }], builds: [], runs: [], left: [],
          named: [{ number: null, builds: [build], places: [place("value", "Шаблон чата"), place("field", "ENV")] }, { number: "E31", builds: [build], places: [place("line"), place("command", "Плагин")] }] };
        for (const code of ["ru", "ar"]) { await I.setLang(code); said.push(new EngineVersionNeed(new EngineAges({ engine: "strata", versions: [one], last: null })).state(one).why[0]); } await I.setLang("ru"); return said; })()""",
     said(["её папку называют <bdi>&lt;b&gt;dune&lt;/b&gt;</bdi> (настройка «<bdi>Шаблон чата</bdi>» и поле <bdi>ENV</bdi>) и <bdi>E31</bdi> (строка запуска и команда настройки «<bdi>Плагин</bdi>»): сначала уберите путь",
           "يذكر <bdi>&lt;b&gt;dune&lt;/b&gt;</bdi> (الإعداد «<bdi>Шаблон чата</bdi>» والحقل <bdi>ENV</bdi>) و<bdi>E31</bdi> (أمر التشغيل وأمر الإعداد «<bdi>Плагин</bdi>») مجلده: أزل المسار أولًا"]),
     "Путь стоит в значении настройки, в поле, в строке запуска и в команде настройки: каждое место названо своими словами, имена стоят отдельно и разметкой не становятся"),

    ("the_release_before", "", """await (async () => { const build = (cellId, name) => ({ cellId, name, hostId: "alpha", running: false }), v = await Visit.open({ before: (c) => {
          c.bareLines = ["E35"]; c.lost["quartz-9b"] = [{ alias: "a", name: "Слои", value: "4", known: false }];
          const preview = c.preview.bind(c); c.preview = (asked) => { const { takesSettings, ...said } = preview(asked); for (const one of said.builds) delete one.woken; return said; };
          c.engines.strata.versions.find((one) => one.version === "v0.2.28").named = [{ number: null, builds: [build("c310a", "dune-8b"), build("c311a", "gale-9b")] }, { number: "E31", builds: [] }]; } }), out = [v.lines.length];
        await v.press("open", "basalt"); out.push(v.rows, v.deed); await v.go(); out.push(v.calls.at(-1)[0]); await v.press("remove", "strata"); out.push(v.rows[0]);
        await v.shut(); await v.press("open", "ik-llama-cpp"); return [...out, v.rows[0]]; })()""",
     said([3, BASALT_ROWS, "Перевести 3 сборки", "engine-moves/move", ["×", "v0.2.28 E7", "1,8 ГиБ", "её папку называют dune-8b, gale-9b и E31: сначала уберите путь"],
           ["-", "quartz-9b", "t0002", "у 23.12 нет команды для настройки «Слои»"]]),
     "Караван вернули на прежний выпуск, а страница открыта: он не говорит ни о настройках, которые начнут действовать, ни о месте пути, ни о том, берёт ли строка запуска настройки. Полоса и окна работают, как на нём"),

    ("remove_opened_anew", "", removing("strata") + "await v.tick('v0.2.24', false); const out = [v.deed]; await v.shut(); await v.press('remove', 'strata'); return [...out, v.rows.map((row) => row[0]), v.deed]; })()",
     said(["Удалить 2 версии · 1,8 ГиБ", ["+", "+", "+"], "Удалить 3 версии · 2,6 ГиБ"]), "Галочку сняли, окно закрыли и открыли снова: оно решает само, как в первый раз"),

    ("remove_opened_anew_after_a_warning", "", removing(more="""for (const b of v.caravan.engines.basalt.builds) Object.assign(b, { run: false, began: null }); await v.moved("basalt");""") + "await v.tick('0.8.0'); const out = [v.rows[0][0]]; await v.shut(); await v.press('remove', 'basalt'); return [...out, v.rows[0][0], v.deed]; })()",
     said(["+", "-", "Удалить 1 версию · 291 МиБ"]), "Галочку под предупреждением поставили, окно закрыли и открыли снова: она не вернулась"),

    ("remove_opened_twice_over_one_reading", "", """await (async () => { const v = await Visit.open(), mesa = v.caravan.build("strata", "mesa-120b"); mesa.on = "E7"; await v.again(); const first = v.hold("engine-moves"); await v.press("remove", "strata"); await v.shut();
        const second = v.hold("engine-moves"); await v.press("remove", "strata"); await first(); const out = [v.rows.map((row) => row[0]), v.deed]; mesa.on = "E32"; await second(); return [...out, v.rows.map((row) => row[0]), v.deed]; })()""",
     said([["×", "+", "+"], "Удалить 2 версии · 840 МиБ (выкл)", ["+", "+", "+"], "Удалить 3 версии · 2,6 ГиБ"]),
     "Окно закрыли и открыли снова, пока шло первое чтение: конец первого не включает кнопку раньше второго и не мешает ему отметить то, что освободилось"),

    ("move_opened_twice_over_one_reading", "", moving() + """v.caravan.refuse["/api/engine-moves/move"] = { error: "x", key: "engineMoveChanged", params: { build: "c330a" }, status: 409 }; const first = v.hold("engine-moves"); await v.tick("c331a", false); await v.go(); await v.shut();
        const second = v.hold("engine-moves/preview"); await v.press("open", "basalt"); await first(); const out = [v.deed]; await second(); return [...out, v.rows.map((row) => row[0]), v.deed]; })()""",
     said(["Отметьте сборки (выкл)", ["+", "+", "+"], "Перевести 3 сборки"]), "Отказ перечитывался, окно закрыли и открыли снова: конец старого чтения не ставит в новое окно прежние галочки"),

    ("remove_from_two_machines", "", removing("basalt", """(c) => { c.engines.basalt.versions.find((one) => one.version === "0.6.0").beside = [{ hostId: "beta", name: "beta-pc", online: false, state: "installed", bytes: 304998969 }]; }""") + "return [v.rows[1], v.notes[0], v.deed]; })()",
     said([["+", "0.6.0 E22", "582 МиБ"], "С alpha-pc и beta-pc уйдёт папка версии 0.6.0.", "Удалить 1 версию · 582 МиБ"]), "Папка на двух машинах: окно называет обе и считает обе"),

    ("remove_none_ticked", "", removing() + "await v.tick('0.6.0', false); return [v.notes, v.deed]; })()", said([[], "Отметьте версии (выкл)"]), "Ничего не отмечено — удалять нечего"),

    ("remove_read_again_at_once", "", """await (async () => { const v = await Visit.open(), answers = v.hold("engine-moves"); v.caravan.build("basalt", "ember-30b").on = "E22"; await v.press("remove", "basalt"); const before = v.rows[1]; await answers(); return [before, v.rows[1], v.deed]; })()""",
     said([["+", "0.6.0 E22", "291 МиБ"], ["×", "0.6.0 E22", "291 МиБ", "на ней 1 сборка, сначала переведите её"], "Отметьте версии (выкл)"]), "Окно читает версии заново при открытии: заняли версию только что — её не предлагают"),

    ("remove_refused", "", removing() + """v.caravan.refuse["/api/engine-moves/remove"] = { error: "x", key: "engineVersionHeld", params: { engine: "basalt", version: "0.6.0", builds: "ember-30b" }, status: 409 }; v.caravan.build("basalt", "ember-30b").on = "E22"; await v.go(); return [v.refusal, v.rows[1], v.deed, v.at]; })()""",
     said(["Basalt 0.6.0 нужна, на ней стоят сборки: ember-30b. Сначала переведите их на другой айдишник.", ["×", "0.6.0 E22", "291 МиБ", "на ней 1 сборка, сначала переведите её"], "Отметьте версии (выкл)", "close"]),
     "Версию заняли между открытием и нажатием: Караван отказал, окно говорит почему и перечитано, клавиатура осталась в окне"),

    ("remove_goes_already", "", removing() + """v.caravan.remove({ engine: "basalt", versions: [{ version: "0.6.0" }] }); await v.again(); const out = [v.notes, v.deed]; v.caravan.removed("basalt"); await v.again(); return [...out, v.rows]; })()""",
     said([["! Basalt: удаляю 0.6.0…"], "Удалить 1 версию · 291 МиБ (выкл)", [["×", "0.8.0 E33", "347 МиБ", "на ней 3 сборки, сначала переведите их"]]]), "Удаление уже идёт из другой вкладки: окно говорит об этом, кнопка выключена"),

    ("remove_none_left", "", removing("strata") + """v.caravan.engines.strata.versions = v.caravan.engines.strata.versions.filter((one) => one.version === "v0.2.33"); await v.again(); return [v.notes, v.win.querySelectorAll("li").length, v.deed]; })()""",
     said([["Старых версий не осталось."], 0, "Отметьте версии (выкл)"]), "Старых версий больше нет: окно так и говорит"),

    # ── the window ticks once, when it is read at its opening; from then on a hand does
    ("remove_frees_while_open", "", removing() + """await v.moved("basalt"); v.caravan.start("basalt"); await v.again(); const out = [v.rows, v.deed]; await v.go(); return [...out, v.calls]; })()""",
     said([[["-", "0.8.0 E33", "347 МиБ"], ["+", "0.6.0 E22", "291 МиБ"]], "Удалить 1 версию · 291 МиБ", [["engine-moves/remove", {"engine": "basalt", "versions": [{"version": "0.6.0", "rowIds": ["r-E22"]}]}]]]),
     "Сборки запустились на новой при открытом окне: 0.8.0 освободилась и стоит без галочки, кнопка уносит только 0.6.0"),

    ("remove_grows_old_while_open", "", removing("basalt", EMPTY_NEW) + """v.caravan.arrives("basalt", "0.11.0", ["E40"], 5); await v.again(); return [v.rows, v.deed]; })()""",
     said([[["-", "0.10.0 E21", "355 МиБ"], ["×", "0.8.0 E33", "347 МиБ", "на ней 3 сборки, сначала переведите их"], ["+", "0.6.0 E22", "291 МиБ"]], "Удалить 1 версию · 291 МиБ"]),
     "Агент поставил версию новее при открытом окне: прежняя новая вошла в список без галочки"),

    ("remove_needed_and_free_again", "", removing() + """const ember = v.caravan.build("basalt", "ember-30b"); ember.on = "E22"; await v.again(); const out = [v.rows[1][0]]; ember.on = "E21"; await v.again(); return [...out, v.rows[1], v.deed]; })()""",
     said(["×", ["-", "0.6.0 E22", "291 МиБ"], "Отметьте версии (выкл)"]), "Версия стала нужна — галочка ушла. Освободилась снова — сама не вернулась"),

    ("remove_left_since", "", removing(more="""await v.moved("basalt"); v.caravan.start("basalt"); await v.again();""") + """const out = [v.rows[0]], north = v.caravan.build("basalt", "north-7b"); north.on = "E33"; Object.assign(north, { run: true, began: "0.8.0", proved: "0.8.0" });
        v.caravan.move({ engine: "basalt", to: """ + said(TO_NEW) + """, newest: "0.10.0", builds: [{ cellId: "c330a" }] }); north.run = false; await v.again(); out.push(v.rows[0]); await v.tick("0.8.0"); out.push(v.rows[0][0]); v.caravan.start("basalt"); await v.again(); return [...out, v.rows[0]]; })()""",
     said([["+", "0.8.0 E33", "347 МиБ"], ["-", "0.8.0 E33", "347 МиБ", "1 сборка ушла с неё и ещё не запустилась на 0.10.0"], "+", ["+", "0.8.0 E33", "347 МиБ"]]),
     "Сборка вернулась на версию и ушла снова: галочка, поставленная до этого, уходит. Поставленная рукой под предупреждением стоит и после запуска"),

    ("remove_no_longer_whole", "", removing("strata") + """const at = (state) => { v.caravan.engines.strata.versions.find((one) => one.version === "v0.2.24").state = state; return v.again(); }, out = [v.rows[1]]; await at("installing"); out.push(v.rows[1], v.deed); await at("installed"); return [...out, v.rows[1]]; })()""",
     said([["+", "v0.2.24 без айдишника", "840 МиБ"], ["-", "v0.2.24 без айдишника", "840 МиБ", "папка не целая: ставится"], "Удалить 2 версии · 1,8 ГиБ", ["-", "v0.2.24 без айдишника", "840 МиБ"]]),
     "Агент ставит версию заново, папка больше не целая: галочка уходит и сама не возвращается"),

    ("remove_left_again_under_a_tick", "", removing(more="""for (const b of v.caravan.engines.basalt.builds) Object.assign(b, { run: false, began: null }); await v.moved("basalt");""") + """await v.tick("0.8.0"); const out = [v.rows[0][0]]; v.caravan.start("basalt"); await v.again(); out.push(v.rows[0]);
        const north = v.caravan.build("basalt", "north-7b"); Object.assign(north, { run: false, began: "0.8.0", proved: "0.8.0" }); await v.again(); return [...out, v.rows[0]]; })()""",
     said(["+", ["+", "0.8.0 E33", "347 МиБ"], ["-", "0.8.0 E33", "347 МиБ", "1 сборка ушла с неё и ещё не запустилась на 0.10.0"]]),
     "Галочку поставили под предупреждением, предупреждение ушло и пришло снова: галочка уходит, её сверяют с тем, что строка говорила последней"),

    ("remove_refused_keeps_ticks", "", removing("strata") + """await v.tick("v0.2.19", false); v.caravan.refuse["/api/engine-moves/remove"] = { error: "x", key: "engineRemovalRuns", params: { engine: "strata" }, status: 409 };
        v.caravan.arrives("strata", "v0.2.26", ["E41"], 104857600); await v.go(); return [v.rows.map(([box, name]) => [box, name]), v.deed]; })()""",
     said([[["+", "v0.2.28 E7"], ["-", "v0.2.26 E41"], ["+", "v0.2.24 без айдишника"], ["-", "v0.2.19 E6"]], "Удалить 2 версии · 2,6 ГиБ"]),
     "Отказ 409: прежние галочки стоят, снятая снята, новая версия в списке без галочки"),

    ("remove_ticks_by_the_reading_at_its_opening", "", """await (async () => { const v = await Visit.open(), mesa = v.caravan.build("strata", "mesa-120b"); mesa.on = "E7"; await v.again(); mesa.on = "E32"; const answers = v.hold("engine-moves"); await v.press("remove", "strata");
        const out = [v.rows.map((row) => row[0]), v.deed]; await answers(); return [...out, v.rows.map((row) => row[0]), v.deed]; })()""",
     said([["×", "+", "+"], "Удалить 2 версии · 840 МиБ (выкл)", ["+", "+", "+"], "Удалить 3 версии · 2,6 ГиБ"]), "Версию освободили до открытия окна, страница узнала при открытии: окно отметило её само"),

    ("remove_unticked_while_it_is_read", "", """await (async () => { const v = await Visit.open(), answers = v.hold("engine-moves"); await v.press("remove", "basalt"); await v.tick("0.6.0", false); await answers(); return [v.rows[1], v.deed]; })()""",
     said([["-", "0.6.0 E22", "291 МиБ"], "Отметьте версии (выкл)"]), "Галочку сняли, пока окно перечитывалось при открытии: чтение её не вернуло"),

    # ── a press on what is not drawn yet writes nothing
    ("remove_pressed_between_two_answers", "", removing("basalt", EMPTY_NEW) + """v.caravan.arrives("basalt", "0.11.0", ["E40"], 5); v.caravan.build("basalt", "north-7b").on = "E22"; const rest = await v.half(), out = [v.rows.length, v.deed]; await v.go();
        out.push(v.calls, v.rows.map(([box, name]) => [box, name]), v.deed); await rest(); return [...out, v.title]; })()""",
     said([2, "Удалить 1 версию · 291 МиБ", [], [["-", "0.10.0 E21"], ["×", "0.8.0 E33"], ["×", "0.6.0 E22"]], "Отметьте версии (выкл)", "Удалить старые версии Basalt"]),
     "Новый ответ уже пришёл, а окно ещё прежнее: нажатие ничего не пишет, окно показывает, что стало"),

    ("move_pressed_between_two_answers", "", moving() + """v.caravan.arrives("basalt", "0.11.0", ["E40"], 5); const rest = await v.half(); await v.go(); const out = [v.calls.length, v.choices]; await rest(); await v.go(); return [...out, v.calls.at(-1)[0], v.calls.at(-1)[1].to.version, v.calls.at(-1)[1].newest]; })()""",
     said([1, ["0.11.0 · E40 · новая", "> 0.10.0 · E21", "0.8.0 · E33", "0.6.0 · E22"], "engine-moves/move", "0.10.0", "0.11.0"]),
     "То же в окне перевода: сначала человек видит, что появилась версия новее, потом нажимает"),

    ("remove_keeps_the_hand", "", removing("strata") + """const list = v.win.hit("[data-engine-ticks-scroll]"); list.scrollTop = 40; await v.tick("v0.2.24", false); const out = [v.at, v.win.hit("[data-engine-ticks-scroll]").scrollTop]; await v.again(); return [...out, v.rows.map((row) => row[0]), v.at]; })()""",
     said(["v0.2.24", 40, ["+", "-", "+"], "v0.2.24"]), "Снятая рукой галочка, место в списке и клавиатура переживают новое чтение"),

    # ── the words of every language
    ("windows_in_six_languages", "", """await (async () => { const bad = [], heads = {}; for (const { code } of (await j("i18n-data.js")).LANGS) { await I.setLang(code);
        const v = await Visit.open({ before: (c) => { (""" + FRESH + """)(c); c.grouped = ["gale-01"]; c.same["gale-02"] = { cellId: "c0", name: "x-1", stands: true }; c.same["gale-03"] = { cellId: "c0", name: "x-2", stands: false }; } });
        await I.setLang(code); await v.press("open", "llama-server"); await v.tick("c036a"); heads[code] = [v.title, v.deed.replace(" (выкл)", "")]; const words = [seen(v.win)]; await v.shut(); await v.press("remove", "strata"); heads[code].push(v.title, v.deed); words.push(seen(v.win));
        for (const text of words) if (/[{}]|engine[A-Z]\\w+/.test(text)) bad.push([code, text]); await v.shut(); } await I.setLang("ru"); return [bad, heads]; })()""",
     said([[], {"en": ["Move the assemblies of llama.cpp", "Move 41 assemblies", "Delete old versions of Strata", "Delete 3 versions · 2.6 GiB"],
                "zh": ["转移 llama.cpp 的组装", "转移 41 个组装", "删除 Strata 的旧版本", "删除 3 个版本 · 2.6 GiB"],
                "es": ["Pasar los ensamblajes de llama.cpp", "Pasar 41 ensamblajes", "Eliminar versiones antiguas de Strata", "Eliminar 3 versiones · 2,6 GiB"],
                "de": ["Zusammenstellungen von llama.cpp umstellen", "41 Zusammenstellungen umstellen", "Alte Versionen von Strata löschen", "3 Versionen löschen · 2,6 GiB"],
                "ru": ["Перевести сборки llama.cpp", "Перевести 41 сборку", "Удалить старые версии Strata", "Удалить 3 версии · 2,6 ГиБ"],
                "ar": ["نقل تجميعات \u2068llama.cpp\u2069", "نقل 41 تجميعًا", "حذف الإصدارات القديمة من \u2068Strata\u2069", "حذف 3 إصدارات · \u20682.6 GiB\u2069"]}]), "Окна на шести языках: все слова на месте, ни одной незаполненной вставки"),
]


def main():
    return run("test_js_engine_move_windows", "_probe_engine_move_windows.mjs", PREAMBLE, PINS)


if __name__ == "__main__":
    sys.exit(main())
