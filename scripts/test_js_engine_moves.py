#!/usr/bin/env python3
"""The strip over the engine IDs of /engines: which engine has builds on an old version, what came of the last move, what can be deleted (issue #760).

The real page runs in Node over a made-up caravan with the shape of the live one of 2026-12-23 (_js_engine_moves.mjs): the same versions, engine IDs and
numbers of builds, under made-up names. The pins read what a person sees — the words of a line, its buttons, its colour — and what a press sends. The order of
the versions is the page's own (version-order.js); what stands where is the controller's answer. The two windows are read by
test_js_engine_move_windows.py, the widths, the keys and the colours by the real browser (scripts/test_js_engine_moves_chrome.py).

Run: python3 scripts/test_js_engine_moves.py
"""
import json
import sys

from _js_engines_page import PREAMBLE
from _js_pins import run as js_run

MOVE, REST, OLD, BACK, TAKE, AGAIN = "Перевести сборки…", "Перевести остальные…", "Удалить старые версии…", "Вернуть", "Принять команды", "Повторить"
BASALT = ["Basalt: 3 сборки на 0.8.0, а уже стоит 0.10.0", [MOVE, OLD], "warn"]
IK = ["ik_llama.cpp: 2 сборки на версиях 22.12 и t0002, а уже стоит 23.12", [MOVE], "warn"]
STRATA = ["Strata: старые версии v0.2.28, v0.2.24 и v0.2.19 без сборок, занимают 2,6 ГиБ", [OLD], "warn"]
MOVED = "Basalt: 3 сборки переведены на 0.10.0. Запустились: "
OFF = " (выкл)"
READING = "Читаю, на каких версиях стоят сборки…"
# Why a build whose setting its old engine ID takes no more cannot go back: the setting is deleted, or takes another value by now.
VALUE_GONE = "настройки, которую снял перевод, больше нет, её значение было «q8_0»"
NOT_TAKEN = "у 0.8.0 настройка «KV type» не принимает значение «q8_0»"


def said(value):
    return json.dumps(value, ensure_ascii=False)


PINS = [
    ("three_lines", "", "(await Visit.open()).lines", said([BASALT, IK, STRATA]),
     "Расклад 23.12.2026: ровно три строки по имени движка с числами макета. У transcribe.cpp новая версия без айдишника, у llama.cpp и PrismML от старых остались только записи"),

    # ── what came of a move
    ("moved_then_started", "", """await (async () => { const v = await Visit.open(), seen = []; await v.moved("basalt"); seen.push(v.says("basalt"));
        v.caravan.start("basalt", { only: ["north-7b"] }); await v.again(); seen.push(v.words("basalt"));
        v.caravan.start("basalt"); await v.again(); seen.push(v.words("basalt")); return seen; })()""",
     said([[MOVED + "0 из 3", [BACK, OLD], "good"], MOVED + "1 из 3", MOVED + "3 из 3"]),
     "После перевода строка зелёная и считает, сколько сборок запустилось на новой версии"),

    ("fresh_version_of_44", "", """await (async () => { const v = await Visit.open({ before: (c) => { c.arrives("llama-server", "v1.1.2", ["E37", 77, { offers: 76 }], 671088640);
        for (const name of ["gale-07", "gale-31"]) c.lost[name] = [{ alias: "cache-type", name: "Тип KV-кэша", value: "q8_0", known: false }]; } });
        const seen = [v.says("llama-server")]; await v.press("offers", "llama-server"); seen.push(v.calls);
        v.page.idWindows.close?.(); v.caravan.id(v.caravan.engines["llama-server"], "E37").offers = 0; await v.again(); seen.push(v.says("llama-server"));
        await v.moved("llama-server"); seen.push(v.says("llama-server")); return seen; })()""",
     said([["llama.cpp: 44 сборки на v1.1.1, а уже стоит v1.1.2. Агент предложил 76 команд", [TAKE], "warn"],
           [["engine-ids/commands/preview", {"number": "E37", "rowId": "r-E37", "from": "offers"}]],
           ["llama.cpp: 44 сборки на v1.1.1, а уже стоит v1.1.2", [MOVE], "warn"],
           ["llama.cpp: 42 сборки переведены на v1.1.2. Запустились: 0 из 42. На v1.1.1 ещё 2", [BACK, REST], "good"]]),
     "Новая версия с командами агента: сначала «Принять команды», потом перевод; перевели не все — строка говорит, сколько осталось"),

    ("one_first_then_the_rest", "", """await (async () => { const v = await Visit.open(), seen = []; await v.moved("basalt", null, ["north-7b"]); v.caravan.start("basalt"); await v.again(); seen.push(v.says("basalt"));
        await v.moved("basalt"); seen.push(v.words("basalt")); await v.press("back", "basalt"); return [...seen, v.calls.at(-1), v.words("basalt")]; })()""",
     said([["Basalt: 1 сборка переведена на 0.10.0. Запустились: 1 из 1. На 0.8.0 ещё 2", [BACK, REST, OLD], "good"], MOVED + "1 из 3",
           ["engine-moves/back", {"engine": "basalt", "at": 1766484242, "cells": ["c330a", "c331a", "c332a"]}], BASALT[0]]),
     "Одну сборку перевели для пробы, потом остальные: для Каравана это один перевод. Строка считает все три, «Вернуть» возвращает все три"),

    ("one_did_not_start", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.start("basalt", { fell: ["c332a"] });
        v.caravan.engines.basalt.last.builds[2].state = "failed"; v.caravan.engines.basalt.last.builds[2].why = { error: "exit 1" }; await v.again();
        const seen = [v.says("basalt"), v.line("basalt").hit(".engine-moves-words").getAttribute("title")];
        await v.press("failed", "basalt"); seen.push(v.calls.at(-1), v.says("basalt")); return seen; })()""",
     said([["Basalt: на 0.10.0 запустились 2 из 3. Не запустилась: harbor-12b (c332a)", ["Вернуть её на 0.8.0", "Вернуть все"], "bad"], "harbor-12b (c332a): exit 1",
           ["engine-moves/back", {"engine": "basalt", "at": 1766484241, "cells": ["c332a"]}],
           ["Basalt: 2 сборки переведены на 0.10.0. Запустились: 2 из 2. На 0.8.0 ещё 1", [BACK, REST, OLD], "good"]]),
     "Одна не запустилась: строка красная, называет сборку, удаления не предлагает; «Вернуть её» возвращает только её"),

    ("several_did_not_start", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt");
        for (const at of [1, 2]) Object.assign(v.caravan.engines.basalt.last.builds[at], { state: "failed", why: { error: "exit 1" } }); await v.again();
        const seen = [v.says("basalt")]; await v.press("back", "basalt"); return [...seen, v.calls.at(-1), v.says("basalt")]; })()""",
     said([["Basalt: на 0.10.0 запустилось 0 из 3. Не запустились: harbor-12b (c331a) и harbor-12b (c332a)", ["Вернуть их", "Вернуть все"], "bad"],
           ["engine-moves/back", {"engine": "basalt", "at": 1766484241, "cells": ["c330a", "c331a", "c332a"]}], BASALT]),
     "Не запустились две: обе названы, «Вернуть все» возвращает все три, и строка снова предлагает перевод"),

    ("many_names", "", """await (async () => { const v = await Visit.open({ before: (c) => c.arrives("llama-server", "v1.1.2", ["E37", 77], 1) }); await v.moved("llama-server");
        for (const moved of v.caravan.engines["llama-server"].last.builds.slice(0, 7)) Object.assign(moved, { state: "failed", why: { error: "exit 1" } }); await v.again();
        const seen = [v.words("llama-server")]; v.caravan.engines["llama-server"].last.builds.slice(4, 7).forEach((moved) => { moved.state = "waits"; }); await v.again();
        return [...seen, v.words("llama-server")]; })()""",
     said(["llama.cpp: на v1.1.2 запустилось 0 из 44. Не запустились: gale-01, gale-02, gale-03 и ещё 4",
           "llama.cpp: на v1.1.2 запустилось 0 из 44. Не запустились: gale-01, gale-02, gale-03 и gale-04"]),
     "Много имён: три первых и сколько ещё; одно лишнее имя не прячут за «ещё 1»"),

    ("moved_since_by_hand", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.build("basalt", "north-7b").on = "E22";
        v.caravan.engines.basalt.versions.find((one) => one.version === "0.8.0").ids = []; await v.again(); const seen = [v.says("basalt")];
        await v.press("close", "basalt"); return [...seen, v.calls.at(-1), v.words("basalt")]; })()""",
     said([["Basalt: 2 сборки переведены на 0.10.0. Запустились: 0 из 2. На 0.6.0 ещё 1. После перевода сменили айдишник: north-7b. harbor-12b (c331a) и harbor-12b (c332a): айдишника Basalt 0.8.0 больше нет, возвращать некуда",
            [REST, OLD], "good"], ["engine-moves/strip", {"engine": "basalt", "close": 1}], "Basalt: 1 сборка на 0.6.0, а уже стоит 0.10.0"]),
     "Кого переставили руками, того строка не считает и называет; чью прежнюю строку удалили, говорит, что вернуть некуда. «✕» убирает итог"),

    ("a_setting_that_cannot_come_back", "", """await (async () => { const v = await Visit.open(), stuck = (key, params) => ({ error: "x", key, params }), out = []; await v.moved("basalt"); v.caravan.stuck.c331a = stuck("engineMoveValueGone", { value: "q8_0" });
        await v.again(); out.push(v.says("basalt")); v.caravan.stuck.c332a = stuck("engineMoveNotTaken", { version: "0.8.0", name: "KV type", value: "q8_0" }); await v.again(); out.push(v.says("basalt")); v.caravan.stuck.c330a = v.caravan.stuck.c331a; await v.again();
        out.push(v.says("basalt")); v.caravan.stuck = { c330a: v.caravan.stuck.c330a }; await v.again(); await v.press("back", "basalt"); return [...out, v.calls.at(-1)[1].cells, v.says("basalt")]; })()""",
     said([[MOVED + "0 из 3. harbor-12b (c331a): " + VALUE_GONE, ["Вернуть 2 сборки", OLD], "good"], [MOVED + "0 из 3. harbor-12b (c331a): " + VALUE_GONE + ". harbor-12b (c332a): " + NOT_TAKEN, ["Вернуть 1 сборку", OLD], "good"],
           [MOVED + "0 из 3. north-7b и harbor-12b (c331a): " + VALUE_GONE + ". harbor-12b (c332a): " + NOT_TAKEN, [OLD], "good"], ["c331a", "c332a"],
           ["Basalt: 1 сборка переведена на 0.10.0. Запустились: 0 из 1. На 0.8.0 ещё 2. north-7b: " + VALUE_GONE, [REST, OLD], "good"]]),
     "Прежний айдишник больше не примет настройку сборки: «Вернуть» её не считает, вернуть некого — кнопки нет, и строка говорит почему"),

    ("some_were_skipped", "", """await (async () => { const v = await Visit.open(), { basalt } = v.caravan.engines; await v.moved("basalt"); basalt.builds = basalt.builds.filter((build) => build.cellId !== "c331a"); v.caravan.stuck.c330a = { error: "x", key: "engineMoveValueGone", params: { value: "q8_0" } };
        const answers = () => v.line("basalt").querySelectorAll(".engine-moves-answer").map((p) => seen(p)), out = [], later = v.hold("engine-moves"); await v.press("back", "basalt"); out.push(v.calls[0][1].cells, v.words("basalt"), answers()); await later(); await v.again(); out.push(answers().length);
        v.caravan.start("basalt"); await v.clock.tick(); return [...out, v.words("basalt"), answers()]; })()""",
     said([["c330a", "c331a", "c332a"], "Basalt: 1 сборка переведена на 0.10.0. Запустились: 0 из 1. На 0.8.0 ещё 1. north-7b: " + VALUE_GONE, ["Сборка harbor-12b (c331a) удалена."], 1,
           "Basalt: 1 сборка переведена на 0.10.0. Запустились: 1 из 1. На 0.8.0 ещё 1. north-7b: " + VALUE_GONE, []]),
     "Пока строка стояла, одну сборку удалили, у другой удалили настройку. Возврат пропустил обе: каждая названа один раз. Сборка запустилась — ответ на нажатие ушёл"),

    ("skipped_and_no_move_left", "", """await (async () => { const v = await Visit.open(); await v.moved("ik-llama-cpp"); v.caravan.build("ik-llama-cpp", "quartz-9b").on = "E30"; v.caravan.build("ik-llama-cpp", "quartz-20b").on = "E30"; await v.press("back", "ik-llama-cpp");
        return [v.words("ik-llama-cpp"), v.line("ik-llama-cpp").querySelectorAll(".engine-moves-answer").map((p) => seen(p))]; })()""",
     said(["ik_llama.cpp: 2 сборки на t0002, а уже стоит 23.12", ["Сборку quartz-9b уже перевели на другой айдишник. Сборку quartz-20b уже перевели на другой айдишник."]]),
     "Сборки переставили руками, пока стояла прежняя строка: возврат никого не вернул. Новая строка о переводе уже не говорит, и ответ на нажатие называет каждую один раз"),

    ("skipped_and_named_by_the_line", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.build("basalt", "c330a").on = "E22"; v.caravan.stuck.c331a = { error: "x", key: "engineMoveValueGone", params: { value: "q8_0" } };
        await v.press("back", "basalt"); return [v.words("basalt"), v.line("basalt").querySelectorAll(".engine-moves-answer").map((p) => seen(p))]; })()""",
     said(["Basalt: 1 сборка переведена на 0.10.0. Запустились: 0 из 1. На 0.8.0 и 0.6.0 ещё 2. После перевода сменили айдишник: north-7b. harbor-12b (c331a): " + VALUE_GONE, []]),
     "Одну сборку переставили руками, у другой удалили настройку: возврат пропустил обе, и строка называет их сама. Под строкой их имена не повторены"),

    ("skipped_under_another_line", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.build("basalt", "c330a").on = "E22"; v.caravan.remove({ engine: "basalt", versions: [{ version: "0.8.0" }] }); v.caravan.removed("basalt");
        await v.press("back", "basalt"); return [v.words("basalt"), v.line("basalt").querySelectorAll(".engine-moves-answer").map((p) => seen(p))]; })()""",
     said(["Basalt: 1 сборка на 0.6.0, а уже стоит 0.10.0. Версия 0.8.0 удалена", ["Сборку north-7b уже перевели на другой айдишник. harbor-12b (c331a): айдишника Basalt 0.8.0 больше нет, возвращать некуда"
           " harbor-12b (c332a): айдишника Basalt 0.8.0 больше нет, возвращать некуда"]]),
     "Пока строка стояла, версию удалили, а одну сборку переставили руками: строка говорит уже о другом, и ответ на нажатие называет всех, кто не вернулся"),

    ("a_build_of_no_name", "", """await (async () => { const v = await Visit.open({ before: (c) => { c.build("basalt", "north-7b").name = null; } }); await v.moved("basalt"); v.caravan.start("basalt", { fell: [null] }); await v.again();
        return v.words("basalt"); })()""", said("Basalt: на 0.10.0 запустились 2 из 3. Не запустилась: c330a"), "У сборки нет ни имени, ни модели: строка называет её ячейкой"),

    ("all_put_elsewhere", "", """await (async () => { const v = await Visit.open(); await v.moved("ik-llama-cpp"); v.caravan.build("ik-llama-cpp", "quartz-9b").on = "E30"; v.caravan.build("ik-llama-cpp", "quartz-20b").on = "E29";
        await v.again(); return v.says("ik-llama-cpp"); })()""", said(IK), "Все переведённые сборки вернули руками: строка не считает «0 сборок», а снова предлагает перевод"),

    ("who_can_go_back", "", """await (async () => { const visit = async (engine, change, fell, before = null) => { const v = await Visit.open({ before }); await v.moved(engine); change(v.caravan.engines[engine]);
            for (const at of fell) Object.assign(v.caravan.engines[engine].last.builds[at], { state: "failed", why: { error: "exit 1" } }); await v.again(); return v.says(engine); },
          none = (one, version) => { one.versions.find((each) => each.version === version).ids = []; };
        return [await visit("basalt", (one) => none(one, "0.8.0"), [0]), await visit("ik-llama-cpp", () => {}, [0, 1]), await visit("basalt", (one) => none(one, "0.6.0"), [0], (c) => { c.build("basalt", "delta-4b").on = "E22"; })]; })()""",
     said([["Basalt: на 0.10.0 запустилось 0 из 3. Не запустилась: north-7b. north-7b, harbor-12b (c331a) и harbor-12b (c332a): айдишника Basalt 0.8.0 больше нет, возвращать некуда", [], "bad"],
           ["ik_llama.cpp: на 23.12 запустилось 0 из 2. Не запустились: quartz-9b и quartz-20b", ["Вернуть их"], "bad"],
           ["Basalt: на 0.10.0 запустилось 0 из 4. Не запустилась: north-7b. delta-4b: айдишника Basalt 0.6.0 больше нет, возвращать некуда", ["Вернуть её на 0.8.0", "Вернуть 3 сборки"], "bad"]]),
     "Кнопки возврата после падения: возвращать некуда — их нет, упали все — второй кнопки нет, одной вернуться некуда — на кнопке число остальных"),

    ("back_asks_for_those_who_can", "", """await (async () => { const v = await Visit.open(), one = v.caravan.engines["ik-llama-cpp"]; await v.moved("ik-llama-cpp"); one.versions.find((each) => each.version === "2026-12-22-1a2b3c4").ids = [];
        for (const moved of one.last.builds) Object.assign(moved, { state: "failed", why: { error: "exit 1" } }); await v.again(); await v.press("failed", "ik-llama-cpp"); return [v.calls.at(-1)[1].cells, v.says("ik-llama-cpp")]; })()""",
     said([["c300a"], ["ik_llama.cpp: на 23.12 запустилось 0 из 1. Не запустилась: quartz-20b. quartz-20b: айдишника ik_llama.cpp 2026-12-22-1a2b3c4 больше нет, возвращать некуда", [], "bad"]]),
     "Упали две, а вернуться может одна: нажатие просит вернуть только её"),

    ("rest_has_nowhere_to_go", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt", null, ["north-7b"]); for (const one of v.caravan.engines.basalt.versions) one.bytes = 0; await v.again(); return v.says("basalt"); })()""",
     said(["Basalt: 1 сборка переведена на 0.10.0. Запустились: 0 из 1. На 0.8.0 ещё 2", [BACK], "good"]), "Машина ещё не сказала, какие папки на ней стоят: переводить остальные не на что, и кнопки нет"),

    ("rest_is_not_called_to_a_deleted_version", "", """await (async () => { const v = await Visit.open(), { basalt } = v.caravan.engines, on = basalt.versions.find((one) => one.version === "0.10.0"); await v.moved("basalt", null, ["north-7b"]);
        const out = [v.says("basalt")]; on.bytes = 0; await v.again(); out.push(v.says("basalt")); on.bytes = 1048576; on.ids = []; await v.again(); out.push(v.says("basalt")); basalt.versions = basalt.versions.filter((one) => one !== on); await v.again(); return [...out, v.says("basalt")]; })()""",
     said([["Basalt: 1 сборка переведена на 0.10.0. Запустились: 0 из 1. На 0.8.0 ещё 2", [BACK, REST, OLD], "good"], *[["Basalt: 1 сборка переведена на 0.10.0. Запустились: 0 из 1. На 0.8.0 ещё 2", [BACK, OLD], "good"]] * 3]),
     "Версию, куда переводили, удалили с машин, или у неё не осталось айдишника: полоса больше не предлагает перевести туда остальные, хотя есть другая целая версия"),

    # ── the deletion
    ("versions_go_one_by_one", "", """await (async () => { const v = await Visit.open(), seen = [], body = (...names) => ({ engine: "basalt", versions: names.map((version) => ({ version })) }), done = () => v.line("basalt").querySelectorAll(".engine-moves-words svg").length;
        await v.moved("basalt"); seen.push(done()); v.caravan.start("basalt"); v.caravan.remove(body("0.8.0", "0.6.0")); await v.again(); seen.push(v.says("basalt"), done(), v.line("basalt").querySelectorAll("button").every((b) => b.disabled));
        v.caravan.removed("basalt"); await v.again(); seen.push(v.words("basalt")); v.caravan.removed("basalt"); await v.again(); seen.push(v.says("basalt"), done());
        await v.press("close", "basalt"); return [...seen, v.says("basalt")]; })()""",
     said([1, ["Basalt: удаляю 0.8.0…", [BACK + OFF, OLD + OFF], "good"], 0, True, "Basalt: удаляю 0.6.0…", ["Basalt: версии 0.8.0 и 0.6.0 удалены, занимали 638 МиБ", [], "good"], 1, None]),
     "Версии уходят по одной: строка говорит, какая уходит, кнопки выключены, «✓» нет — дело ещё идёт; удалены обе — строка называет их и размер, «✓» на месте"),

    ("one_of_two_is_gone", "", """await (async () => { const v = await Visit.open(); v.caravan.remove({ engine: "basalt", versions: [{ version: "0.6.0" }] }); v.caravan.removed("basalt"); await v.again();
        const seen = [v.says("basalt")]; await v.moved("ik-llama-cpp"); v.caravan.start("ik-llama-cpp", { only: ["quartz-20b"] });
        v.caravan.remove({ engine: "ik-llama-cpp", versions: [{ version: "2026-12-22-1a2b3c4" }] }); v.caravan.removed("ik-llama-cpp"); await v.again(); seen.push(v.says("ik-llama-cpp"));
        await v.press("back", "ik-llama-cpp"); return [...seen, v.calls.at(-1)[1].cells, v.says("ik-llama-cpp")]; })()""",
     said([["Basalt: 3 сборки на 0.8.0, а уже стоит 0.10.0. Версия 0.6.0 удалена", [MOVE], "warn"],
           ["ik_llama.cpp: 2 сборки переведены на 23.12. Запустились: 1 из 2. Версия 22.12 удалена", ["Вернуть 1 сборку", OLD], "good"], ["c300a"],
           ["ik_llama.cpp: 1 сборка на t0002, а уже стоит 23.12. Версия 22.12 удалена", [MOVE], "warn"]]),
     "Удалили не все: строка добавляет, какой версии нет; «Вернуть» считает только тех, кому есть куда вернуться"),

    ("the_machine_refused", "", """await (async () => { const v = await Visit.open(), silent = { error: "alpha-pc does not answer: timed out", key: "engineMachineSilent", params: { host: "alpha-pc" } };
        await v.moved("basalt"); v.caravan.start("basalt"); v.caravan.remove({ engine: "basalt", versions: [{ version: "0.8.0" }, { version: "0.6.0" }] }); v.caravan.removed("basalt", silent); await v.again();
        const seen = [v.words("basalt")]; v.caravan.removed("basalt"); await v.again(); seen.push(v.says("basalt")); await v.press("retry", "basalt"); return [...seen, v.calls.at(-1), v.words("basalt")]; })()""",
     said(["Basalt: удаляю 0.6.0…", [MOVED + "3 из 3. Версия 0.6.0 удалена. 0.8.0 не удалена: alpha-pc не отвечает", [AGAIN, BACK, OLD], "bad"],
           ["engine-moves/remove", {"engine": "basalt", "versions": [{"version": "0.8.0", "rowIds": ["r-E33"]}]}], "Basalt: удаляю 0.8.0…"]),
     "Машина отказала: версия осталась, строка называет машину и причину, «Повторить» просит удалить её снова вместе с её айдишниками"),

    ("tried_again", "", """await (async () => { const v = await Visit.open(), silent = { error: "alpha-pc does not answer: timed out", key: "engineMachineSilent", params: { host: "alpha-pc" } }, { strata } = v.caravan.engines, last = () => v.calls.at(-1);
        v.caravan.remove({ engine: "strata", versions: [{ version: "v0.2.28" }] }); v.caravan.removed("strata", silent); await v.again(); await v.press("retry", "strata"); const out = [last()];
        v.caravan.removed("strata", silent); strata.versions = strata.versions.filter((one) => one.version !== "v0.2.28"); await v.again(); out.push(v.words("strata")); await v.press("retry", "strata"); return [...out, last(), v.words("strata")]; })()""",
     said([["engine-moves/remove", {"engine": "strata", "versions": [{"version": "v0.2.28", "rowIds": ["r-E7"]}]}],
           "Strata: старые версии v0.2.24 и v0.2.19 без сборок, занимают 840 МиБ. v0.2.28 не удалена: alpha-pc не отвечает", ["engine-moves/strip", {"engine": "strata", "close": 4}],
           "Strata: старые версии v0.2.24 и v0.2.19 без сборок, занимают 840 МиБ"]),
     "«Повторить» просит только ту версию, что осталась, а не все старые; её уже удалил кто-то другой — удалять нечего, и строка просто убирает прошлый отказ"),

    ("one_main_button", "", """await (async () => { const v = await Visit.open(), kinds = () => v.line("basalt").querySelectorAll(".engine-moves-acts button").map((b) => [seen(b), b.getAttribute("class")]), out = [kinds()];
        v.caravan.remove({ engine: "basalt", versions: [{ version: "0.6.0" }] }); v.caravan.removed("basalt", { error: "alpha-pc does not answer: timed out", key: "engineMachineSilent", params: { host: "alpha-pc" } }); await v.again(); return [...out, kinds()]; })()""",
     said([[[MOVE, "ui-btn ui-btn--main"], [OLD, "ui-btn ui-btn--danger"]], [[AGAIN, "ui-btn ui-btn--main"], [MOVE, "ui-btn"], [OLD, "ui-btn ui-btn--danger"]]]),
     "Главная кнопка у строки одна: рядом с «Повторить» перевод становится обычной. Удаление всегда красное"),

    ("a_deletion_between_two_versions", "", """await (async () => { const v = await Visit.open(); v.caravan.remove({ engine: "basalt", versions: [{ version: "0.6.0" }] }); v.caravan.engines.basalt.going = "soon"; await v.again(); return v.says("basalt"); })()""",
     said(["Basalt: удаляю 0.6.0…", [MOVE + OFF, OLD + OFF], "warn"]), "Удаление началось, а до версии ещё не дошло: строка уже говорит, что она уходит, кнопки выключены"),

    ("nothing_of_a_size", "", """await (async () => { const v = await Visit.open(); v.caravan.remove({ engine: "prism", versions: [{ version: "prism-b10743-adfffbe" }] }); v.caravan.removed("prism"); await v.again(); const out = [v.says("prism")];
        await v.press("hide", "strata"); v.caravan.remove({ engine: "strata", versions: [{ version: "v0.2.28" }] }); v.caravan.removed("strata", { error: "alpha-pc does not answer: timed out", key: "engineMachineSilent", params: { host: "alpha-pc" } }); await v.again(); return [...out, v.says("strata")]; })()""",
     said([["PrismML: версия prism-b10743-adfffbe удалена", [], "good"], ["Strata. v0.2.28 не удалена: alpha-pc не отвечает", [AGAIN], "bad"]]),
     "Удалили айдишник без папки: размера в строке нет. Предложение скрыто, а машина отказала: строка говорит только об отказе"),

    ("both_stay_for_one_reason", "", """await (async () => { const v = await Visit.open(); v.caravan.remove({ engine: "strata", versions: [{ version: "v0.2.28" }, { version: "v0.2.24" }] }); v.caravan.engines.strata.going = ""; await v.again(); const seen = [v.says("strata")];
        const why = "a cell runs from this version", say = async (said) => { v.caravan.engines.strata.removal.left.forEach((left) => { left.why = said; }); await v.again(); seen.push(v.words("strata").split(". ").slice(1).join(". ")); };
        await say({ error: `alpha-pc: ${why}`, key: "engineMachineRefused", params: { host: "alpha-pc", why } }); await say({ error: `alpha-pc: ${why}` }); return seen; })()""",
     said([["Strata: старые версии v0.2.28, v0.2.24 и v0.2.19 без сборок, занимают 2,6 ГиБ. v0.2.28 и v0.2.24 не удалены: удаление прервалось", [AGAIN, OLD], "bad"],
           "v0.2.28 и v0.2.24 не удалены: alpha-pc не удаляет папку. Ответ машины: a cell runs from this version", "v0.2.28 и v0.2.24 не удалены: alpha-pc: a cell runs from this version"]),
     "Караван перезапустился посреди удаления: обе версии названы одной причиной; машина отказала сама — строка говорит это на языке страницы и даёт её слова; отказ без перевода стоит как есть"),

    ("all_of_strata", "", """await (async () => { const v = await Visit.open(); v.caravan.remove({ engine: "strata", versions: ["v0.2.28", "v0.2.24", "v0.2.19"].map((version) => ({ version })) });
        for (let i = 0; i < 3; i++) v.caravan.removed("strata"); await v.again(); return v.says("strata"); })()""",
     said(["Strata: версии v0.2.28, v0.2.24 и v0.2.19 удалены, занимали 2,6 ГиБ", [], "good"]), "Удалили все старые версии Strata, и ту, у которой не было айдишника, и ту, у которой не было папки"),

    # ── the new version and the old ones
    ("which_is_new", "", """await (async () => { const newest = (...more) => Visit.open({ before: (c) => { c.engines.basalt.versions[0].ids[0].number && more.forEach((f) => f(c.engines.basalt)); } }).then((v) => v.words("basalt"));
        const top = (one) => one.versions.find((v) => v.version === "0.10.0");
        return [await newest((one) => { top(one).ids[0].refusal = "unreviewed"; }), await newest((one) => { top(one).state = "interrupted"; }), await newest((one) => { top(one).bytes = 0; }), await newest((one) => { top(one).ids = []; one.builds = one.builds.filter((b) => b.on !== "E21"); }),
                await newest((one) => { one.versions.find((v) => v.version === "0.8.0").ids.push({ number: "E40", rowId: "r-E40", commands: 6, name: null, offers: 0, refusal: null }); one.builds[0].on = "E40"; })]; })()""",
     said(["Basalt: старая версия 0.6.0 без сборок, занимает 291 МиБ"] * 4 + ["Basalt: 3 сборки на 0.8.0, а уже стоит 0.10.0"]),
     "Новая — самая новая из тех, на которых сборка запустится: переходник проверен, папка целая и на машине, айдишник есть. Два айдишника одной версии друг для друга не старые"),

    ("who_holds_an_old_one", "", """await (async () => { const at = async (change) => (await Visit.open({ before: (c) => change(c.engines) })).says("strata"), old = (e, version) => e.strata.versions.find((v) => v.version === version);
        return [await at((e) => { old(e, "v0.2.28").named = [{ number: "E2", builds: [], places: [{ kind: "line", name: null }] }]; }), await at((e) => { old(e, "v0.2.28").named = old(e, "v0.2.24").named = [{ number: null, builds: [{ cellId: "c1", name: "dune-8b", hostId: "alpha", running: false }], places: [{ kind: "field", name: "ENV" }] }]; })]; })()""",
     said([["Strata: старые версии v0.2.24 и v0.2.19 без сборок, занимают 840 МиБ", [OLD], "warn"], None]),
     "Версию, чью папку кто-то называет путём, строка свободной не считает; удалять нечего — строки нет"),

    ("ids_of_one_version", "", """await (async () => { const id = (number) => ({ number, rowId: `r-${number}`, commands: 77, name: null, offers: 0, refusal: null });
        const day = await Visit.open({ before: (c) => { const [one] = c.engines["ik-llama-cpp"].versions; one.version = "2026-12-23-1a2b3c4"; one.ids.push(id("E40")); } });
        const v = await Visit.open({ before: (c) => { c.arrives("llama-server", "v1.1.2", ["E37", 77, { offers: 76 }], 671088640); c.engines["llama-server"].versions.at(-1).ids.push(id("E38")); } });
        const out = [day.words("ik-llama-cpp"), v.says("llama-server")]; await v.press("open", "llama-server"); return [...out, v.choices.slice(0, 2)]; })()""",
     said(["ik_llama.cpp: 3 сборки на версиях 2026-12-23-5d6e7f8 и t0002, а уже стоит 2026-12-23-1a2b3c4", ["llama.cpp: 44 сборки на v1.1.1, а уже стоит v1.1.2", [MOVE], "warn"],
           ["× v1.1.2 · E37 · новая · ждут команды агента", "> v1.1.2 · E38 · новая"]]),
     "Две версии одного дня: новее та, чей айдишник завели позже всех. Два айдишника новой версии: переводят на тот, у которого агент не ждёт ответа"),

    ("sizes", "", """await (async () => { const at = async (more) => (await Visit.open({ before: ({ engines: { basalt } }) => { basalt.versions = basalt.versions.filter((one) => one.version !== "0.8.0"); for (const build of basalt.builds) build.on = "E21";
        Object.assign(basalt.versions[1], more); } })).says("basalt"); return [await at({ bytes: 1000 }), await at({ bytes: 0, beside: [{ ...MadeUpCaravan.HOST, online: true, state: "installed", bytes: 0 }] })]; })()""",
     said([["Basalt: старая версия 0.6.0 без сборок, занимает 1 МиБ", [OLD], "warn"], ["Basalt: старая версия 0.6.0 без сборок", [OLD], "warn"]]),
     "Самая малая папка занимает 1 МиБ, а не 0; размер не сказан — строка его не называет, а папку удалить можно"),

    ("a_build_with_no_id", "", """await (async () => { const v = await Visit.open({ before: (c) => { const all = c.movesOf.bind(c); c.movesOf = (engine, one) => { const answer = all(engine, one);
        if (engine === "basalt") answer.versions.forEach((each) => each.builds.forEach((b) => { if (b.name === "harbor-12b") b.number = null; })); return answer; }; } }); return v.words("basalt"); })()""",
     said("Basalt: 1 сборка на 0.8.0, а уже стоит 0.10.0"), "Сборка без айдишника держит версию, но переводить её неоткуда: в счёт перевода она не входит"),

    # ── put away
    ("put_away", "", """await (async () => { const v = await Visit.open(), hidden = () => v.doc.querySelectorAll('[data-t="engine-moves-hidden"]').map((b) => seen(b)), out = [hidden()];
        await v.press("hide", "basalt"); await v.press("hide", "strata"); out.push(v.calls, v.lines.map(([words]) => words.split(":")[0]), hidden());
        v.caravan.arrives("basalt", "0.11.0", ["E40"], 371872202); await v.again(); out.push(v.words("basalt"), hidden());
        await v.press("hidden", ""); out.push(v.calls.at(-1), v.words("strata"), hidden()); return out; })()""",
     said([[], [["engine-moves/strip", {"engine": "basalt", "hide": "0.10.0"}], ["engine-moves/strip", {"engine": "strata", "hide": "v0.2.33"}]], ["ik_llama.cpp"], ["Показать скрытое: 2"],
           "Basalt: 5 сборок на версиях 0.10.0 и 0.8.0, а уже стоит 0.11.0", ["Показать скрытое: 1"], ["engine-moves/strip", {"hide": None}], STRATA[0], []]),
     "«✕» у предложения прячет его до следующей новой версии, в заголовке стоит, сколько скрыто; пришла новая версия — строка вернулась сама"),

    ("hidden_still", "", """await (async () => { const v = await Visit.open(), hidden = () => v.doc.querySelectorAll('[data-t="engine-moves-hidden"]').map((b) => seen(b)), { basalt, strata } = v.caravan.engines; await v.press("hide", "basalt"); await v.press("hide", "strata");
        const newest = basalt.versions.shift(), there = basalt.builds.filter((build) => build.on === "E21"); for (const build of there) build.on = "E33"; await v.again(); const out = [v.says("basalt"), hidden()];
        basalt.versions.push(newest); await v.again(); await v.moved("basalt"); out.push(v.words("basalt"), hidden()); strata.versions = strata.versions.filter((one) => one.version === "v0.2.33"); await v.again(); return [...out, hidden()]; })()""",
     said([None, ["Показать скрытое: 2"], "Basalt: 5 сборок переведены на 0.10.0. Запустились: 0 из 5", ["Показать скрытое: 1"], []]),
     "Новая версия пропала с машины: это не новость, скрытое остаётся скрытым. Скрытым считают только то, что иначе стояло бы: не строку с итогом и не движок, которому нечего предложить"),

    ("show_hidden_refused", "", """await (async () => { const v = await Visit.open(); await v.press("hide", "basalt"); v.caravan.refuse["/api/engine-moves/strip"] = { error: "x", key: "engineMoveUnwritten", status: 503 }; await v.press("hidden", "");
        const said = () => v.doc.querySelectorAll(".engine-moves-unread").map((p) => seen(p)), out = [said(), v.says("basalt")]; delete v.caravan.refuse["/api/engine-moves/strip"]; await v.press("hide", "strata"); return [...out, said()]; })()""",
     said([["Караван не смог записать свой файл. Ничего не изменилось."], None, []]), "«Показать скрытое» не записалось: своей строки у этой кнопки нет, отказ стоит над строками. Следующее нажатие удалось — отказ ушёл"),

    ("whose_button", "", """await (async () => { const v = await Visit.open(), of = () => v.line("basalt").querySelectorAll("button").map((b) => [b.getAttribute("aria-label"), b.getAttribute("title") ?? b.getAttribute("dir")]), out = [of()]; await v.moved("basalt"); return [...out, of()]; })()""",
     said([[[f"{MOVE} Basalt", "auto"], [f"{OLD} Basalt", "auto"], ["Скрыть до следующей версии Basalt"] * 2], [[f"{BACK} Basalt", "auto"], [f"{OLD} Basalt", "auto"], ["Скрыть Basalt"] * 2]]),
     "Одинаковые кнопки разных строк программа чтения с экрана называет вместе с движком. «✕» говорит, на сколько он прячет: предложение — до следующей версии, итог — насовсем. Слова на кнопке читаются со своей стороны"),

    ("a_newer_version_after_a_move", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.arrives("basalt", "0.11.0", ["E40"], 371872202); await v.again(); return v.says("basalt"); })()""",
     said(["Basalt: 5 сборок на 0.10.0, а уже стоит 0.11.0", [MOVE, OLD], "warn"]), "После перевода поставили версию ещё новее: строка говорит о ней, а не о прошлом переводе"),

    # ── a Russian word beside names, not beside a figure: of 21 and of 31 it says what it says of two, though the language counts both like one
    ("words_of_one_and_of_several", "", """(() => { const NAMES = { engine: "E", versions: "V", newest: "N", size: "S", names: "N", who: "W", why: "Y", ids: "I", machines: "M", version: "V", n: 3 };
        const KEYS = { v: ["engineMovesOlder", "engineMovesFree", "engineMovesFreeUnsized", "engineMovesRemoved", "engineMovesRemovedUnsized", "engineMovesGone", "engineMovesUnremoved"],
                       n: ["engineRemoveWinRuns", "engineRemoveWinNamed", "engineRemoveWinNoFolder", "engineRemoveWinFolders", "engineRemoveWinIds", "engineRemoveWinNoReturn", "engineIdsGoesLaunch", "engineIdsGoesAdapter"] };
        return Object.entries(KEYS).flatMap(([by, keys]) => keys.map((key) => { const at = (count) => I.t(key, { ...NAMES, [by]: count }), several = [2, 5, 11, 21, 31].map(at); return [at(1), ...new Set(several)]; })); })()""",
     said([["E: 3 сборки на V, а уже стоит N", "E: 3 сборки на версиях V, а уже стоит N"],
           ["E: старая версия V без сборок, занимает S", "E: старые версии V без сборок, занимают S"],
           ["E: старая версия V без сборок", "E: старые версии V без сборок"],
           ["E: версия V удалена, занимала S", "E: версии V удалены, занимали S"],
           ["E: версия V удалена", "E: версии V удалены"],
           ["Версия V удалена", "Версии V удалены"],
           ["V не удалена: Y", "V не удалены: Y"],
           ["на ней ещё работает N", "на ней ещё работают N"],
           ["её папку называет W: сначала уберите путь", "её папку называют W: сначала уберите путь"],
           ["папки на M нет, уйдёт только айдишник", "папки на M нет, уйдут только айдишники"],
           ["С M уйдёт папка версии V.", "С M уйдут папки версий V."],
           ["Из Каравана уйдёт айдишник I с его командами.", "Из Каравана уйдут айдишники I с их командами."],
           ["Вернуть сборки на эту версию будет нельзя. Поставить её снова может только агент.", "Вернуть сборки на эти версии будет нельзя. Поставить их снова может только агент."],
           ["Вместе с айдишником I уйдёт его строка запуска.", "Вместе с айдишниками I уйдут их строки запуска."],
           ["Вместе с айдишником I уйдут его строка запуска и переходник.", "Вместе с айдишниками I уйдут их строки запуска и переходники."]]),
     "Слово рядом с именами, а не с числом: о двух, пяти, одиннадцати, двадцати одной и тридцати одной версии сказано одинаково, и только об одной — в единственном числе"),

    ("words_beside_their_figure", "", """["engineMovesStarted", "engineRemoveWinBuilds", "engineIdsDeleteLast"].map((key) => [1, 2, 5, 11, 21, 31].map((n) => I.t(key, { engine: "E", to: "T", started: n, all: 40, machines: "M", button: "B", n })))""",
     said([["E: на T запустилась 1 из 40", "E: на T запустились 2 из 40", "E: на T запустилось 5 из 40", "E: на T запустилось 11 из 40", "E: на T запустилась 21 из 40", "E: на T запустилась 31 из 40"],
           ["на ней 1 сборка, сначала переведите её", "на ней 2 сборки, сначала переведите их", "на ней 5 сборок, сначала переведите их", "на ней 11 сборок, сначала переведите их", "на ней 21 сборка, сначала переведите их",
            "на ней 31 сборка, сначала переведите их"],
           [f"Это последний айдишник движка: {folders} на M, а вернуть движок в таблицу можно кнопкой «+ B»." for folders in
            ("1 папка версии останется", "2 папки версий останутся", "5 папок версий останутся", "11 папок версий останутся", "21 папка версий останется", "31 папка версий останется")]]),
     "Слово рядом с числом берёт форму числа: «21 сборка», «21 папка». Местоимение после него — о многих: «сначала переведите их»"),

    # ── who sees it, and when
    ("viewer_and_fold", "", """await (async () => { const viewer = await Visit.open({ role: "viewer" }), v = await Visit.open(), hidden = () => v.doc.querySelectorAll('[data-t="engine-moves-hidden"]').length; await v.press("hide", "basalt"); const shown = hidden(); v.doc.press('[data-engine-ids-act="fold"]');
        return [shown, hidden(), viewer.lines, viewer.doc.querySelectorAll("[data-engine-moves]").length, viewer.caravan.calls.some(([, path]) => path.includes("engine-moves")), viewer.doc.querySelectorAll("[data-t=engine-ids-row]".replace("=", '="').replace("]", '"]')).length > 0,
                v.lines, v.doc.querySelectorAll("[data-engine-moves]").length]; })()""",
     said([1, 0, [], 0, True, True, [], 0]), "Полосу видит только администратор. Остальным ответ о версиях читают ради раскрытых строк. Свёрнутый блок прячет и полосу, и «Показать скрытое»"),

    ("comes_with_the_table", "", """await (async () => { const v = new Visit(new MadeUpCaravan()), drawn = [], paint = v.page.ids.paint, rest = v.hold("engine-moves");
        v.page.ids.paint = () => { paint(); drawn.push([v.doc.querySelectorAll('[data-t="engine-ids-table"]').length, v.lines.length]); };
        const loaded = v.page.load(); await settle(); const before = drawn.length; await rest(); await loaded; return [before, drawn, v.place]; })()""",
     said([0, [[1, 3]], [[], None]]), "Полоса появляется вместе с таблицей: таблица ждёт её недолго и потом никуда не сдвигается"),

    ("later_than_the_table", "", """await (async () => { const out = []; for (const took of ['{"height":132,"hidden":0}', null, "soon", '{"height":0,"hidden":0}']) { if (took === null) localStorage.removeItem("engineMovesRoom"); else localStorage.setItem("engineMovesRoom", took);
          const v = new Visit(new MadeUpCaravan()), rest = v.hold("engine-moves"); void v.page.load(); await settle(); await v.late(); await v.unfold("E32"); const table = v.doc.hit('[data-t="engine-ids-table"]'); out.push([v.numbers.length > 0, v.lines.length, v.place, v.under("E32")]);
          await rest(); out.push([v.lines.length, v.place, v.under("E32"), v.versions("E32").length, v.doc.hit('[data-t="engine-ids-table"]') === table]); await v.press("hide", "basalt"); out.push(v.place); }
        localStorage.removeItem("engineMovesRoom"); return out; })()""",
     said([one for place in ([[READING], "--kept:132px"], *[[[READING], "--kept:0px"]] * 2, [[], None]) for one in ([True, 0, place, [READING]], [3, [[], None], [], 4, True], [[], None])]),
     "Полоса ответила позже: таблица уже стоит, место полосы держит её прошлую высоту и говорит, что читается, раскрытая строка — тоже. Полосе в прошлый раз было нечего сказать — места нет. Ответ пришёл — таблица та же, место полосы — по её строкам"),

    ("later_with_nothing_to_say", "", """await (async () => { const caravan = new MadeUpCaravan(), was = new Visit(caravan); await was.page.load(); for (const engine of ["basalt", "strata", "ik-llama-cpp"]) await was.press("hide", engine); localStorage.setItem("engineMovesRoom", '{"height":132,"hidden":0}');
        const v = new Visit(caravan), rest = v.hold("engine-moves"); void v.page.load(); await settle(); await v.late(); const out = [v.place]; await rest(); localStorage.removeItem("engineMovesRoom"); return [...out, v.place, v.lines.length, v.numbers.length > 0]; })()""",
     said([[[READING], "--kept:132px"], [[], None], 0, True]), "Ответ пришёл поздно, и сказать полосе нечего: пустого места над таблицей не остаётся"),

    ("later_with_a_line_put_away", "", """await (async () => { localStorage.setItem("engineMovesRoom", '{"height":132,"hidden":2}'); const v = new Visit(new MadeUpCaravan()), rest = v.hold("engine-moves"), out = [];
        const head = () => v.doc.hit(".engine-ids-head").querySelectorAll("button").filter((b) => seen(b).startsWith("Показать скрытое")).map((b) => [seen(b), b.disabled, b.getAttribute("style"), b.getAttribute("data-t")]);
        void v.page.load(); await settle(); await v.late(); out.push(head()); await rest(); out.push(head()); await v.press("hide", "basalt"); out.push(head()); localStorage.removeItem("engineMovesRoom"); return out; })()""",
     said([[["Показать скрытое: 2", True, "visibility:hidden", None]], [], [["Показать скрытое: 1", False, None, "engine-moves-hidden"]]]),
     "В прошлый раз в шапке блока стояла «Показать скрытое»: пока полоса читается, её место держится, и таблица не сдвигается. Саму кнопку не видно и не нажать, пока ответа нет"),

    ("no_answer_at_all", "", """await (async () => { localStorage.removeItem("engineMovesRoom"); const v = new Visit(new MadeUpCaravan()), { moves } = v.page, call = moves.call, asked = [], ms = () => v.clock.next?.ms ?? null, note = () => v.doc.querySelectorAll(".engine-moves-unread").map((p) => seen(p));
        // The browser's own way: a look that is let go is a refusal with the reason it was let go for.
        const hangs = (path, o) => (path !== "/api/engine-moves" ? call(path, o) : new Promise((_, refuse) => { asked.push(o.signal); o.signal.addEventListener("abort", () => refuse(o.signal.reason)); }));
        moves.call = hangs; void v.page.load(); await settle(); await v.late(); const out = [v.numbers.length > 0, v.place, ms()];
        await v.clock.tick(); out.push(note(), v.place[0], asked.map((one) => one.aborted), ms()); void v.clock.tick(); await settle(); out.push(asked.length, ms(), note().length);
        moves.call = call; await v.clock.tick(); await v.clock.tick(); return [...out, note(), v.lines.length, ms()]; })()""",
     said([True, [[READING], "--kept:0px"], 15000, ["Какие сборки стоят на старых версиях, не прочитано: Караван не ответил за 15 с. Страница спросит ещё раз."], [], [True], 15000, 2, 15000, 1, [], 3, None]),
     "Караван не отвечает о версиях: через 15 с полоса говорит это вместо «Читаю…», повисший запрос закрыт. Ещё через 15 с страница спрашивает сама, и ответ рисует полосу"),

    ("a_new_look_lets_the_old_one_go", "", """await (async () => { const v = await Visit.open(), { moves } = v.page, call = moves.call, asked = [], told = moves.engines;
        moves.call = (path, o) => new Promise((take, refuse) => { asked.push({ take: async () => take(await call(path, o)), gone: o.signal }); o.signal.addEventListener("abort", () => refuse(o.signal.reason)); });
        const first = moves.read(), second = moves.read(); await first; const out = [asked.map((one) => one.gone.aborted), moves.error, moves.engines === told]; await asked[1].take(); await second;
        return [...out, moves.error, moves.engines === told, asked[1].gone.aborted]; })()""",
     said([[True, False], None, True, None, False, False]), "Полосу спросили снова, пока прежний вопрос ждёт: прежний закрыт и отказом не назван, ответ на новый взят"),

    ("not_read_is_asked_again", "", """await (async () => { const v = await Visit.open({ before: (c) => { c.refuse["/api/engine-moves"] = { error: "the caravan is silent", status: 500 }; } }), out = [v.lines.length, v.clock.next?.ms]; delete v.caravan.refuse["/api/engine-moves"]; await v.clock.tick();
        return [...out, v.lines.length, v.doc.querySelectorAll(".engine-moves-unread").length, v.clock.next]; })()""",
     said([0, 15000, 3, 0, None]), "Отказ на чтение: через 15 с полоса спрашивает снова, страницу обновлять не надо"),

    ("later_and_not_read", "", """await (async () => { const v = new Visit(new MadeUpCaravan()), rest = v.hold("engine-moves"); v.caravan.refuse["/api/engine-moves"] = { error: "the caravan is silent", status: 500 }; void v.page.load(); await settle(); await v.late(); await rest();
        const out = [v.place, v.doc.querySelectorAll(".engine-moves-unread").map((p) => seen(p)), v.numbers.length > 0]; v.caravan.refuse = {}; await v.again(); return [...out, v.lines.length, v.place]; })()""",
     said([[[], "--kept:0px"], ["Какие сборки стоят на старых версиях, не прочитано: the caravan is silent"], True, 3, [[], None]]), "Поздний ответ — отказ: полоса называет причину на своём месте, следующее чтение её рисует"),

    ("the_room_it_took", "", """await (async () => { const took = () => localStorage.getItem("engineMovesRoom"), out = [], v = new Visit(new MadeUpCaravan()); localStorage.removeItem("engineMovesRoom");
        // Lines of 44.4 px, 8 px between them.
        v.doc.placed = (el) => (el === v.doc.querySelector("[data-engine-moves]") ? { height: Math.max(0, 52.4 * v.lines.length - 8) } : {});
        const rest = v.hold("engine-moves"); void v.page.load(); await settle(); await v.late(); out.push(took()); await rest(); out.push(took()); for (const engine of ["basalt", "strata"]) await v.press("hide", engine); out.push(took());
        v.doc.press('[data-engine-ids-act="fold"]'); out.push(took()); v.doc.press('[data-engine-ids-act="fold"]'); await v.press("hide", "ik-llama-cpp"); out.push(took()); localStorage.removeItem("engineMovesRoom"); return out; })()""",
     said([None, *(json.dumps({"height": high, "hidden": away}, separators=(",", ":")) for high, away in ((150, 0), (45, 2), (45, 2), (0, 3)))]),
     "Браузер помнит, сколько места заняли строки полосы и сколько их скрыто: не пустое место, пока она читается, и не свёрнутый блок"),

    ("a_browser_that_remembers_nothing", "", """await (async () => { const store = globalThis.localStorage, no = () => { throw new Error("refused"); }; globalThis.localStorage = { getItem: no, setItem: no, removeItem: no };
        try { const v = new Visit(new MadeUpCaravan()), rest = v.hold("engine-moves"); void v.page.load(); await settle(); await v.late(); const out = [v.place]; await rest(); return [...out, v.lines.length]; } finally { globalThis.localStorage = store; } })()""",
     said([[[READING], "--kept:0px"], 3]), "Браузер не даёт ничего запомнить: страница работает так же, место полосы — на одну строку"),

    ("not_read", "", """await (async () => { const v = await Visit.open({ before: (c) => { c.refuse["/api/engine-moves"] = { error: "the caravan is silent", status: 500 }; } }), note = () => v.doc.querySelectorAll(".engine-moves-unread").map((p) => seen(p));
        const out = [note(), v.lines.length, v.doc.querySelectorAll('[data-t="engine-ids-table"]').length]; delete v.caravan.refuse["/api/engine-moves"]; await v.again(); out.push(note(), v.lines.length);
        v.caravan.refuse["/api/engine-moves"] = { error: "the caravan is silent", status: 500 }; await v.again(); return [...out, note(), v.lines.length]; })()""",
     said([["Какие сборки стоят на старых версиях, не прочитано: the caravan is silent"], 0, 1, [], 3, ["Какие сборки стоят на старых версиях, не прочитано: the caravan is silent"], 3]),
     "Полоса не прочиталась: таблица стоит, полоса говорит почему; прочитанное раньше остаётся"),

    # ── a press
    ("refused_press", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.refuse["/api/engine-moves/back"] = { error: "another move of basalt was made", key: "engineMoveOver", params: { engine: "basalt" }, status: 409 };
        v.caravan.start("basalt"); await v.press("back", "basalt"); const answers = () => v.line("basalt").querySelectorAll(".engine-moves-answer").map((p) => seen(p)), out = [answers(), v.says("basalt")];
        delete v.caravan.refuse["/api/engine-moves/back"]; const later = v.hold("engine-moves/back"); await v.press("back", "basalt"); out.push(answers(), v.words("basalt")); await later(); return [...out, answers(), v.words("basalt")]; })()""",
     said([["Basalt: этот итог уже не последний. Караван ничего не записал. Посмотрите на строку ещё раз."], [MOVED + "3 из 3", [BACK, OLD], "good"], [], MOVED + "3 из 3", [], BASALT[0]]),
     "Отказ на нажатие говорит сама строка, а её слова читаются заново; нажали снова — прошлый отказ ушёл сразу, до ответа"),

    ("a_press_and_unread_settings", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.refuse["/api/engine-moves/back"] = { error: "x", key: "settingsUnread", params: { file: "admin.json", why: "the file is empty" }, status: 409 };
        v.caravan.engines = {}; await v.press("back", "basalt"); return [v.words("basalt"), v.line("basalt")?.querySelectorAll(".engine-moves-answer").map((p) => seen(p))]; })()""",
     said([MOVED + "0 из 3", ["Караван не прочёл файл настроек admin.json: the file is empty. Ничего не изменено. Исправьте файл и перезапустите Караван или загрузите настройки из файла на странице «Система»."]]),
     "Н103: Караван не прочёл свои настройки и движков не знает. Отказ стоит под строкой: по нему она не читается заново, иначе слова ушли бы вместе с ней"),

    ("another_hand_and_a_press", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.refuse["/api/engine-moves/back"] = { error: "x", key: "engineMoveOver", params: { engine: "basalt" }, status: 409 };
        const out = [v.words("basalt"), v.counts("E21"), v.counts("E33")]; v.caravan.build("basalt", "north-7b").on = "E33"; await v.press("back", "basalt"); return [...out, v.words("basalt"), v.counts("E21"), v.counts("E33")]; })()""",
     said([MOVED + "0 из 3", "5", "0", "Basalt: 2 сборки переведены на 0.10.0. Запустились: 0 из 2. На 0.8.0 ещё 1. После перевода сменили айдишник: north-7b", "4", "1"]),
     "Чужая правка, о которой сказал отказ: строка и таблица под ней прочитаны заново и считают одинаково"),

    ("an_answer_goes_with_its_line", "", """await (async () => { const v = await Visit.open(), said = () => v.line("basalt").querySelectorAll(".engine-moves-answer").map((p) => seen(p)), out = []; await v.moved("basalt", null, ["north-7b"]);
        Object.assign(v.caravan.refuse, { "/api/engine-moves/back": { error: "x", key: "engineRemovalRuns", params: { engine: "basalt" }, status: 409 } }); v.caravan.remove({ engine: "basalt", versions: [{ version: "0.6.0" }] });
        await v.press("back", "basalt"); out.push(v.words("basalt"), said()); v.caravan.silent = ["alpha"]; v.caravan.engines.basalt.versions[0].bytes += 1048576; v.caravan.build("basalt", "ember-30b").run = true; await v.clock.tick(); out.push(said()); v.caravan.removed("basalt"); await v.clock.tick(); return [...out, v.words("basalt"), said()]; })()""",
     said(["Basalt: удаляю 0.6.0…", ["Basalt: старые версии сейчас удаляются. Дождитесь конца."], ["Basalt: старые версии сейчас удаляются. Дождитесь конца."], "Basalt: 1 сборка переведена на 0.10.0. Запустились: 0 из 1. На 0.8.0 ещё 2. Версия 0.6.0 удалена", []]),
     "Отказ стоит под строкой, пока она говорит то же: удаление кончилось — «дождитесь конца» ушло вместе с прежней строкой. Другая сборка запустилась, папку взвесили заново, машина замолчала — отказ на месте"),

    ("a_write_says_it_all", "", """await (async () => { const v = await Visit.open(), later = v.hold("engine-moves"), out = [v.counts("E33"), v.counts("E21")];
        await v.press("open", "basalt"); await v.go(); out.push(v.words("basalt")); await later(); return [...out, v.counts("E33"), v.counts("E21")]; })()""",
     said(["3", "2", MOVED + "0 из 3", "0", "5"]), "Строка меняет слова по ответу на саму запись, а не после нового чтения; таблица под ней читается заново и считает сборки по-новому"),

    ("one_write_at_a_time", "", """await (async () => { const v = await Visit.open(), { moves } = v.page; void moves.hide("basalt"); await moves.hide("strata"); await settle(); return [v.calls, v.lines.length]; })()""",
     said([[["engine-moves/strip", {"engine": "basalt", "hide": "0.10.0"}]], 2]), "Две записи разом: вторая не уходит"),

    ("by_itself", "", """await (async () => { const { EngineMoves } = await j("engine-moves.js"), caravan = new MadeUpCaravan(), clock = new Clock(); let late;
        const call = async (path, o) => { const answer = await caravan.call(path, o); if (!o?.method) await new Promise((done) => { late = done; }); return answer; }, moves = new EngineMoves({ call, admin: () => true, clock });
        const reading = moves.read(); await settle(); await moves.write("strata", "remove", { engine: "strata", versions: [{ version: "v0.2.28" }] }); const out = [moves.of("strata").going?.version, clock.next?.ms]; late(); await reading;
        return [...out, moves.of("strata").going?.version, clock.next?.ms]; })()""",
     said(["v0.2.28", 2000, "v0.2.28", 2000]), "Запись сама ставит следующее чтение и сама старит то, что попросили до неё, даже если страница после записи ничего не перечитала"),

    ("the_same_answer_draws_nothing", "", """await (async () => { const v = await Visit.open(), line = v.line("basalt"); await v.page.moves.read(); v.page.moves.paint(); return v.line("basalt") === line; })()""", "true",
     "Чтение раз в 2 с принесло то же самое: строка не рисуется заново, выделенный текст и подсказка под мышью на месте"),

    ("the_line_was_another", "", """await (async () => { const v = await Visit.open(); await v.moved("basalt"); v.caravan.strip({ engine: "basalt", close: 1 }); await v.page.moves.read(); await v.press("back", "basalt"); return [v.calls, v.says("basalt")]; })()""",
     said([[], ["Basalt: старые версии 0.8.0 и 0.6.0 без сборок, занимают 638 МиБ", [OLD], "warn"]]), "Строка изменилась, пока её читали: нажатие ничего не пишет, а показывает новую строку"),

    ("while_a_write_goes", "", """await (async () => { const v = await Visit.open(), call = v.page.moves.call; await v.moved("basalt"); let let_go; v.page.moves.call = async (path, o) => { if (o?.method) await new Promise((done) => { let_go = done; }); return call(path, o); };
        v.doc.press('[data-engine-moves-act="back"]'); await settle(); const shut = v.doc.querySelectorAll("[data-engine-moves-act]").every((b) => b.disabled); v.doc.press('[data-engine-moves-act="back"]'); await settle(); let_go(); await settle();
        return [shut, v.calls.length, v.says("basalt")]; })()""",
     said([True, 1, BASALT]), "Пока запись идёт, кнопки полосы выключены, второе нажатие ничего не шлёт"),

    ("older_answer_comes_later", "", """await (async () => { const v = await Visit.open(), call = v.page.moves.call; await v.moved("basalt"); let late; v.page.moves.call = async (path, o) => { const answer = await call(path, o); if (!o?.method && !late) await new Promise((done) => { late = done; }); return answer; };
        const reading = v.page.moves.read(); await settle(); await v.press("back", "basalt"); late(); await reading; v.page.moves.paint(); return v.says("basalt"); })()""",
     said(BASALT), "Ответ, который попросили до записи, пришёл после неё: он старый, и строка его не берёт"),

    # ── the keyboard
    ("keyboard", "", """await (async () => { const v = await Visit.open(), at = () => v.doc.activeElement.getAttribute("data-engines-focus"), hold = (act, engine) => v.doc.hit(`[data-engine-moves-act="${act}"][data-engine-moves-engine="${engine}"]`).focus(), out = []; await v.moved("ik-llama-cpp"); await v.press("back", "ik-llama-cpp"); out.push(at()); await v.moved("basalt");
        hold("back", "basalt"); await v.again(); out.push(at()); await v.press("back", "basalt"); out.push(at()); hold("hide", "basalt"); await v.press("hide", "basalt"); out.push(at());
        for (const engine of ["ik-llama-cpp", "strata"]) { hold("hide", engine); await v.press("hide", engine); } out.push(at()); return out; })()""",
     said(["engine-moves-line:ik-llama-cpp", "engine-moves-back:basalt", "engine-moves-line:basalt", "engine-moves-line:ik-llama-cpp", "engine-ids-fold"]),
     "Клавиатура после нажатия: на своей кнопке, пока она есть; кнопки нет — на строке, строки нет — на соседней, полосы нет — в заголовке блока"),

    # ── the beat
    ("beat", "", """await (async () => { const v = await Visit.open(), ms = () => v.clock.next?.ms ?? null, reads = () => v.caravan.calls.filter(([, path]) => path === "/api/engine-moves").length, asked = (what) => v.caravan.calls.filter(([, path]) => path === what).length, lists = () => [asked("/api/engine-ids"), asked("/api/engines/installed")], out = [ms()];
        await v.moved("basalt"); out.push(ms()); v.caravan.start("basalt", { only: ["north-7b"] }); await v.clock.tick(); out.push(v.words("basalt"), ms());
        const before = reads(); v.doc.hidden = true; await v.clock.tick(); out.push(reads() - before, ms()); v.doc.hidden = false; v.caravan.start("basalt"); await v.clock.tick(); out.push(v.words("basalt"), ms());
        v.caravan.remove({ engine: "basalt", versions: [{ version: "0.8.0" }, { version: "0.6.0" }] }); await v.again(); out.push(ms()); const were = lists(), since = () => lists().map((n, at) => n - were[at]); await v.clock.tick(); out.push(since());
        v.caravan.removed("basalt"); await v.clock.tick(); out.push(v.words("basalt"), since(), v.doc.querySelectorAll('[data-t-id="E33"][data-t="engine-ids-row"]').length);
        v.caravan.build("ik-llama-cpp", "quartz-9b").on = "E35"; await v.clock.tick(); out.push(v.words("ik-llama-cpp"), since(), v.counts("E35")); v.caravan.removed("basalt"); await v.clock.tick(); return [...out, v.words("basalt"), ms()]; })()""",
     said([None, 15000, MOVED + "1 из 3", 15000, 0, 15000, MOVED + "3 из 3", None, 2000, [0, 0], "Basalt: удаляю 0.6.0…", [1, 1], 0,
           "ik_llama.cpp: 1 сборка на 22.12, а уже стоит 23.12", [2, 2], "3", "Basalt: версии 0.8.0 и 0.6.0 удалены, занимали 638 МиБ", None]),
     "Пока сборки ждут запуска, полоса читается раз в 15 с, пока версия уходит — раз в 2 с, иначе никогда; страницу никто не видит — не читается. Версия ушла или сборку переставил кто-то другой — таблица и список папок читаются заново"),

    ("what_the_table_says_too", "", """await (async () => { const v = await Visit.open(), { basalt } = v.caravan.engines, out = [], asked = () => v.caravan.calls.filter(([, path]) => path === "/api/engine-ids").length;
        for (const change of [() => {}, () => { basalt.builds[0].run = false; v.caravan.silent = ["alpha"]; }, () => { basalt.builds[0].on = "E22"; }, () => { basalt.versions[1].ids.push({ ...basalt.versions[1].ids[0], number: "E44", rowId: "r-E44" }); }, () => { basalt.builds[0].on = "E44"; }, () => { basalt.versions[2].bytes = 0; }]) {
            const were = asked(); change(); await v.page.moves.renew(); await settle(); out.push(asked() - were); } return out; })()""",
     said([0, 0, 1, 1, 1, 1]), "Таблица читается заново, если изменилось то, что она показывает: сборки айдишника, сами айдишники, папка на машине. Сборка остановилась или машина замолчала — таблица та же"),

    # ── the words
    ("days", "", """await (async () => { const { EngineAges } = await j("engine-ages.js"), { basalt } = ENGINES(), of = (...names) => new EngineAges({ engine: "ik", versions: names.map((version) => ({ version, ids: [], folders: [], builds: [], runs: [], named: [], left: [] })) });
        const one = of("2026-12-23-5d6e7f8", "2026-12-22-1a2b3c4", "t0002"), two = of("2026-12-23-5d6e7f8", "2026-12-23-1a2b3c4"), say = async (code) => { await I.setLang(code); return one.short("2026-12-23-5d6e7f8"); };
        return [one.short("2026-12-23-5d6e7f8"), one.short("t0002"), two.short("2026-12-23-5d6e7f8"), await say("en"), await say("de"), await say("ru")]; })()""",
     said(["23.12", "t0002", "2026-12-23-5d6e7f8", "12/23", "23.12.", "23.12"]), "Версия по дню названа днём, как в языке страницы; две версии одного дня названы целиком"),

    ("each_word_apart", "", """(await Visit.open()).line("strata").hit(".engine-moves-words").querySelectorAll("bdi").map((b) => seen(b))""", said(["Strata", "v0.2.28", "v0.2.24", "v0.2.19", "2,6 ГиБ"]),
     "Имя, каждая версия списка и размер стоят в своём <bdi>: арабская строка не переставляет их"),

    ("arabic_refusals", "", """await (async () => { const words = (await j("i18n/ar.js")).default, refusals = Object.entries(words).filter(([key]) => /^engine(Version(?!Title|Stays|Last|Only)|Machine|Removal|Move(?!s|Win))[A-Z]/.test(key));
        return [refusals.length, refusals.filter(([, said]) => !/^[^{]*?[\u0600-\u06ff]/.test(said)).map(([key]) => key)]; })()""", said([22, []]),
     "Отказ страница вставляет целым предложением, и направление ему даёт первая буква: арабский начинается с арабского слова, а не с имени движка или машины"),

    ("arabic_words_of_a_machine", "", """await (async () => { const why = "/srv/engines/basalt/0.6.0: Permission denied", said = async (lang) => { const v = await Visit.open({ lang, before: (c) => { c.remove({ engine: "basalt", versions: [{ version: "0.6.0" }] });
            c.removed("basalt", { error: "x", key: "engineMachineRefused", params: { host: "alpha-pc", why } }); } }); return v.words("basalt"); };
        const [ar, ru] = [await said("ar"), await said("ru")]; return [["alpha-pc", why].map((word) => ar.includes(`\u2068${word}\u2069`)), ru.includes("\u2068"), ru.endsWith(why)]; })()""", said([[True, True], False, True]),
     "Имя машины и её ответ внутри арабского отказа стоят отдельно: иначе первая «/» пути уходит на другой его край. В остальных языках лишних знаков нет"),

    ("arabic_refusal_of_a_start", "", """await (async () => { const { EngineMovesWords } = await j("engine-moves-words.js"), { AliasRoles } = await j("alias-roles.js"), words = new EngineMovesWords({ engineName: (id) => id }); await I.setLang("ar");
        const role = AliasRoles.name("context", I.t), out = [role !== "context", words.why({ key: "aliasRoleNoHolder", params: { role: "context" } }).includes(role)]; await I.setLang("ru"); return out; })()""", said([True] * 2),
     "Отказ не полосы, а запуска сборки: роль в нём названа по-арабски, как на остальных страницах, а не своим номером"),

    ("six_languages", "", """await (async () => { const out = {}; for (const { code } of (await j("i18n-data.js")).LANGS) { const v = await Visit.open({ lang: code }); out[code] = v.lines.map(([words]) => words); } return out; })()""",
     said({
         "en": ["Basalt: 3 assemblies on 0.8.0, and 0.10.0 is already installed", "ik_llama.cpp: 2 assemblies on versions 12/22 and t0002, and 12/23 is already installed",
                "Strata: old versions v0.2.28, v0.2.24, and v0.2.19 have no assemblies and take up 2.6 GiB"],
         "zh": ["Basalt：3 个组装还在版本 0.8.0 上，而 0.10.0 已经安装", "ik_llama.cpp：2 个组装还在版本 12/22和t0002 上，而 12/23 已经安装", "Strata：旧版本 v0.2.28、v0.2.24和v0.2.19 没有组装，占用 2.6 GiB"],
         "es": ["Basalt: 3 ensamblajes en 0.8.0, y ya está instalada 0.10.0", "ik_llama.cpp: 2 ensamblajes en las versiones 22/12 y t0002, y ya está instalada 23/12",
                "Strata: las versiones antiguas v0.2.28, v0.2.24 y v0.2.19 sin ensamblajes, ocupan 2,6 GiB"],
         "de": ["Basalt: 3 Zusammenstellungen auf 0.8.0, und 0.10.0 ist schon installiert", "ik_llama.cpp: 2 Zusammenstellungen auf den Versionen 22.12. und t0002, und 23.12. ist schon installiert",
                "Strata: alte Versionen v0.2.28, v0.2.24 und v0.2.19 ohne Zusammenstellungen, belegen 2,6 GiB"],
         "ru": [BASALT[0], IK[0], STRATA[0]],
         "ar": ["Basalt: 3 تجميعات على الإصدار 0.8.0، و0.10.0 مثبَّت بالفعل", "ik_llama.cpp: تجميعان على الإصدارين 22\u200f/12 وt0002، و23\u200f/12 مثبَّت بالفعل",
                "Strata: الإصدارات القديمة v0.2.28 وv0.2.24 وv0.2.19 بلا تجميعات، تشغل 2.6 GiB"],
     }), "Те же три строки на шести языках: числа, формы слов и списки — по языку"),
]


def main():
    return js_run("test_js_engine_moves", "_probe_engine_moves.mjs", PREAMBLE, PINS)


if __name__ == "__main__":
    sys.exit(main())
