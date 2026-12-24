#!/usr/bin/env python3
"""An opened row of the table «Айдишники движков» of /engines, and the windows it opens (issue #760, step 3).

What stood under the table — the engine's card — is in its rows, and each thing of it is pinned here at its new place: the note whole and its editor, the versions
with «Удалить версию…» and the window that asks before one goes, the row's own launch, the servers of Ollama and LM Studio, the licence, the source, the way to the
commands, an engine added to the caravan — from its row, and with its first engine ID in the window «＋ Айдишник» —, the old address of the card. The real page over a
made-up caravan (_js_engines_page.py); the page's own confirm answers as the pin says (`ASKED`).

    python3 scripts/test_js_engine_row.py

A script of procedures, not of objects: the pins are a table in _js_pins.py's form, and nothing here keeps a state.
"""

import sys

from _js_engines_page import PREAMBLE
from _js_pins import run
from test_js_engine_ids_table import said, visit

STRATA = "One long line of the note, in which the word stands far from its beginning and is found there: " * 2 + "the quiet harbour at night."
ONLY = "Это единственная версия движка: он уйдёт из таблицы. Заметка о нём сохранится."
NO_RETURN = "Вернуть сборки на эту версию будет нельзя. Поставить её снова может только агент."
DROP = "Удалить версию…"
FREE = "Добавить Own command в караван? Программа не называет лицензии этого движка: соглашаться не с чем."
LICENSED = "Добавить Strata в караван? Версия v0.2.28 выходит под лицензией MIT. Нажмите «Согласен», если согласны с ней: караван запишет, кто согласился, когда, с какой лицензией и версией."

#: Strata is not in the caravan and has no engine ID, so no row of the table names it.
UNADDED = 'engines: ROWS(), before: (c) => { c.engines.strata.facts.added = false; for (const each of c.engines.strata.versions) each.ids = []; }'

PINS = [
    # ── what stands in a row, and in which order
    ("row_parts", "", visit("""for (const number of ["E21", "E7", "E8", "E12", "E28", "E26", "E25"]) await v.unfold(number); return ["E21", "E7", "E8", "E12", "E28", "E26", "E25"].map((number) => v.parts(number)); """),
     said([["note", "versions"], ["note", "versions"], ["note", "versions"], ["note"], ["note", "launch", "versions"], ["note", "server"], ["note"]]),
     "Раскрытая строка: заметка, сервер, свой запуск, версии. Части, которой нечего сказать, нет"),

    ("row_foot", "", visit("""for (const number of ["E21", "E12", "E28", "E25"]) await v.unfold(number); return [v.foot("E21"), v.foot("E12"), v.foot("E28"), v.foot("E25"), v.link("E21", "engine-row-commands"), v.link("E25", "engine-row-commands")]; """),
     said(["Лицензия Apache-2.0 Параметры запуска: 6 команд", "Задача: речь → текст Занимает 84 МиБ Параметры запуска: 0 команд", "Параметры запуска: 3 команды", "В каталоге, не добавлен в караван Добавить в караван…",
           ["Параметры запуска: 6 команд", "/params?engine=basalt"], None]), "Последняя строчка: что делает движок, лицензия, сколько занимает, переход к командам на «Параметрах»"),

    ("row_source", "", visit("""const from = async (source, other = null) => { const { strata, "strata-ds": ds } = v.caravan.engines; strata.versions[0].source = source; ds.versions[0].source = other; await v.page.reread(); return v.link("E7", "engine-row-source"); };
        await v.unfold("E7"); return [await from({ git: { url: "https://github.com/quartz/strata.git", tag: "v1" } }), await from({ archive: { url: "https://github.com/quartz/strata/releases/download/v1/s.zip" } }), await from({ archive: { url: "https://files.example/s.zip" } }),
          await from({ pip: { packages: ["quartz-strata==1.2", "torch"] } }), await from({ git: { url: "javascript:alert(1)" } }), await from(null, { git: { url: "https://github.com/quartz/ds" } })]; """),
     said([["github.com/quartz/strata", "https://github.com/quartz/strata"]] * 2 + [["files.example/s.zip", "https://files.example/s.zip"], ["pypi.org/project/quartz-strata", "https://pypi.org/project/quartz-strata"], None, None]),
     "Исходники — по тому, откуда машина поставила версию. Адрес не из сети ссылкой не станет, чужой движок здесь не виден"),

    ("row_source_by_link", "", visit("""await v.unfold("E25"); v.caravan.engines.command.facts.added = { from: "link", link: { url: "https://github.com/quartz/own" } }; await v.page.load(); await settle(); return v.link("E25", "engine-row-source"); """),
     said(["github.com/quartz/own", "https://github.com/quartz/own"]), "Пакет, который добавили по ссылке, ведёт на неё"),

    ("row_source_of_its_version", "", visit("""const from = (name) => ({ git: { url: `https://github.com/quartz/${name}` } }), { basalt, strata } = v.caravan.engines; basalt.versions.forEach((one, at) => { one.source = from(`basalt-${at}`); }); strata.versions[0].source = from("strata"); await v.page.reread();
        for (const number of ["E21", "E33", "E32"]) await v.unfold(number); return ["E21", "E33", "E32"].map((number) => v.link(number, "engine-row-source")[0]); """),
     said(["github.com/quartz/basalt-0", "github.com/quartz/basalt-1", "github.com/quartz/strata"]), "Исходники — той версии, на которой стоит строка. Её папки нет ни на одной машине — другой версии этого движка"),

    ("row_of_no_engine", "", visit("""await v.unfold("E40"); return [v.parts("E40"), v.foot("E40"), v.link("E40", "engine-row-commands")[1]]; """, 'engines: ROWS(), before: (c) => { c.engines[""] = { facts: false, bare: [["E40", 3]], versions: [], builds: [] }; }'),
     said([[], "Параметры запуска: 3 команды", "/params"]), "Айдишник без движка, одни команды: заметки и версий у него нет, остаётся переход к командам"),

    ("row_broken_package", "", visit("""await v.unfold("E7"); return seen(v.row("E7").hit('[data-t="engine-row-broken"]')); """, 'engines: ROWS(), before: (c) => { c.engines.strata.facts.unreadable = "engine.toml: no [start]"; }'),
     said("Его пакет не читается: engine.toml: no [start]"), "Пакет движка не читается: строка говорит почему"),

    # ── the note
    ("note_whole", "", visit("""for (const number of ["E21", "E7", "E8", "E12", "E28"]) await v.unfold(number); return [v.row("E21").querySelectorAll(".engine-row-note p").map((p) => [seen(p), p.getAttribute("dir")]), ...["E7", "E8", "E12", "E28"].map((number) => v.part(number, "note"))]; """),
     said([[["Main engine of the day.", "auto"], ["Takes the whole card.", "auto"]], f"Заметка о движке Изменить… {STRATA}", "Заметка о движке Написать… Заметки пока нет.", "Заметка о движке Написать… не на связи", "Заметка о движке Написать… Заметки пока нет."]),
     "Заметка целиком, по абзацам. Её нет — так и сказано. У движка есть свои слова — видны они. Записать заметку можно и движку без записи в каталоге"),

    ("edit_saves", "", visit("""await v.unfold("E21"); await v.act("edit", "E21"); const field = (name) => v.win.hit(`[name="${name}"]`), out = [v.title, field("name").value, field("note").value, field("note").getAttribute("maxlength")];
        field("note").value = " New words.\\nالسطر الثاني "; field("name").value = " Basalt two "; await v.pressed("[data-engine-edit-save]");
        return [...out, v.calls, v.win, v.part("E21", "note"), v.table[0][1], v.doc.activeElement.dataset.enginesFocus]; """),
     said(["Движок Basalt", "Basalt", "Main engine of the day.\nTakes the whole card.", "1000", [["engine-catalog/put", {"id": "basalt", "name": "Basalt two", "note": "New words.\nالسطر الثاني"}]], None,
           "Заметка о движке Изменить… New words. السطر الثاني", "🪨 Basalt two", "engine-ids-edit:E21"]), "«Изменить…»: название и заметка записаны, таблица и строка сразу говорят новое, клавиатура осталась на кнопке"),

    ("edit_of_an_engine_without_an_entry", "", visit("""await v.unfold("E28"); await v.act("edit", "E28"); v.win.hit('[name="note"]').value = "Made by hand."; await v.pressed("[data-engine-edit-save]"); return [v.calls, v.part("E28", "note")]; """),
     said([[["engine-catalog/put", {"id": "poly", "name": "poly", "note": "Made by hand."}]], "Заметка о движке Изменить… Made by hand."]), "Движок без записи в каталоге: первая заметка заводит её"),

    ("edit_shows_own_words", "", visit("""await v.unfold("E12"); await v.act("edit", "E12"); const note = v.win.hit('[name="note"]'); return [note.value, note.getAttribute("placeholder")]; """), said(["", "не на связи"]),
     "Своей заметки нет: поле пустое, слова движка о себе — подсказкой в нём"),

    ("edit_refused", "", visit("""await v.unfold("E21"); await v.act("edit", "E21"); const name = v.win.hit('[name="name"]'), save = () => v.win.hit("[data-engine-edit-save]"), out = []; v.doc.type('[name="name"]', "  "); out.push(save().disabled); v.doc.type('[name="name"]', "Strata"); out.push(save().disabled);
        v.caravan.refuse["/api/engine-catalog/put"] = { error: "name already exists", status: 409 }; await v.pressed("[data-engine-edit-save]"); out.push(seen(v.win.hit('[data-t="engine-edit-refusal"]')), name.value, name === v.win.hit('[name="name"]'), save().disabled, v.doc.activeElement === save());
        const { call } = v.caravan; v.page.get = async (path, o) => { await v.shut(); return call(path, o); }; await v.pressed("[data-engine-edit-save]"); await settle(); return [...out, v.win, TOAST.toast.textContent]; """),
     said([True, False, "name already exists", "Strata", True, False, True, None, "name already exists"]), "Без названия не записать. Отказ говорит окно, набранное остаётся. Окно закрыли раньше ответа — отказ всё равно виден"),

    ("edit_waits_for_its_answer", "", visit("""await v.unfold("E21"); await v.act("edit", "E21"); const { call } = v.caravan, shut = () => ["[data-engine-edit-fields]", "[data-engine-edit-save]"].map((one) => v.win.hit(one).disabled), out = [shut()]; v.page.get = async (path, o) => { out.push(shut()); return call(path, o); };
        await v.pressed("[data-engine-edit-save]"); return out; """), said([[False, False], [True, True]]), "Пока запись в пути, поля и кнопка выключены"),

    ("edit_icon_by_address", "", visit("""await v.unfold("E21"); await v.act("edit", "E21"); const box = (name) => v.win.hit(`[data-engine-icon="${name}"]`), type = (name, value) => { const at = box(name); at.value = value; v.doc.fire("input", { target: at }); }, save = async () => { await v.pressed("[data-engine-edit-save]"); await settle(); };
        const out = [box("mode").querySelectorAll("option").map((one) => one.getAttribute("value"))]; type("mode", "address"); type("address", "ftp://files.example/logo.png"); await save(); out.push(seen(v.win.hit('[data-t="engine-edit-refusal"]')), v.calls.length, box("address").value);
        type("address", "https://files.example/logo.png"); await save(); out.push(v.calls[0][1].icon, v.win); await v.act("edit", "E21"); return [...out, box("mode").value || box("mode").hit("option").getAttribute("value"), box("address").value]; """),
     said([["keep", "emoji", "image", "address"], "Укажите адрес значка как http:// или https://.", 0, "ftp://files.example/logo.png", {"url": "https://files.example/logo.png"}, None, "keep", ""]),
     "Значок картинкой по адресу: негодный адрес не уходит и остаётся в поле, верный записан. Окно открыли снова — поле пустое"),

    # ── the versions
    ("versions_of_an_engine", "", visit("""for (const number of ["E7", "E21"]) await v.unfold(number); return [seen(v.row("E7").hit('[data-t-id="versions"] h3')), v.versions("E7"), v.versions("E21"), v.under("E7")]; """),
     said(["Версии на alpha-pc", [["v0.2.33", "E32", "без сборок", "папки нет", None], ["> v0.2.28", "E7", "без сборок", "1,8 ГиБ", DROP]],
           [["> 0.10.0", "E21", "1 сборка", "355 МиБ", None], ["0.8.0", "E33", "1 сборка", "347 МиБ", None]], []]),
     "Версии движка, новая сверху: айдишники, сборки, размер папки. Кнопка там, где есть папка и нет сборок. Своя версия строки отмечена"),

    ("versions_only_one", "", visit("""await v.unfold("E8"); return [v.versions("E8"), v.lines.some(([words]) => words.includes("DS"))]; """), said([[["> v0.2.13.1", "E8", "без сборок", "917 МиБ", DROP]], False]),
     "Единственная версия движка: кнопка есть и у неё, хотя полоса её не предлагает"),

    ("versions_not_whole", "", visit("""await v.unfold("E7"); return [v.versions("E7"), seen(v.row("E7").hit('[data-t-id="versions"] h3'))]; """,
                                     """engines: ROWS(), before: (c) => { const more = (version, state, bytes, said) => c.engines.strata.versions.push({ version, ids: [], state, bytes, ...said }); more("v0.2.34", "failed", 120586240, { error: "no space left" });
                                        more("v0.2.35", "interrupted", 62914560); more("v0.2.36", "installing", 31457280); more("v0.2.37", "unreadable", 1048576); }"""),
     said([[["v0.2.37", "без айдишника", "без сборок", "1 МиБ", DROP, "alpha-pc: метка не читается"], ["v0.2.36", "без айдишника", "без сборок", "30 МиБ", None, "alpha-pc: ставится"],
            ["v0.2.35", "без айдишника", "без сборок", "60 МиБ", DROP, "alpha-pc: установка прервана"], ["v0.2.34", "без айдишника", "без сборок", "115 МиБ", DROP, "alpha-pc: установка не удалась · no space left"],
            ["v0.2.33", "E32", "без сборок", "папки нет", None], ["> v0.2.28", "E7", "без сборок", "1,8 ГиБ", DROP]], "Версии на alpha-pc"]),
     "Папка без айдишника — неудачная, прерванная, нечитаемая: видна с причиной, её можно удалить. Ту, что ещё ставят, — нельзя"),

    ("versions_on_several_machines", "", visit("""await v.unfold("E7"); return [seen(v.row("E7").hit('[data-t-id="versions"] h3')), v.versions("E7").find(([name]) => name === "> v0.2.28")]; """,
                                               'engines: ROWS(), before: (c) => { c.engines.strata.versions[0].beside = [{ hostId: "beta", name: "beta-pc", online: false, state: "installed", bytes: 1048576 }]; }'),
     said(["Версии на alpha-pc и beta-pc", ["> v0.2.28", "E7", "без сборок", "1,8 ГиБ", DROP, "alpha-pc: установлена · 1,8 ГиБ", "beta-pc: установлена · 1 МиБ · не на связи"]]), "Машин несколько: под версией каждая папка со своей машиной"),

    ("versions_in_arabic", "", """await (async () => { await I.setLang("ar"); const v = await Visit.open({ engines: ROWS(), before: (c) => { c.engines.strata.versions[0].beside = [{ hostId: "beta", name: "beta-pc", online: false, state: "installed", bytes: 1048576 }]; } });
        await v.unfold("E7"); const said = v.versions("E7").find(([name]) => name === "> v0.2.28").slice(-2); await v.drop("E7", "v0.2.28"); const deed = v.deed; await I.setLang("ru"); return [...said, deed].map((words) => words.match(/\u2068[^\u2069]*\u2069/g)); })()""",
     said([["\u2068مثبّت\u2069", "\u20681.8 GiB\u2069"], ["\u2068مثبّت\u2069", "\u20681 MiB\u2069", "\u2068غير متصل\u2069"], ["\u20681.8 GiB\u2069"]]), "На арабской странице размер стоит целым рядом со словами: и под версией, и на кнопке окна"),

    ("versions_unknown", "", visit("""await v.unfold("E8"); await v.unfold("E26"); const out = [v.under("E8"), v.parts("E26")]; v.caravan.others = []; v.caravan.refuse["/api/engines/installed"] = { error: "the store is locked", status: 500 }; v.caravan.refuse["/api/engine-moves"] = { error: "the caravan is silent", status: 500 };
        await v.page.reread(); out.push(v.under("E8"), v.versions("E8").length); v.caravan.refuse = {}; v.caravan.others = null; await v.page.reread(); return [...out, v.under("E8")]; """, 'engines: ROWS(), before: (c) => { c.others = [{ hostId: "beta", name: "beta-pc", cells: true, installed: null }, { hostId: "mini", name: "mini", cells: false, installed: null }]; }'),
     said([["beta-pc: скаут не сообщает о своих пакетах"], ["note", "server"], ["Какие сборки стоят на старых версиях, не прочитано: the caravan is silent", "Не удалось прочитать машины. the store is locked"], 1, ["Не удалось прочитать машины. no machines in the answer"]]),
     "Машина молчит, ответ о версиях или о машинах не прочитан, в ответе нет машин: строка говорит об этом. Мак без сборок молчит всегда, и о нём ни слова"),

    ("versions_still_needed", "", visit("""await v.unfold("E21"); return v.versions("E21").slice(1); """, """engines: ROWS(), before: (c) => { const { basalt } = c.engines, went = c.build("basalt", "north-7b"); went.on = "E21"; const add = (version, more) => basalt.versions.push({ version, ids: [], state: "installed", bytes: 1048576, ...more });
                                        add("0.7.0", { named: [{ number: "E21", builds: [] }] }); add("0.6.0"); basalt.builds.push({ cellId: "c99", name: "ember-4b", on: "E21", run: false, began: "0.6.0", proved: "0.6.0" }); }"""),
     said([["0.8.0", "E33", "без сборок", "347 МиБ", None, "на ней ещё работает north-7b"], ["0.7.0", "без айдишника", "без сборок", "1 МиБ", None, "её папку называет E21: сначала уберите путь"],
           ["0.6.0", "без айдишника", "без сборок", "1 МиБ", DROP, "1 сборка ушла с неё и ещё не запустилась на 0.10.0"]]), "Сборок на версии нет, а она нужна: на ней ещё работают, её называет айдишник, с неё ушли и не запустились. Строка говорит, почему"),

    ("versions_moves_never_read", "", visit("""await v.unfold("E8"); return [v.parts("E8"), v.under("E8")]; """, 'engines: ROWS(), before: (c) => { c.refuse["/api/engine-moves"] = { error: "the caravan is silent", status: 500 }; }'),
     said([["note", "versions"], ["Какие сборки стоят на старых версиях, не прочитано: the caravan is silent"]]), "О версиях не прочитано ни разу: часть есть и говорит это, а не «версий нет»"),

    # ── a version deleted
    ("drop_the_only_version", "", visit("""await v.unfold("E8"); await v.drop("E8", "v0.2.13.1"); const out = [v.title, v.notes, v.deed]; await v.go(); out.push(v.calls, v.win, v.doc.activeElement.dataset.enginesFocus, v.versions("E8"));
        v.caravan.removed("strata-ds"); await v.clock.tick(); return [...out, v.numbers.includes("E8"), v.says("strata-ds"), v.doc.activeElement.dataset.enginesFocus]; """),
     said(["Удалить Strata · DS v0.2.13.1", ["С alpha-pc уйдёт папка этой версии.", "Из Каравана уйдёт айдишник E8 с его командами.", ONLY, NO_RETURN], "Удалить версию · 917 МиБ", [["engine-moves/remove", {"engine": "strata-ds", "versions": [{"version": "v0.2.13.1", "rowIds": ["r-E8"]}]}]],
           None, "engine-ids-toggle:E8", [["> v0.2.13.1", "E8", "без сборок", "917 МиБ", f"{DROP} (выкл)", "Strata · DS: удаляю v0.2.13.1…"]], False, ["Strata · DS: версия v0.2.13.1 удалена, занимала 917 МиБ", [], "good"], "engine-ids-fold"]),
     "Единственная версия движка удалена из строки: окно назвало папку, айдишник и что движок уйдёт. Пока идёт удаление, строка говорит об этом, потом уходит вместе с версией. Клавиатура не теряется"),

    ("drop_one_of_two", "", visit("""await v.unfold("E7"); await v.drop("E7", "v0.2.28"); const out = [v.title, v.notes]; await v.shut(); return [...out, v.win, v.calls, v.doc.activeElement.dataset.enginesFocus]; """),
     said(["Удалить Strata v0.2.28", ["С alpha-pc уйдёт папка этой версии.", "Из Каравана уйдёт айдишник E7 с его командами.", NO_RETURN], None, [], "engine-ids-version:E7:v0.2.28"]), "Esc закрывает окно, ничего не записано, клавиатура снова на кнопке"),

    ("drop_leaves_folders", "", visit("""await v.unfold("E21"); await v.drop("E21", "0.8.0"); return v.notes; """, 'engines: ROWS(), before: (c) => { c.build("basalt", "north-7b").run = false; c.build("basalt", "north-7b").on = "E21"; }'),
     said(["С alpha-pc уйдёт папка этой версии.", "Из Каравана уйдёт айдишник E33 с его командами.", "! 1 сборка ушла с неё и ещё не запустилась на 0.10.0", "! Если сборка не запустится на 0.10.0, вернуть её будет некуда.", "Остаётся на alpha-pc: 0.10.0."]),
     "Сборка ушла с версии и ещё не запустилась: окно предупреждает, что вернуть её будет некуда, и называет, что останется"),

    ("drop_the_last_id", "", visit("""await v.unfold("E8"); await v.drop("E8", "v0.2.13.1"); return v.notes.slice(1); """, 'engines: ROWS(), before: (c) => { c.engines["strata-ds"].versions.push({ version: "v0.2.12", ids: [], state: "installed", bytes: 1048576 }); }'),
     said(["Из Каравана уйдёт айдишник E8 с его командами.", "Остаётся на alpha-pc: v0.2.12.", "Других айдишников у движка нет: он уйдёт из таблицы. Заметка о нём сохранится.", NO_RETURN]), "Папка останется, а айдишников у движка больше нет: окно говорит, что он уйдёт из таблицы"),

    ("drop_a_folder_without_an_id", "", visit("""await v.unfold("E7"); await v.drop("E7", "v0.2.34"); const out = [v.notes, v.deed]; await v.go(); return [...out, v.calls]; """,
                                              'engines: ROWS(), before: (c) => { c.engines.strata.versions.push({ version: "v0.2.34", ids: [], state: "failed", bytes: 120586240 }); }'),
     said([["С alpha-pc уйдёт папка этой версии.", "! папка не целая: её ещё ставят или установка прервалась", "Остаётся на alpha-pc: v0.2.28.", NO_RETURN], "Удалить версию · 115 МиБ", [["engine-moves/remove", {"engine": "strata", "versions": [{"version": "v0.2.34", "rowIds": []}]}]]]),
     "Папка неудачной установки без айдишника удаляется тем же путём, с пустым списком айдишников"),

    ("drop_of_a_version_somebody_took", "", visit("""await v.unfold("E8"); await v.drop("E8", "v0.2.13.1"); v.caravan.engines["strata-ds"].builds = [{ cellId: "c99", name: "late-1b", on: "E8", run: false, began: null, proved: null }];
        v.caravan.refuse["/api/engine-moves/remove"] = { error: "needed", key: "engineVersionHeld", params: { engine: "Strata · DS", version: "v0.2.13.1", builds: ["late-1b"] }, status: 409 }; await v.go(); const out = [v.refusal, v.notes, v.deed]; await v.shut(); return [...out, v.versions("E8")]; """),
     said(["Strata · DS v0.2.13.1 нужна, на ней стоят сборки: late-1b. Сначала переведите их на другой айдишник.", ["! на ней 1 сборка, сначала переведите её"], "Удалить версию · 917 МиБ (выкл)", []]),
     "Пока окно открыто, на версию встала сборка: Караван отказал, окно назвало её, кнопка выключена"),

    ("drop_of_a_version_that_is_gone", "", visit("""await v.unfold("E7"); await v.drop("E7", "v0.2.28"); v.caravan.engines.strata.versions = v.caravan.engines.strata.versions.filter((one) => one.version !== "v0.2.28"); await v.again(); return [v.win, v.numbers.includes("E7")]; """),
     said([None, False]), "Версию уже удалили другой рукой: окно закрылось, говорить не о чем"),

    ("drop_waits_for_what_was_read", "", visit("""await v.unfold("E8"); const rest = v.hold("engine-moves"); await v.drop("E8", "v0.2.13.1"); const first = v.deed; await rest(); return [first, v.deed]; """),
     said(["Удалить версию · 917 МиБ (выкл)", "Удалить версию · 917 МиБ"]), "Окно открылось и читает заново: удалить можно, когда ответ пришёл"),

    ("drop_while_another_one_goes", "", visit("""await v.unfold("E21"); await v.drop("E21", "0.8.0"); v.caravan.remove({ engine: "basalt", versions: [{ version: "0.7.0", rowIds: [] }] }); await v.again(); return [v.notes, v.deed]; """,
                                              'engines: ROWS(), before: (c) => { c.engines.basalt.builds = []; c.engines.basalt.versions.push({ version: "0.7.0", ids: [], state: "installed", bytes: 1048576 }); }'),
     said([["! Basalt: удаляю 0.7.0…"], "Удалить версию · 347 МиБ (выкл)"]), "Другую версию движка уже удаляют: окно говорит об этом и ждёт"),

    ("drop_refused_behind_a_shut_window", "", visit("""await v.unfold("E8"); await v.drop("E8", "v0.2.13.1"); v.caravan.refuse["/api/engine-moves/remove"] = { error: "needed", key: "engineVersionHeld", params: { engine: "Strata · DS", version: "v0.2.13.1", builds: ["late-1b"] }, status: 409 };
        const rest = v.hold("engine-moves/remove"); await v.go(); await v.shut(); await rest(); return [v.win, v.words("strata-ds"), v.under("E8")]; """),
     said([None, None, ["Strata · DS v0.2.13.1 нужна, на ней стоят сборки: late-1b. Сначала переведите их на другой айдишник."]]), "Окно закрыли раньше отказа, а полосе о движке сказать нечего: отказ говорит раскрытая строка"),

    ("drop_stopped_and_refused", "", visit("""const ends = async (more) => { const w = await Visit.open({ engines: ROWS() }); w.caravan.remove({ engine: "strata-ds", versions: [{ version: "v0.2.13.1", rowIds: ["r-E8"] }] }); more(w.caravan); await w.unfold("E8"); await w.again(); return w.versions("E8")[0].slice(4); };
        return [await ends(() => {}), await ends((c) => c.removed("strata-ds", { error: "the folder is held" })), await ends((c) => { c.engines["strata-ds"].going = ""; })]; """),
     said([[f"{DROP} (выкл)", "Strata · DS: удаляю v0.2.13.1…"], [DROP, "the folder is held"], [DROP, "удаление прервалось"]]), "Удаление идёт, отказано или прервалось: сказано под своей версией, повторить можно той же кнопкой"),

    # ── the row's own launch
    ("launch", "", visit("""await v.unfold("E28"); const part = v.row("E28").hit('[data-t-id="launch"]'); return [seen(part), part.querySelectorAll(".eid-slot").map((slot) => seen(slot)), part.hit("pre").getAttribute("dir"), part.querySelectorAll(".eid-revs bdi").map((day) => seen(day))]; """),
     said(["Свой запуск Изменить запуск… {home} /run.sh --model {model} --port {port} {commands} Адрес проверки готовности /ready ответ 200 Первый старт без замера памяти — объём памяти запишется после первого запуска. Форматы весов .poly "
           "Переходник · ревизия v3 adapter.py · 2.0 КиБ Проверен 18.12 Прежние версии переходника: v2 (16.12) Вернуть v2", ["{home}", "{model}", "{port}", "{commands}"], "ltr", ["16.12"]]),
     "Своя строка запуска: команда, адрес готовности, форматы весов, переходник и прежние ревизии. День ревизии отделён: по-арабски его цифры не разрываются"),

    ("launch_acts", "", visit("""await v.unfold("E28"); await v.act("revert-adapter", "E28"); const out = [v.calls]; await v.act("launch", "E28"); return [...out, !!v.win]; """), said([[["engine-ids/adapter/revert", {"number": "E28", "rev": 2}]], True]),
     "«Вернуть v2» пишет сразу, «Изменить запуск…» открывает прежнее окно"),

    ("launch_not_ready", "", visit("""v.caravan.engines.poly.versions[0].ids[0].launch.adapter.ready = false; await v.unfold("E28"); await v.again(); const band = v.row("E28").hit('[data-t="engine-ids-launch-warn"]'), out = [seen(band)]; await v.pressed('[data-t="engine-ids-launch-open"]'); return [...out, !!v.win]; """),
     said(["Переходник не готов: черновик v3 ждёт проверки другим агентом. До отметки о проверке сборка на этом айдишнике не стартует. Открыть файлы и проверку…", True]), "Переходник не проверен: строка говорит это и ведёт к файлам"),

    ("launch_with_no_adapter", "", visit("""v.caravan.engines.poly.versions[0].ids[0].launch.adapter = null; v.caravan.engines.poly.versions[0].ids[0].weightFormats = undefined; await v.again(); await v.unfold("E28"); return v.part("E28", "launch"); """),
     said("Свой запуск Изменить запуск… {home} /run.sh --model {model} --port {port} {commands} Адрес проверки готовности /ready переходник не нужен Первый старт без замера памяти — объём памяти запишется после первого запуска."),
     "Запуск без переходника: так и сказано, форматов весов и ревизий нет"),

    # ── an engine added to the caravan
    ("add_from_the_row", "", visit("""await v.unfold("E25"); ASKED.agrees = false; await v.act("add", "E25"); const out = [[...ASKED], v.calls]; ASKED.agrees = true; await v.act("add", "E25"); return [...out, v.calls, v.foot("E25"), v.doc.activeElement.dataset.enginesFocus]; """),
     said([[[FREE, "Добавить"]], [], [["engines/add", {"engine": "command"}]], None, "engine-ids-toggle:E25"]), "«Добавить в караван» спрашивает теми же словами. «Отмена» ничего не пишет. Добавлен — кнопки нет, клавиатура на стрелке строки"),

    ("add_with_a_licence", "", visit("""await v.unfold("E7"); await v.act("add", "E7"); const out = [ASKED[0], v.calls]; v.caravan.engines.strata.facts.added = false; v.caravan.refuse["/api/engines/add"] = { error: "the licence is another by now", status: 409 }; await v.page.load(); await v.act("add", "E7");
        return [...out, TOAST.toast.textContent]; """, 'engines: ROWS(), before: (c) => { c.engines.strata.facts.added = false; }'),
     said([[LICENSED, "Согласен"], [["engines/add", {"engine": "strata", "license": {"spdx": "MIT", "version": "v0.2.28"}}]], "the licence is another by now"]), "У движка есть лицензия: согласие с ней уходит как показано. Отказ виден"),

    ("add_with_the_licence_of_its_models", "", visit("""await v.unfold("E7"); await v.act("add", "E7"); return ASKED[0]; """, 'engines: ROWS(), before: (c) => { Object.assign(c.engines.strata.facts, { added: false, licenseModels: "the terms of its models" }); }'),
     said([f"{LICENSED}\n\nМодели: the terms of its models", "Согласен"]), "У моделей движка своя лицензия: вопрос называет и её"),

    ("add_with_its_first_id", "", visit("""const seen_before = v.numbers.length; await v.pressed('[data-t="engine-ids-new"]'); const engines = () => v.win.hit('[data-t="engine-id-engine"]').querySelectorAll("option").map((one) => seen(one)), out = [engines(), v.win.querySelector('[data-t="engine-id-adding"]')];
        const pick = async (value) => { const field = v.win.hit('[data-t="engine-id-engine"]'); field.value = value; v.doc.fire("change", { target: field }); await settle(); };
        await pick("strata"); out.push(seen(v.win.hit('[data-t="engine-id-adding"]')), seen(v.win.hit('[data-t="engine-id-write"]'))); await v.pressed('[data-t="engine-id-write"]');
        return [...out, v.calls.filter(([path]) => !path.endsWith("preview")), v.win, v.numbers.length - seen_before, v.table.find(([id]) => id === "E61").slice(0, 2), v.page.engine("strata").added]; """, UNADDED),
     said([["Basalt", "Strata · DS", "whisper.cpp", "Ollama", "Strata — не добавлен в караван", "Own command — не добавлен в караван", "Новый движок (свой запуск)…"], None, LICENSED, "Согласен",
           [["engine-ids/put", {"engine": "strata", "version": {"kind": "package"}, "name": None}], ["engines/add", {"engine": "strata", "license": {"spdx": "MIT", "version": "v0.2.28"}}]], None, 1, ["E61", "◌ Strata"], {"from": "catalog"}]),
     "Движок без айдишника: окно «＋ Айдишник» предлагает и его, спрашивает о лицензии, заводит айдишник и добавляет движок"),

    ("add_refused_after_the_id", "", visit("""const before = v.numbers.length; await v.pressed('[data-t="engine-ids-new"]'); const field = v.win.hit('[data-t="engine-id-engine"]'); field.value = "strata"; v.doc.fire("change", { target: field }); await settle();
        v.caravan.refuse["/api/engines/add"] = { error: "the store is locked", status: 500 }; const write = () => v.pressed('[data-t="engine-id-write"]'); await write(); const out = [seen(v.win.hit("[data-win-body]")), v.numbers.length - before]; await v.unfold("E61"); out.push(v.foot("E61"));
        await write(); out.push(v.numbers.length - before); delete v.caravan.refuse["/api/engines/add"]; await write(); return [...out, v.win, v.numbers.length - before, v.calls.map(([path]) => path).filter((path) => !path.endsWith("preview")), v.foot("E61")]; """, UNADDED),
     said([f"E61 заведён, но Strata не добавлен в караван: the store is locked {LICENSED}", 1, "В каталоге, не добавлен в караван Лицензия MIT Параметры запуска: 0 команд Добавить в караван…", 1, None, 1, ["engine-ids/put", "engines/add", "engines/add", "engines/add"],
           "Лицензия MIT Параметры запуска: 0 команд"]), "Айдишник заведён, а движок не добавился: окно говорит это, строка предлагает добавить. Повтор только добавляет, второй строки нет"),

    ("add_refused_behind_a_shut_window", "", visit("""await v.pressed('[data-t="engine-ids-new"]'); const field = v.win.hit('[data-t="engine-id-engine"]'); field.value = "strata"; v.doc.fire("change", { target: field }); await settle();
        v.caravan.refuse["/api/engines/add"] = { error: "the store is locked", status: 500 }; const { call } = v.caravan, { ids } = v.page; ids.call = async (path, o) => { ids.call = call; await v.shut(); await v.pressed('[data-t="engine-ids-new"]'); return call(path, o); };
        await v.pressed('[data-t="engine-id-write"]'); await settle(); return [v.title, v.win.querySelectorAll('[data-t="engine-id-unadded"], [data-t="engine-id-adding"]').length, TOAST.toast.textContent]; """, UNADDED),
     said(["Новый айдишник", 0, "E61 заведён, но Strata не добавлен в караван: the store is locked"]), "Окно закрыли раньше ответа и открыли другое: отказ виден, другое окно стоит как стояло"),

    ("new_refused_behind_a_shut_window", "", visit("""await v.pressed('[data-t="engine-ids-new"]'); v.caravan.refuse["/api/engine-ids/put"] = { error: "engine id list is full", status: 409 };
        const { call } = v.caravan, { ids } = v.page; ids.call = async (path, o) => { ids.call = call; await v.shut(); return call(path, o); };
        await v.pressed('[data-t="engine-id-write"]'); await settle(); return [v.win, TOAST.toast.textContent]; """),
     said([None, "Список айдишников полон."]), "Айдишник не завёлся, а окно уже закрыли: отказ всё равно виден"),

    ("add_the_first_of_all", "", visit("""await v.pressed('[data-t="engine-ids-new"]'); return [v.win.hit('[data-t="engine-id-engine"]').querySelectorAll("option").map((one) => seen(one)), seen(v.win.hit('[data-t="engine-id-adding"]')), v.win.hit('[data-t="engine-id-write"]').disabled]; """,
                                       'engines: { strata: ROWS().strata }, before: (c) => { c.engines.strata.facts.added = false; for (const each of c.engines.strata.versions) each.ids = []; }'),
     said([["Strata — не добавлен в караван", "Новый движок (свой запуск)…"], LICENSED, False]), "В новом Караване не добавлен ни один движок: окно начинает с того, который можно добавить"),

    ("reassign_offers_only_the_added", "", visit("""await v.act("reassign", "E21"); return v.win.hit('[data-t="engine-id-engine"]').querySelectorAll("option").map((one) => seen(one)); """, UNADDED), said(["Basalt", "Strata · DS", "whisper.cpp", "Ollama"]),
     "«Переназначить…» предлагает только добавленные движки: добавляют движок с новым айдишником"),

    # ── the servers of Ollama and LM Studio
    ("server_of_a_machine", "", visit("""await v.machines(); await v.unfold("E26"); await v.unfold("E7"); const part = v.row("E26").hit('[data-t-id="server:alpha"]'), at = (hook) => part.querySelectorAll(`[data-t="${hook}"]`).length;
        return [v.parts("E26"), seen(part.hit("h3")), seen(part.hit(".es-name")), seen(part.hit("[data-live-engine-ram]")), part.querySelectorAll('[data-t="engine-model"]').map((one) => one.dataset.tId), at("node-engine-stop"), at("node-engine-unload"), at("node-engine-delete"), at("engine-model-reserve"), v.parts("E7")]; """),
     said([["note", "server:alpha"], "Сервер на alpha-pc", "Ollama", "RAM 2.0 GB", ["alpha:ollama:north:8b", "alpha:ollama:ember:4b"], 1, 1, 1, 2, ["note", "versions"]]),
     "Ollama в своей строке: выключатель, память, модели с кнопками — прежним рисунком. У движка, который запускает Караван, такой части нет"),

    ("servers_of_two_engines", "", visit("""await v.machines(); await v.unfold("E26"); await v.unfold("E27"); const names = (number) => v.row(number).querySelectorAll(".es-name").map(seen); return [names("E26"), names("E27"), v.row("E27").querySelectorAll('[data-t="engine-model"]').map((one) => one.dataset.tId)]; """,
                                         '''engines: { ...ROWS(), lmstudio: { name: "LM Studio", facts: { jobs: [] }, cell: true, bare: [["E27", 0]], versions: [], builds: [],
        server: { kind: "lmstudio", label: "LM Studio", port: 1234, state: "ok", controls: ["stop"], models: [{ name: "delta:2b", loaded: false }] } } }'''),
     said([["Ollama"], ["LM Studio"], ["alpha:lmstudio:delta:2b"]]), "На машине два таких движка: в строке каждого — только его сервер и модели"),

    ("server_for_a_viewer", "", visit("""await v.machines(); await v.unfold("E26"); const part = v.row("E26").hit('[data-t-id="server:alpha"]'); return [part.querySelectorAll("button").length, seen(part.hit(".es-name")), part.querySelectorAll('[data-t="engine-model"]').length]; """,
                                      'engines: ROWS(), role: "viewer"'), said([0, "Ollama", 2]), "Не администратор видит сервер и модели без единой кнопки"),

    ("server_beat", "", visit("""await v.unfold("E26"); await v.machines(); const lever = () => v.doc.hit(".fr-switch"), first = lever(), out = []; first.focus(); v.caravan.engines.ollama.server.ramBytes = 3 * 1024 ** 3; const asked = v.caravan.calls.length; await v.beat(); out.push(v.caravan.calls.slice(asked).map(([, path]) => path), lever() === first, v.doc.activeElement === first, seen(v.doc.hit("[data-live-engine-ram]")));
        v.caravan.serve({ kind: "ollama" }, "stopped"); await v.beat(); out.push(lever().getAttribute("aria-checked"), v.doc.activeElement.dataset.enginesFocus); await v.unfold("E26"); let drawn = 0; const { html } = v.page.idsView; v.page.idsView.html = () => { drawn++; return html.call(v.page.idsView); }; await v.beat(); drawn = 0; await v.beat(); return [...out, drawn]; """),
     said([["/api/topology"], True, True, "RAM 3.0 GB", "false", "engine-ids-toggle:E26", 0]), "Опрос читает одну картину машин и обновляет раскрытую полку на месте: выключатель под мышью тот же, клавиатура на нём. Сервер остановился сам — выключатель другой, клавиатура на стрелке строки. Полки не видно — опрос ничего не рисует"),

    ("server_acts", "", visit("""await v.machines(); await v.unfold("E26"); const press = async (hook) => { ASKED.length = 0; await v.pressed(`[data-t="${hook}"]`); return [v.calls.at(-1), ASKED[0]?.[1] ?? null]; }, out = [await press("node-engine-unload"), await press("node-engine-delete"), await press("engine-model-reserve"), await press("node-engine-stop")];
        out.push(seen(v.doc.hit(".node-engine-state")), await press("node-engine-start"), v.doc.querySelectorAll('[data-t="node-engine-stop"]').length); return out; """),
     said([[["engines/unload", {"hostId": "alpha", "kind": "ollama", "model": "north:8b"}], "выгрузить"], [["engines/delete", {"hostId": "alpha", "kind": "ollama", "model": "north:8b"}], "удалить"], [["topology/server-slot/add", {"hostId": "alpha", "engine": "ollama", "model": "ember:4b"}], None],
           [["engines/stop", {"hostId": "alpha", "kind": "ollama"}], "остановить"], "Остановлен — тумблер запустит его сервер снова.", [["engines/start", {"hostId": "alpha", "kind": "ollama"}], None], 1]),
     "Выключатель, «Выгрузить», «Удалить», «+» — прежние действия. Ответ сразу виден в строке"),

    ("server_expose", "", visit("""await v.machines(); await v.unfold("E26"); const { fetch } = globalThis; let answer; globalThis.fetch = (...asked) => new Promise((done) => { answer = () => done(fetch(...asked)); });
        await v.pressed('[data-t="node-engine-expose"]'); const held = v.doc.hit('[data-t="node-engine-expose"]').disabled; globalThis.fetch = fetch; answer(); await settle(); return [held, v.calls]; """, 'engines: ROWS(), before: (c) => { Object.assign(c.engines.ollama.server.models[1], { exposed: true, outputId: "o-1" }); }'),
     said([True, [["engine-outputs/expose", {"hostId": "alpha", "kind": "ollama", "model": "ember:4b", "exposed": False}]]]), "Модель, выведенную прямо на маршрутизатор, снимает прежний выключатель. Пока идёт запрос, он выключен"),

    ("server_nowhere", "", visit("""await v.unfold("E26"); const says = () => v.part("E26", "server"), out = [says()]; v.caravan.refuse["/api/topology"] = { error: "HTTP 502", status: 502 }; await v.machines(); out.push(says()); delete v.caravan.refuse["/api/topology"];
        await v.beat(); out.push(v.parts("E26")); delete v.caravan.engines.ollama.server; await v.beat(); out.push(says()); v.caravan.picture = () => ({ nodes: [] }); await v.beat(); out.push(says());
        v.caravan.picture = () => ({ nodes: [{ id: "alpha", name: "alpha-pc", engines: [], servers: [{ slotConfig: { RUNNER: "ollama", ENGINE_MODEL: "north:8b" } }] }] }); await v.beat(); return [...out, v.parts("E26"), seen(v.row("E26").hit('[data-t="node-engine-missing"]'))]; """),
     said(["Движки машин Читаются движки машин…", "Движки машин Не удалось прочитать машины. HTTP 502", ["note", "server:alpha"], "Движки машин Машина не сообщает об этом движке.", "Движки машин Машин пока нет", ["note", "server:alpha"],
           "ollama: скаут этой машины его не сообщает — его сборки не запустятся"]), "Машины читаются, не прочитались, молчат о движке, машин нет — у каждого случая свои слова. Следующий удачный опрос всё показывает"),

    # ── the old address of the card
    ("asked_by_the_address", "", """await (async () => { const at = async (search) => { const v = new Visit(new MadeUpCaravan({ engines: ROWS() }), search); await v.page.load(); await settle(); const out = [v.opened, v.doc.brought.map((el) => el.dataset.tId)]; if (v.opened.length) { await v.unfold(v.opened[0]); await v.again(); out.push(v.opened); } return out; };
        return [await at("?engine=strata"), await at("?engine=ollama"), await at("?engine=nobody"), await at("?engine="), await at("")]; })()""",
     said([[["E7"], ["E7"], []], [["E26"], ["E26"], []], [[], []], [[], []], [[], []]]), "/engines?engine=… раскрывает первую строку движка и показывает её. Закрыли — больше не раскрывается. Движка нет — страница как обычно"),

    ("asked_before_the_table_was_read", "", """await (async () => { const v = new Visit(new MadeUpCaravan({ engines: ROWS() }), "?engine=strata"); v.caravan.refuse["/api/engine-ids"] = { error: "away", status: 502 }; await v.page.load(); delete v.caravan.refuse["/api/engine-ids"]; await v.again(); return v.opened; })()""",
     said(["E7"]), "Таблица прочиталась не с первого раза: строка из адреса всё равно раскрылась"),

    # ── what a row says in Arabic: the page goes from left to right, a sentence of its own language from right to left. The browser tells it by the first letter of
    # the sentence that is not in a `<bdi>`, or by the mark U+200F, where the sentence begins with a name.
    ("sentences_in_arabic", "", visit("""await v.machines(); await I.setLang("ar"); for (const number of v.numbers) await v.unfold(number); await v.act("edit", "E21");
        const bare = (el) => el.childNodes.map((one) => (one.tag === "bdi" ? "" : one.tag ? bare(one) : one.textContent)).join(""), LETTER = /[A-Za-z\\u0600-\\u06ff\\u200f]/;
        const said = v.doc.querySelectorAll(".engine-ids-detail p, .engine-version-why, dialog p").filter((el) => /[\\u0600-\\u06ff]/.test(el.textContent) && !el.children.some((one) => ["span", "code"].includes(one.tag)));
        const turned = said.filter((el) => el.getAttribute("dir") !== "auto" || /[A-Za-z]/.test(LETTER.exec(bare(el))?.[0] ?? "A")).map((el) => seen(el)); await I.setLang("ru"); return [said.length > 5, turned]; """,
                                      'engines: ROWS(), before: (c) => { c.silent = ["alpha"]; Object.assign(c.engines.strata.versions[0], { state: "failed", error: "exit 1" }); }'), said([True, []]),
     "По-арабски каждая фраза раскрытой строки и окна «Изменить…» читается справа налево, и та, что начинается с имени машины"),

    # ── who sees what
    ("row_for_a_viewer", "", visit("""for (const number of ["E7", "E21", "E8", "E28", "E25"]) await v.unfold(number); const details = v.doc.querySelectorAll('[data-t="engine-ids-detail"]');
        return [details.length, details.map((one) => one.querySelectorAll("button").length), v.versions("E8")[0], v.part("E21", "note"), v.foot("E25"), v.row("E28").querySelectorAll("pre").length]; """, 'engines: ROWS(), role: "viewer"'),
     said([5, [0] * 5, ["> v0.2.13.1", "E8", "без сборок", "917 МиБ", None], "Заметка о движке Main engine of the day. Takes the whole card.", "В каталоге, не добавлен в караван", 1]), "Не администратор видит заметку, версии и строку запуска, и ни одной кнопки записи"),
]


if __name__ == "__main__":
    sys.exit(run("test_js_engine_row", ".probe_engine_row.tmp.mjs", PREAMBLE, PINS, stubs="dialogs"))
