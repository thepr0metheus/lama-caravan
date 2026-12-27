#!/usr/bin/env python3
"""The row «Agents» of /system (#768): until when each token holds, what each agent may do in fourteen switches, and what it did.

What broke before it: seven rights of an agent were nineteen lines of card and assembly IDs, and «read the aliases of every group» was thirteen forms, a group each. Here a right
is a switch with names beside it, what it is given for is chosen by name and saved in one go, and a refusal in the journal gives the right it lacked."""
import json
import pathlib
import re
import sys

from _js_pins import run
from _js_system_page import PREAMBLE, UNREAD


def said(value):
    return json.dumps(value, ensure_ascii=False)


def right(action, **target):
    return {"action": action, "target": target}


BIRCH = {"hostId": "dune", "engineId": "kiln", "modelId": "Birch-70B/oakworks/Q4/birch.gguf", "gpuUuids": ["GPU-a"]}
VOICE = {"hostId": "dune", "engineId": "reed", "gpuUuids": []}
#: What the first agent holds, in the order the controller lists it.
HELD = [right("catalog.read", hostId="dune"), right("engine_ids.write"), right("models.download", storeId="local"), right("drafts.prepare", **BIRCH), right("drafts.prepare", **VOICE, modelId="en"),
        right("drafts.prepare", **VOICE, modelId="es"), right("assemblies.start", **BIRCH), right("assemblies.stop", hostId="dune", cellId="c1")]


def grants(*more, but=(), revision=4):
    """The one question that writes the first agent's rights: all it holds but those named, and `more`."""
    return ["auth/agents", {"action": "set-grants", "id": "agent-one", "revision": revision, "grants": [one for one in HELD if one["action"] not in but] + list(more)}]


#: The rights that open the text of an adapter to an agent, as the controller has them.
OPENS = re.findall(r'"([a-z_.]+)"', re.search(r"const OPENS: \[&'static str; \d+\] = \[(.*?)\];", (pathlib.Path(__file__).parents[1] / "rust/crates/admin/src/routes/agent_engine_ids.rs").read_text(encoding="utf-8"), re.S)[1])
OPEN = "const v = await Visit.open(); await v.unfold('agents');"
HERALD = OPEN + " await v.hook('system-agent', 'herald');"
RIGHTS = "v.row('agents').querySelectorAll('[data-t=\"system-right\"]').map((one) => seen(one))"
LINES = "v.row('agents').querySelectorAll('[data-t=\"system-event\"]').map((one) => seen(one))"
CHIPS = "v.at('system-right-picker').querySelectorAll('[data-t=\"system-right-chip\"]').map((one) => [seen(one), one.getAttribute('aria-pressed') === 'true'])"
FOUND = "v.at('system-right-picker').querySelectorAll('[data-t=\"system-right-find\"]').map((one) => seen(one) + (one.disabled ? ' (выкл)' : ''))"
ACCOUNT = "it.answers['/api/auth/agents'].accounts[0]"


def before(code, then=""):
    return "const v = await Visit.open({ before: (it) => { " + code + " } }); await v.unfold('agents');" + then


def picks(action, how="turn"):
    return f" await v.hook('system-right-{how}', '{action}');"


#: The same account in another window: `elsewhere` changes one of them there, as another window does.
ELSEWHERE = (" const elsewhere = (over, at = 0) => Object.assign(v.caravan.answers['/api/auth/agents'].accounts[at], over, { revision: 9 });"
             " const less = (action) => ({ grants: " + ACCOUNT.replace("it.", "v.caravan.") + ".grants.filter((one) => one.action !== action) }), of = (action, at = -1) => v.caravan.asked.at(at)[1].grants.filter((one) => one.action === action).map((one) => Object.values(one.target)[0]);")
TOLD, SENT_AT = "seen(v.at('system-row-refusal', 'agents'))", "v.caravan.asked.map(([, body]) => body.revision)"
MOVED = "Запись агента изменили в другом месте. Посмотрите на неё и нажмите ещё раз."
ISSUED = " elsewhere({ tokenState: 'active', expiresAt: NOW + 30 * DAY }, 1);"


PINS = [
    # ── the line
    ("line", "const v = await Visit.open();", "[v.says('agents'), v.caravan.calls.some(([, path]) => path.includes('agent-audit'))]", said([["good", "pathfinder до 30.11.2027 · herald токен отозван"], False]),
     "закрытая строка: до какого дня токен, отозванный назван словами; журнал ещё не спрошен"),
    ("line-states", "const v = await Visit.open({ before: (it) => { const [one, two] = it.answers['/api/auth/agents'].accounts; one.tokenState = 'expired'; one.expiresAt = NOW - DAY; two.tokenState = 'unissued'; } });", "v.says('agents')",
     said(["todo", "pathfinder срок токена истёк · herald нет токена"]), "срок токена истёк: точка жёлтая"),
    ("viewer", "const v = await Visit.open({ role: 'viewer' }); await v.unfold('agents');", "[v.says('agents'), v.body('agents'), v.buttons('agents'), v.caravan.calls.filter(([, path]) => path.includes('auth/agent')).length]",
     said([["none", "Видит только администратор"], "Записи агентов, их права и журнал видит только администратор.", [], 0]), "зритель: сказано, кто видит агентов, и контроллер об этом не спрошен"),
    ("nobody", before("it.answers['/api/auth/agents'].accounts = [];"), "[v.says('agents'), v.body('agents')]",
     said([["none", "Агентов нет"], "+ Агент Агент — программа, которая работает с Караваном по своему токену. Добавьте агента, дайте ему права и выдайте токен."]), "агентов нет: сказано, что это и что делать"),
    ("unread", before("it.refuses['/api/auth/agents'] = refused(503, 'the account store did not answer');"), "[v.says('agents'), v.buttons('agents')]", said([["none", "Не прочитано: the account store did not answer"], []]), "не прочитано: причина словами"),
    ("unread-who", before("it.refuses['/api/auth/me'] = refused(503, 'the sign-in store did not answer');", " const first = v.says('agents'); v.caravan.refuses = {}; await v.page.read();"), "[first, v.says('agents')[1]]",
     said([["none", "Не прочитано: the sign-in store did not answer"], "pathfinder до 30.11.2027 · herald токен отозван"]), "кто смотрит, неизвестно: это отказ, а не зритель, и страница спрашивает ещё раз"),
    ("address", "const v = await Visit.open({ hash: '#agents' });", "[v.opened, " + LINES + ".length]", said([["agents"], 6]), "строку открыл адрес: журнал прочитан"),
    ("address-later", "const v = await Visit.open(); v.address = '#agents'; await v.heard.hashchange(); await settle();", LINES + ".length", "6", "адрес сменили на открытой странице: журнал прочитан"),

    # ── the token
    ("token", OPEN, "[v.fact('agents', 'token'), v.fact('agents', 'number')]", said(["действует до 30.11.2027 Заменить… Отозвать…", "agent-one"]), "токен действует: заменить или отозвать; ID агента рядом"),
    ("token-states", OPEN + " const told = []; for (const [state, expiresAt] of [['revoked', null], ['expired', NOW - DAY], ['unissued', null]]) { Object.assign(v.caravan.answers['/api/auth/agents'].accounts[0], { tokenState: state, expiresAt }); await v.page.read(); told.push(v.fact('agents', 'token')); }",
     "told", said(["отозван, агент войти не может Выдать токен… Удалить запись…", "истёк 24.12, агент войти не может Выдать токен… Удалить запись…", "ещё не выдан Выдать токен… Удалить запись…"]), "токена нет: сказано почему, запись можно удалить"),
    ("id-copy", OPEN + " await v.hook('system-agent-id');", "[[...COPIED], v.said]", said([["agent-one"], "Скопировано"]), "ID агента копируется нажатием"),
    ("id-not-copied", OPEN + " COPIED.shut = true; await v.hook('system-agent-id');", "v.said", said("Скопировать не вышло. Выделите текст и скопируйте его сами."), "скопировать не вышло: сказано"),
    ("revoke", OPEN + " await v.hook('system-token-revoke');", "[[...ASKED], v.caravan.asked, v.says('agents')[1]]",
     said([[["Отозвать токен pathfinder?", "Агент сразу потеряет доступ. Права останутся, токен можно выдать снова.", "Отозвать"]], [["auth/agents", {"action": "revoke", "id": "agent-one", "revision": 4}]], "pathfinder токен отозван · herald токен отозван"]),
     "отозвать: сначала вопрос"),
    ("revoke-amid", OPEN + ELSEWHERE + " ASKED.amid = async () => { elsewhere({ expiresAt: NOW + 30 * DAY }); await v.beat(); }; await v.hook('system-token-revoke'); await settle(); await settle();", "[" + SENT_AT + ", " + TOLD + ", v.says('agents')[1]]",
     said([[4], MOVED, "pathfinder до 24.01.2027 · herald токен отозван"]), "пока открыт вопрос, выдали другой токен: отзыв получил отказ, новый токен действует"),
    ("revoke-no", OPEN + " ASKED.agrees = false; await v.hook('system-token-revoke');", "v.caravan.asked", "[]", "отказались: токен прежний"),
    ("delete", HERALD + " await v.hook('system-agent-delete');", "[[...ASKED], v.caravan.asked, v.says('agents')[1], v.fact('agents', 'number')]",
     said([[["Удалить запись herald?", "Уйдут запись и её 1 право. Журнал останется.", "Удалить запись"]], [["auth/agents", {"action": "delete", "id": "agent-two", "revision": 2}]], "pathfinder до 30.11.2027", "agent-one"]),
     "удалить запись: вопрос считает права, а не записи прав, и открыт другой агент"),
    ("delete-amid", HERALD + ELSEWHERE + " ASKED.amid = async () => {" + ISSUED + " await v.beat(); }; await v.hook('system-agent-delete'); await settle(); await settle();", "[" + SENT_AT + ", " + TOLD + ", v.says('agents')[1]]",
     said([[2], MOVED, "pathfinder до 30.11.2027 · herald до 24.01.2027"]), "пока открыт вопрос, агенту выдали токен: запись осталась"),
    ("delete-unread-after", HERALD + picks("params.read", "edit") + " const { get } = v.page; let gone = false; v.page.get = (path, how) => { if (gone && path === '/api/auth/agents' && !how) return Promise.reject(refused(503, 'away')); gone ||= how?.method === 'POST'; return get(path, how); };"
     " await v.hook('system-agent-delete'); const told = [v.says('agents')[1], v.at('system-right-picker') === null]; v.page.get = get; await v.page.read();", "[told, v.says('agents')[1]]", said([["Не прочитано: away", True], "pathfinder до 30.11.2027"]),
     "запись удалена, а список после неё не прочитан: выбор права ушёл вместе с агентом"),
    ("delete-bare", before(ACCOUNT + ".grants = []; " + ACCOUNT + ".tokenState = 'unissued';", " await v.hook('system-agent-delete');"), "ASKED[0][1]", said("Уйдёт запись. Журнал останется."), "у записи нет прав: о них ни слова"),
    ("gone-amid-choosing", OPEN + picks("params.read") + " const open = v.at('system-right-picker') !== null; v.caravan.answers['/api/auth/agents'].accounts.shift(); v.caravan.events = []; await v.page.read();",
     "[open, v.fact('agents', 'number'), v.at('system-right-picker') === null, " + LINES + ".length]", said([True, "agent-two", True, 0]), "запись удалили из другого места, пока для неё выбирали право: открыт другой агент, и выбор прежнего ему не достанется"),
    ("order-moved", OPEN + picks("params.read") + " const { accounts } = v.caravan.answers['/api/auth/agents']; accounts.unshift({ ...accounts[1], id: 'agent-zero', name: 'early' }); await v.page.read();",
     "[v.fact('agents', 'number'), v.at('system-right-picker') !== null]", said(["agent-one", True]), "в списке появился ещё один агент, и первым: открыт тот же, что был"),
    ("delete-last", before("it.answers['/api/auth/agents'].accounts.shift();", " await v.hook('system-agent-delete');"), "v.says('agents')", said(["none", "Агентов нет"]), "удалён последний агент"),

    # ── the window of a token
    ("issue", OPEN + " await v.hook('system-token-issue'); const first = seen(v.window); await v.hook('system-token-do'); const token = seen(v.at('system-token-text')), title = seen(v.window.hit('h2')), left = seen(v.window.hit('footer')); await v.hook('system-token-copy');",
     "[first, v.caravan.asked, title, token, left, [...COPIED], v.window === null, v.page.rows.find((row) => row.id === 'agents').tokenWindow.token]",
     said(["Заменить токен для pathfinder Прежний токен сразу перестанет действовать. Сколько он действует 30 дней 1 год Своя дата Заменить Отмена",
           [["auth/agents", {"action": "issue", "id": "agent-one", "revision": 4, "expiresAt": 1798185600 + 365 * 86400}]], "Токен для pathfinder", "made-up-agent-token", "Скопировать и закрыть", ["made-up-agent-token"], True, ""]),
     "новый токен: год, если не сказано иное; показан один раз и нигде не остался"),
    ("issue-first", HERALD + " await v.hook('system-token-issue');", "seen(v.window)", said("Выдать токен для herald Сколько он действует 30 дней 1 год Своя дата Выдать Отмена"), "прежнего токена нет: о нём ни слова"),
    ("issue-terms", OPEN + " await v.hook('system-token-issue'); await v.hook('system-token-term', '30'); const month = v.window.querySelectorAll('[data-t=\"system-token-term\"]').map((one) => one.getAttribute('aria-pressed')); await v.hook('system-token-do');",
     "[month, v.caravan.asked[0][1].expiresAt]", said([["true", "false", "false"], 1798185600 + 30 * 86400]), "срок — 30 дней"),
    ("issue-clock-ahead", "const v = await Visit.open({ ahead: 3 * DAY }); await v.unfold('agents'); await v.hook('system-token-issue'); await v.hook('system-token-term', '30'); await v.hook('system-token-do');",
     "v.caravan.asked[0][1].expiresAt", said(1798185600 + 30 * 86400), "часы компьютера спешат на 3 дня: 30 дней отсчитаны по часам Каравана"),
    ("issue-own", OPEN + " await v.hook('system-token-issue'); await v.hook('system-token-term', 'own'); const field = v.at('system-token-date'), offered = [field.getAttribute('value'), field.getAttribute('min')]; field.value = '2027-01-10'; v.doc.fire('change', { target: field }); await v.hook('system-token-do');",
     "[offered, new Date(v.caravan.asked[0][1].expiresAt * 1000).toString().slice(0, 24)]", said([["2027-12-25", "2026-12-25"], "Sun Jan 10 2027 23:59:59"]), "своя дата: токен действует до конца этого дня"),
    ("issue-past", OPEN + " await v.hook('system-token-issue'); await v.hook('system-token-term', 'own'); const field = v.at('system-token-date'), told = []; for (const day of ['2026-12-24', '']) { field.value = day; v.doc.fire('change', { target: field }); await v.hook('system-token-do'); told.push(seen(v.at('system-token-said'))); }",
     "[told, v.caravan.asked]", said([["Выберите дату не раньше сегодняшней."] * 2, []]), "прошедший день и пустая дата не отправлены"),
    ("issue-double-click", OPEN + " await v.hook('system-token-issue'); await v.hook('system-token-do'); const twice = async (detail) => { v.doc.fire('click', { target: v.at('system-token-copy'), detail }); await settle(); return [v.window !== null, COPIED.length]; };",
     "[await twice(2), await twice(1)]", "[[true, 0], [false, 1]]", "второй щелчок двойного по «Заменить» попал на «Скопировать и закрыть»: токен остаётся на экране"),
    ("issue-refused", OPEN + " await v.hook('system-token-issue'); Object.defineProperty(v.caravan.refuses, 'POST /api/auth/agents', { get() { v.doc.holds = null; return refused(500, 'disk is full'); } }); await v.hook('system-token-do');",
     "[seen(v.at('system-token-said')), v.at('system-token-do').disabled, v.doc.activeElement.getAttribute('data-t')]",
     said(["disk is full", False, "system-token-do"]), "контроллер отказал: причина в окне. Пока ждали, кнопка была закрыта и браузер снял с неё клавиатуру: теперь клавиатура снова на ней"),
    ("issue-moved", OPEN + " await v.hook('system-token-issue'); v.caravan.answers['/api/auth/agents'].accounts[0].revision = 9; await v.hook('system-token-do'); const told = seen(v.at('system-token-said')); await v.hook('system-token-do');",
     "[told, seen(v.at('system-token-text')), v.caravan.asked.map(([, body]) => body.revision)]", said(["Запись агента изменили в другом месте. Посмотрите на неё и нажмите ещё раз.", "made-up-agent-token", [4, 9]]),
     "запись изменили в другом месте: сказано, и второе нажатие проходит"),
    ("issue-amid", HERALD + ELSEWHERE + " await v.hook('system-token-issue');" + ISSUED + " await v.beat(); await v.hook('system-token-do'); const told = seen(v.window); await v.hook('system-token-do');", "[told, seen(v.at('system-token-text')), " + SENT_AT + "]",
     said([f"Заменить токен для herald Прежний токен сразу перестанет действовать. Сколько он действует 30 дней 1 год Своя дата {MOVED} Заменить Отмена", "made-up-agent-token", [2, 9]]),
     "токен выдали в другом окне, пока открыто это: первый запрос получает отказ, и окно говорит о прежнем токене"),
    ("issue-amid-unheard", HERALD + ELSEWHERE + " await v.hook('system-token-issue');" + ISSUED + " await v.hook('system-token-do');", "[seen(v.window.hit('h2')), seen(v.at('system-token-said')), seen(v.at('system-token-do')), " + SENT_AT + "]",
     said(["Заменить токен для herald", MOVED, "Заменить", [2]]), "то же, когда страница ещё не перечитала агентов"),
    ("issue-unread", OPEN + " await v.hook('system-token-issue'); v.caravan.refuses['POST /api/auth/agents'] = refused(409, UNREAD.error, UNREAD); await v.hook('system-token-do');", "seen(v.at('system-token-said'))", said(UNREAD),
     "Караван не прочёл настройки: окно говорит это, а не «запись изменили»"),
    ("issue-not-copied", OPEN + " await v.hook('system-token-issue'); await v.hook('system-token-do'); COPIED.shut = true; await v.hook('system-token-copy');",
     "[v.window !== null, seen(v.at('system-token-text')), seen(v.at('system-token-said'))]", said([True, "made-up-agent-token", "Скопировать не вышло. Выделите текст и скопируйте его сами."]), "скопировать не вышло: окно не закрылось, токен на экране"),
    ("issue-shut-meanwhile", OPEN + " await v.hook('system-token-issue'); const get = v.page.get; let go; const held = new Promise((free) => { go = free; });"
     " v.page.get = async (path, how) => { if (how?.method === 'POST') await held; return get(path, how); }; await v.hook('system-token-do'); await v.hook('system-token-close');"
     " await v.hook('system-agent', 'herald'); await v.hook('system-token-issue'); const meanwhile = v.window === null; go(); await settle();",
     "[meanwhile, seen(v.window.hit('h2')), seen(v.at('system-token-text')), v.doc.activeElement.getAttribute('data-t')]", said([True, "Токен для pathfinder", "made-up-agent-token", "system-token-copy"]),
     "окно закрыли, пока токен выпускают: прежний уже не работает, и окно возвращается с новым — под именем того, чей он"),
    ("issue-shut", OPEN + " await v.hook('system-token-issue'); await v.hook('system-token-shut');", "[v.window === null, v.caravan.asked]", "[true, []]", "окно закрыли: токен прежний"),

    # ── the rights
    ("rights", OPEN, "[seen(v.at('system-rights-count')), " + RIGHTS + "]", said(["6 из 14", [
        "Читать каталог машины dune Изменить", "Читать алиасы параметров", "Записывать алиасы параметров", "Сохранять наборы параметров", "Менять айдишники движков и переходники, читать текст переходников целиком весь Караван",
        "Проверять переходники айдишников движков, читать текст переходников целиком", "Менять форматы весов", "Ставить отметки «подходит к движку»", "Скачивать модели в библиотеку local Изменить",
        "Готовить черновик сборки dune: Kiln Birch-70B Q4 на RTX 3090 · Reed en, es на процессоре Изменить", "Запускать свой черновик dune: Kiln Birch-70B Q4 на RTX 3090 Изменить",
        "Запускать назначенную сборку", "Останавливать назначенную сборку dune: birch Изменить", "Перезапускать назначенную сборку"]]), "14 выключателей словами, у данного права — имена. Два права открывают агенту текст переходников, и название каждого это говорит"),
    ("nomination-rights", "const { AgentRights } = await j('agent-rights.js');",
     "['nominations.write', 'nominations.results'].map(id => [AgentRights.GROUPS.some(([, ids]) => ids.includes(id)), AgentRights.words(id)])",
     said([[True, "Менять номинации и задания"], [True, "Записывать результаты проверок"]]), "Both nomination rights have a group and a name."),
    ("rights-read", "const { AgentRights } = await j('agent-rights.js');", "[AgentRights.READS, AgentRights.words('engine_ids.review')]", said([OPENS, "Проверять переходники айдишников движков"]),
     "текст переходника открывают те же права, что у контроллера, а слова самого дела остались короткими: журнал говорит ими, что агент сделал"),
    ("rights-on", OPEN, "v.row('agents').querySelectorAll('[data-t=\"system-right-turn\"]').map((one) => one.getAttribute('aria-checked') === 'true').reduce((sum, on) => sum + on, 0)", "6", "включены те, что даны"),
    ("rights-all", HERALD, "[seen(v.at('system-rights-count')), seen(v.at('system-right', 'params.read'))]", said(["1 из 14", "Читать алиасы параметров все 13 групп Изменить"]), "право на все группы сказано одним словом"),
    ("give-all", OPEN + picks("weightEndings.write"), "[ASKED.length, v.caravan.asked, seen(v.at('system-right', 'weightEndings.write'))]", said([0, [grants(right("weightEndings.write"))], "Менять форматы весов весь Караван"]), "право без ограничения даётся одним нажатием"),
    ("take", OPEN + picks("drafts.prepare"), "[ASKED.length, v.caravan.asked, seen(v.at('system-rights-count'))]", said([0, [grants(but=["drafts.prepare"])], "5 из 14"]), "снятое право уходит со всеми своими записями разом, другие остаются"),
    ("groups", OPEN + picks("params.read") + " const chips = " + CHIPS + ", every = v.at('system-right-all'), whole = [seen(every), every.getAttribute('aria-pressed')]; await v.hook('system-right-save');",
     "[whole, chips.length, chips.every(([, on]) => on), chips[0][0], v.caravan.asked, seen(v.at('system-right', 'params.read')), v.at('system-right-picker') === null]",
     said([["Все 13", "true"], 13, True, "Модель", [grants(*[right("params.read", groupId=one) for one in ["model", *[f"g{at}" for at in range(2, 14)]]])], "Читать алиасы параметров все 13 групп Изменить", True]),
     "право на все 13 групп даётся одним разом"),
    ("groups-some", OPEN + picks("params.read") + " await v.hook('system-right-all'); const none = [" + CHIPS + ".some(([, on]) => on), v.at('system-right-save').disabled]; await v.hook('system-right-chip', 'Group 3'); await v.hook('system-right-chip', 'Модель'); await v.hook('system-right-chip', 'Group 3'); await v.hook('system-right-save');",
     "[none, v.caravan.asked]", said([[False, True], [grants(right("params.read", groupId="model"))]]), "«Все» снимает и ставит все; без выбора сохранить нельзя"),
    ("one-choice", OPEN + picks("models.download") + picks("models.download"), CHIPS, said([["local", True]]), "выбирать не из чего: единственная библиотека отмечена"),
    ("hosts", OPEN + picks("catalog.read", "edit") + " const were = " + CHIPS + "; await v.hook('system-right-chip', 'oasis'); await v.hook('system-right-save');", "[were, v.caravan.asked[0][1].grants.filter((one) => one.action === 'catalog.read'), seen(v.at('system-right', 'catalog.read'))]",
     said([[["dune", True], ["oasis", False]], [right("catalog.read", hostId="dune"), right("catalog.read", hostId="oasis")], "Читать каталог машины dune, oasis Изменить"]), "«Изменить» открывает выбор с тем, что дано"),
    ("engines", OPEN + picks("sets.write"), "[seen(v.at('system-right-picker').hit('p')), " + CHIPS + "]", said(["Для каких движков", [["Kiln", False], ["Reed", False], ["Clerk", False]]]), "движки по именам, ничего не отмечено за человека"),
    ("save-same", OPEN + picks("catalog.read", "edit") + " await v.hook('system-right-save');", "[v.caravan.asked, v.at('system-right-picker') === null]", "[[], true]", "ничего не изменили: ничего не отправлено"),
    ("shut", OPEN + picks("catalog.read", "edit") + " await v.hook('system-right-shut'); const by = v.at('system-right-picker') === null;" + picks("params.read") + picks("params.read"), "[by, v.at('system-right-picker') === null, v.caravan.asked]", "[true, true, []]",
     "выбор закрывают «Отмена» и сам выключатель"),
    ("gone", before(ACCOUNT + ".grants = [{ action: 'catalog.read', target: { hostId: 'reef' } }, { action: 'params.read', target: { groupId: 'g77' } }, { action: 'assemblies.stop', target: { hostId: 'reef', cellId: 'c9' } }, { action: 'assemblies.start', target: { hostId: 'dune', engineId: 'kiln', modelId: 'Birch-70B/oakworks/Q4/birch.gguf', gpuUuids: ['GPU-z'] } }];", picks("params.read", "edit")),
     "[seen(v.at('system-right', 'catalog.read')), seen(v.at('system-right', 'assemblies.stop')), seen(v.at('system-right', 'assemblies.start')), " + CHIPS + ".at(-1)]",
     said(["Читать каталог машины reef (уже нет) Изменить", "Останавливать назначенную сборку reef (уже нет): c9 (уже нет) Изменить", "Запускать свой черновик dune: Kiln Birch-70B Q4 на GPU-z (уже нет) Изменить", ["g77 (уже нет)", True]]),
     "чего в Караване больше нет, то названо своим ID и словами «уже нет»"),
    # That the settings were read is said by the answer about the models' files alone: until it comes, what the lists have not is not known to be gone (#768).
    ("gone-unsure", before(ACCOUNT + ".grants = [{ action: 'assemblies.stop', target: { hostId: 'reef', cellId: 'c9' } }, { action: 'assemblies.start', target: { hostId: 'dune', engineId: 'kiln', modelId: 'Birch-70B/oakworks/Q4/birch.gguf', gpuUuids: ['GPU-a', 'GPU-z'] } }]; it.refuses['/api/models/unused'] = refused(502, 'away');",
     " const names = () => " + RIGHTS + ".filter((one) => /reef|dune/.test(one)), gone = () => names().map((one) => one.split('(уже нет)').length - 1), first = names(); v.mend(); await v.beat(); const told = gone(); v.cut('/api/models/unused'); await v.beat();"), "[first, told, gone()]", said([["Запускать свой черновик dune: Kiln Birch-70B Q4 на RTX 3090, GPU-z Изменить", "Останавливать назначенную сборку reef: c9 Изменить"], [1, 2], [0, 0]]),
     "о файлах моделей не ответили: чего нет в списках, то названо одним ID, остальное по имени; ответили — «уже нет» на месте; снова отказ — снова один ID"),
    ("settings-unread-unsure", before("it.unreads(['admin-state']); it.refuses['/api/models/unused'] = refused(502, 'away');"), RIGHTS + ".filter((one) => one.includes('dune'))", said(["Читать каталог машины dune Изменить", "Готовить черновик сборки dune: Kiln Birch-70B Q4 на GPU-a · Reed en, es на процессоре Изменить",
     "Запускать свой черновик dune: Kiln Birch-70B Q4 на GPU-a Изменить", "Останавливать назначенную сборку dune: c1 Изменить"]), "то же, а файл настроек не прочитан: машины, карты и сборки названы одними ID"),
    ("list-unread", before("it.answers['/api/auth/agents'].resources.engines = null; " + ACCOUNT + ".grants.push({ action: 'sets.write', target: { engineId: 'kiln' } });", " const line = seen(v.at('system-right', 'sets.write'));" + picks("sets.write", "edit")),
     "[line, seen(v.at('system-right-picker'))]", said(["Сохранять наборы параметров kiln Изменить", "Для каких движков Караван не прочитал этот список: выбрать нечего. kiln Сохранить Отмена"]), "контроллер не прочитал движки: ID стоит как есть, и сказано почему"),
    # While the main file of the settings does not read, the controller gives its machines and assemblies as empty lists, with no word of why (#768).
    ("settings-unread", before("it.unreads(['admin-state']);", " const names = () => [" + RIGHTS + ".filter((one) => one.includes('dune')), " + LINES + ".filter((one) => one.includes('Останавливать')).at(-1)].flat(); const told = names();" + picks("catalog.read", "edit") + " const hosts = seen(v.at('system-right-picker'));"
     + picks("assemblies.stop", "edit") + " const cells = seen(v.at('system-right-picker')), form = v.at('system-right-more') !== null; await v.hook('system-right-shut'); v.caravan.unreads([]); await v.beat();"),
     "[told, hosts, cells, form, names()]", said([["Читать каталог машины dune Изменить", "Готовить черновик сборки dune: kiln Birch-70B Q4 на GPU-a · reed en, es на процессоре Изменить", "Запускать свой черновик dune: kiln Birch-70B Q4 на GPU-a Изменить",
            "Останавливать назначенную сборку dune: c1 Изменить", "22.12, 08:00 Останавливать назначенную сборку c1 принято"],
           "На каких машинах Караван не прочитал этот список: выбрать нечего. dune Сохранить Отмена", "Какие сборки Караван не прочитал этот список: выбрать нечего. c1 · dune Сохранить Отмена", False,
           ["Читать каталог машины dune Изменить", "Готовить черновик сборки dune: Kiln Birch-70B Q4 на RTX 3090 · Reed en, es на процессоре Изменить", "Запускать свой черновик dune: Kiln Birch-70B Q4 на RTX 3090 Изменить",
            "Останавливать назначенную сборку dune: birch Изменить", "22.12, 08:00 Останавливать назначенную сборку birch принято"]]), "файл настроек не прочитан: машины, карты и сборки названы своими ID, а не «уже нет», и выбор говорит, почему выбирать нечего; прочитан — имена на месте"),
    ("settings-unread-amid", OPEN + picks("assemblies.start", "edit") + " await v.hook('system-right-more'); await v.hook('system-right-card', 'GPU-b'); await v.type('system-right-type', 'q8 FERN'); v.caravan.unreads(['admin-state']); await v.beat(); const told = seen(v.at('system-right-picker'));"
     " v.caravan.unreads([]); await v.beat();", "[told, v.at('system-right-card', 'GPU-b').getAttribute('aria-pressed'), v.at('system-right-type').value, " + FOUND + "]",
     said(["Какие модели и на чём Караван не прочитал этот список: выбрать нечего. kiln · Birch-70B Q4 · GPU-a · dune reed · en · процессор · dune reed · es · процессор · dune Сохранить Отмена", "true", "q8 FERN", ["Fern-2B Q8"]]),
     "файл настроек перестал читаться, пока выбирают модель: не «ничего не нашлось», а причина; прочитан снова — карты и слова поиска на месте"),
    ("not-here", before("it.answers['/api/auth/agents'].actions.push({ id: 'moons.turn', fields: ['moonId'] }); " + ACCOUNT + ".grants.push({ action: 'suns.turn', target: { sunId: 'one' } });"),
     "[seen(v.at('system-right', 'moons.turn')), v.at('system-right-turn', 'moons.turn').disabled, seen(v.at('system-right', 'suns.turn')), v.at('system-right-turn', 'suns.turn').disabled, seen(v.at('system-rights-count'))]",
     said(["moons.turn На этой странице выдать нельзя", True, 'suns.turn {"sunId":"one"}', False, "7 из 16"]), "право, которого страница не знает, видно: снять можно, выдать нельзя"),
    ("moved", OPEN + " v.caravan.answers['/api/auth/agents'].accounts[0].revision = 9;" + picks("weightEndings.write") + " const told = seen(v.at('system-row-refusal', 'agents'));" + picks("weightEndings.write"),
     "[told, v.at('system-row-refusal', 'agents') === null, v.caravan.asked]",
     said(["Запись агента изменили в другом месте. Посмотрите на неё и нажмите ещё раз.", True, [grants(right("weightEndings.write")), grants(right("weightEndings.write"), revision=9)]]), "запись изменили в другом месте: права прочитаны заново, второе нажатие проходит"),
    ("taken-amid", OPEN + ELSEWHERE + picks("catalog.read", "edit") + " elsewhere(less('catalog.read')); await v.beat(); await v.hook('system-right-chip', 'oasis'); await v.hook('system-right-save');"
     " const told = [" + TOLD + ", " + CHIPS + ", v.at('system-right-save').disabled]; await v.hook('system-right-chip', 'oasis'); await v.hook('system-right-save');",
     "[told, " + SENT_AT + ", of('catalog.read'), seen(v.at('system-right', 'catalog.read'))]",
     said([[MOVED, [["dune", False], ["oasis", False]], True], [4, 9], ["oasis"], "Читать каталог машины oasis Изменить"]),
     "право сняли в другом окне, пока открыт его выбор: запрос получает отказ, выбор показывает нынешние права, второе нажатие отправляет их и то, что добавили заново"),
    ("taken-amid-unheard", OPEN + ELSEWHERE + picks("catalog.read", "edit") + " elsewhere(less('catalog.read')); await v.hook('system-right-chip', 'oasis'); await v.hook('system-right-save');",
     "[" + TOLD + ", " + CHIPS + ", " + SENT_AT + ", v.caravan.answers['/api/auth/agents'].accounts[0].grants.some((one) => one.action === 'catalog.read')]", said([MOVED, [["dune", False], ["oasis", False]], [4], False]),
     "то же, когда страница ещё не перечитала агентов: снятое право не вернулось"),
    ("taken-groups-amid", HERALD + ELSEWHERE + picks("params.read", "edit") + " elsewhere({ grants: [] }, 1); await v.hook('system-right-chip', 'Group 3'); await v.hook('system-right-save'); const once = " + CHIPS + ".some(([, on]) => on); elsewhere({ name: 'herald' }, 1);"
     " v.caravan.answers['/api/auth/agents'].accounts[1].revision = 12; await v.hook('system-right-chip', 'Group 5'); await v.hook('system-right-save');", "[once, " + CHIPS + ".some(([, on]) => on), " + SENT_AT + "]", "[false, false, [2, 9]]",
     "сняли право на все группы: после отказа ни одна группа сама не отмечена, и после второго отказа тоже"),
    ("widened-amid", OPEN + ELSEWHERE + picks("catalog.read", "edit") + " elsewhere({ grants: [...v.caravan.answers['/api/auth/agents'].accounts[0].grants, { action: 'catalog.read', target: { hostId: 'oasis' } }] }); await v.beat(); await v.hook('system-right-save');",
     "[v.caravan.asked, seen(v.at('system-right', 'catalog.read'))]", said([[], "Читать каталог машины dune, oasis Изменить"]), "право расширили в другом окне, а здесь ничего не меняли: ничего не отправлено"),
    ("own-amid", OPEN + ELSEWHERE + picks("catalog.read", "edit") + picks("weightEndings.write") + " await v.hook('system-right-chip', 'oasis'); await v.hook('system-right-save');",
     "[v.at('system-row-refusal', 'agents') === null, " + SENT_AT + ", of('catalog.read'), of('weightEndings.write').length]", said([True, [4, 5], ["dune", "oasis"], 1]), "пока открыт выбор, на этой же странице дали другое право: это своя правка, отказа нет, и дано оба"),
    ("own-over-else", OPEN + ELSEWHERE + picks("catalog.read", "edit") + " elsewhere(less('catalog.read')); await v.beat();" + picks("weightEndings.write") + " await v.hook('system-right-chip', 'oasis'); await v.hook('system-right-save');",
     "[" + TOLD + ", " + SENT_AT + ", " + CHIPS + "]", said([MOVED, [9, 4], [["dune", False], ["oasis", False]]]), "своя правка поверх чужой чужую не прячет"),
    ("else-over-switch", OPEN + ELSEWHERE + picks("catalog.read", "edit") + " elsewhere(less('catalog.read'));" + picks("weightEndings.write"), "[" + TOLD + ", " + CHIPS + "]", said([MOVED, [["dune", False], ["oasis", False]]]),
     "об изменённой записи узнали от соседнего выключателя: открытый выбор тоже собран заново"),
    ("else-over-other", OPEN + ELSEWHERE + " const { get } = v.page; let go; const held = new Promise((free) => { go = free; }); v.page.get = async (path, how) => { if (how?.method === 'POST') await held; return get(path, how); }; elsewhere({ name: 'pathfinder' });"
     " await v.hook('system-token-revoke'); await v.hook('system-agent', 'herald');" + " const waits = v.at('system-right-edit', 'params.read').disabled; go(); await settle(); const told = " + TOLD + ";" + picks("params.read", "edit"),
     "[waits, told, " + CHIPS + ".every(([, on]) => on)]", said([True, MOVED, True]), "отказ пришёл, когда открыт уже другой агент: до ответа его права не меняют, после — меняют"),
    ("change-unread", OPEN + " v.caravan.refuses['POST /api/auth/agents'] = refused(409, UNREAD.error, UNREAD);" + picks("weightEndings.write"), "seen(v.at('system-row-refusal', 'agents'))", said(UNREAD), "Караван не прочёл настройки: строка говорит это, а не «запись изменили»"),
    ("change-gone", OPEN + " v.caravan.refuses['POST /api/auth/agents'] = refused(404, 'agent account not found', { key: 'agentAccountGone', params: {} });" + picks("weightEndings.write"), TOLD, said("Записи этого агента больше нет."),
     "запись удалили, пока её меняли: отказ на языке страницы (#772)"),
    ("revoke-none", OPEN + " v.caravan.refuses['POST /api/auth/agents'] = refused(409, 'agent account has no token', { key: 'agentAccountNoToken', params: {} }); await v.hook('system-token-revoke');", TOLD,
     said("У этого агента нет токена: отзывать нечего."), "токена уже нет: отказ говорит своё, а не «запись изменили, нажмите ещё раз» (#772)"),
    ("busy", OPEN + " let answer; const ask = v.page.get; v.page.get = (path, options) => (options?.method === 'POST' ? new Promise((done) => { answer = () => done(ask(path, options)); }) : ask(path, options));" + picks("models.download", "edit") + picks("weightEndings.write")
     + " const shut = () => [['system-right-turn', 'params.read'], ['system-right-edit', 'catalog.read'], ['system-right-save'], ['system-token-issue'], ['system-token-revoke'], ['system-event-give', 'assemblies.startAssigned']].map(([hook, id]) => v.at(hook, id).disabled); const during = shut(); answer(); await settle();", "[during, shut()]", said([[True] * 6, [False] * 6]),
     "пока запись меняется, всё, что изменило бы её ещё раз, ждёт ответа"),

    # ── models and assemblies
    ("models", OPEN + picks("drafts.prepare", "edit") + " const were = " + CHIPS + "; await v.hook('system-right-more'); const form = v.at('system-right-picker').querySelectorAll('.agent-line').map((one) => seen(one)), found = " + FOUND + ";",
     "[were, form, found]", said([[["Kiln · Birch-70B Q4 · RTX 3090 · dune", True], ["Reed · en · процессор · dune", True], ["Reed · es · процессор · dune", True]],
                                  ["Машина dune oasis", "Карты RTX 3090 RTX 5090 Только процессор", "Движок Kiln Reed"], ["Cedar-8B Q4 (1)", "Cedar-8B Q4 (2)", "Fern-2B Q8", "Birch-70B Q2", "Birch-70B Q4", "Sprout-1B Q4"]]),
     "модели — по именам; два файла одной папки различимы; движка без модели в списке нет"),
    ("one-machine", before("it.answers['/api/auth/agents'].resources.hosts.pop();", picks("drafts.prepare", "edit")), CHIPS + ".map(([words]) => words)", said(["Kiln · Birch-70B Q4 · RTX 3090", "Reed · en · процессор", "Reed · es · процессор"]), "в Караване одна машина: её имени в выборе нет"),
    ("model-add", OPEN + picks("assemblies.start", "edit") + " await v.hook('system-right-more'); await v.hook('system-right-card', 'GPU-b'); await v.type('system-right-type', 'q8 FERN'); const found = " + FOUND + "; await v.hook('system-right-find', 'Fern-2B/pinelab/Q8/fern.gguf'); const pressed = v.at('system-right-find', 'Fern-2B/pinelab/Q8/fern.gguf').getAttribute('aria-pressed'); await v.hook('system-right-save');",
     "[found, pressed, v.caravan.asked[0][1].grants.filter((one) => one.action === 'assemblies.start'), seen(v.at('system-right', 'assemblies.start'))]",
     said([["Fern-2B Q8"], "true", [right("assemblies.start", **BIRCH), right("assemblies.start", **{**BIRCH, "modelId": "Fern-2B/pinelab/Q8/fern.gguf", "gpuUuids": ["GPU-a", "GPU-b"]})],
           "Запускать свой черновик dune: Kiln Birch-70B Q4 на RTX 3090 · Kiln Fern-2B Q8 на RTX 3090, RTX 5090 Изменить"]), "модель найдена словами и дана на двух картах"),
    ("model-cut", OPEN + picks("assemblies.start", "edit") + " await v.hook('system-right-more'); await v.hook('system-right-card', 'GPU-b'); await v.type('system-right-type', 'q8 FERN'); v.cut(); await v.beat(); const told = [" + CHIPS + ", v.at('system-right-card', 'GPU-b').getAttribute('aria-pressed'), v.at('system-right-type').value, " + FOUND
     + ", seen(v.at('system-right-picker').hit('.agent-more > .sys-soft'))]; v.mend(); await v.hook('system-right-find', 'Fern-2B/pinelab/Q8/fern.gguf'); await v.hook('system-right-save');", "[told, v.caravan.asked[0][1].grants.at(-1)]",
     said([[[["Kiln · Birch-70B Q4 · RTX 3090 · dune", True], ["Reed · en · процессор · dune", False], ["Reed · es · процессор · dune", False]], "true", "q8 FERN", ["Fern-2B Q8"], "Не прочитано: away"], right("assemblies.start", **{**BIRCH, "modelId": "Fern-2B/pinelab/Q8/fern.gguf", "gpuUuids": ["GPU-a", "GPU-b"]})]),
     "связь пропала, пока выбирают модель: выбранное, карты, слова поиска и список на месте, причина рядом, и сохранить можно"),
    ("assembly-cut", OPEN + picks("assemblies.restart") + " await v.hook('system-right-more'); const were = " + FOUND + "; v.cut('/api/topology'); await v.beat();", "[were, " + FOUND + "]", said([["birch dune", "c3 oasis", "es dune"]] * 2), "доску не прочли в этот раз: сборки в открытом выборе названы по-прежнему"),
    ("model-cpu", OPEN + picks("assemblies.start", "edit") + " await v.hook('system-right-more'); await v.hook('system-right-cpu', 'cpu'); const select = v.at('system-right-engine'); select.value = 'reed'; v.doc.fire('change', { target: select }); await settle(); const found = " + FOUND + "; await v.hook('system-right-find', 'es'); await v.hook('system-right-save');",
     "[found, v.caravan.asked[0][1].grants.filter((one) => one.action === 'assemblies.start').at(-1)]", said([["en", "es"], right("assemblies.start", **VOICE, modelId="es")]), "движок со своей таблицей: её слова; без карт — на процессоре"),
    ("model-host", OPEN + picks("assemblies.start", "edit") + " await v.hook('system-right-more'); await v.hook('system-right-host', 'oasis');", "seen(v.at('system-right-picker').querySelectorAll('.agent-line')[1])", said("Карты Только процессор"), "у машины нет карт: остаётся процессор"),
    ("model-lists", "const v = await Visit.open({ before: (it) => { const said = it.answers['/api/state'], row = (path, over = {}) => ({ path, kind: 'model', format: 'gguf', ...over }); said.models = [row('Birch-70B/oakworks/Q4/birch-00001-of-00002.gguf'), row('Birch-70B/oakworks/Q4/birch-00002-of-00002.gguf'), row('Birch-70B/pinelab/Q4/birch.gguf'), row('Birch-70B/oakworks/F16/eyes.gguf', { kind: 'mmproj' })]; said.artifacts = [{ path: 'Hazel-9B/mosswood/NVFP4', kind: 'safetensors' }]; it.answers['/api/auth/agents'].resources.assemblies[0].modelId = 'elsewhere/hazel'; } }); await v.unfold('agents');"
     + picks("assemblies.start", "edit") + " await v.hook('system-right-more');", FOUND, said(["Birch-70B Q4 (oakworks)", "Birch-70B Q4 (pinelab)", "elsewhere"]),
     "части одной модели — одна строка, одноимённые названы по автору, модель вне библиотеки видна по сборке, чужой вид файлов не предложен"),
    ("model-none", OPEN + picks("assemblies.start", "edit") + " await v.hook('system-right-more'); await v.type('system-right-type', 'no such');", "[" + FOUND + ", v.at('system-right-picker').hit('.agent-finds').textContent.includes('Ничего не нашлось')]", said([[], True]), "ничего не нашлось: так и сказано"),
    ("model-unread", before("it.refuses['/api/state'] = refused(503, 'away');", picks("assemblies.start", "edit") + " await v.hook('system-right-more'); const told = seen(v.at('system-right-picker').hit('.agent-more')); v.caravan.refuses = {}; await v.page.read(); const found = " + FOUND + ";"
     " await v.hook('system-right-find', 'Fern-2B/pinelab/Q8/fern.gguf'); await v.hook('system-right-save');"), "[told, found.length, v.caravan.asked[0]?.[1].grants.filter((one) => one.action === 'assemblies.start').at(-1)]",
     said(["Машина dune oasis Карты RTX 3090 RTX 5090 Только процессор Не прочитано: away", 6, right("assemblies.start", **{**BIRCH, "modelId": "Fern-2B/pinelab/Q8/fern.gguf"})]),
     "модели ещё не прочитаны: форма говорит это, а не «ничего не нашлось»; прочитали — они в открытой форме"),
    ("model-find-stands", OPEN + picks("assemblies.start", "edit") + " await v.hook('system-right-more'); await v.type('system-right-type', 'fern'); for (const _ of [1, 2]) await v.hook('system-row-toggle', 'agents');", "[v.at('system-right-type').value, " + FOUND + "]", said(["fern", ["Fern-2B Q8"]]),
     "строку закрыли и открыли: поле говорит, по каким словам отобраны модели"),
    ("near", OPEN + picks("assemblies.startAssigned"), CHIPS, said([["birch · dune", False]]), "право запускать предлагает сборку, которую агент уже останавливает"),
    ("assemblies", OPEN + picks("assemblies.startAssigned") + " await v.hook('system-right-more'); const found = " + FOUND + "; await v.hook('system-right-find', 'c2'); await v.hook('system-right-save');",
     "[found, v.caravan.asked, seen(v.at('system-right', 'assemblies.startAssigned'))]", said([["birch dune", "c3 oasis карты неизвестны (выкл)", "es dune"], [grants(right("assemblies.startAssigned", **VOICE, modelId="es", cellId="c2"))], "Запускать назначенную сборку dune: es Изменить"]),
     "сборка дана по имени, цель права — как её считает контроллер; без карт её запуск не дать"),
    ("assembly-nameless", before("Object.assign(it.answers['/api/auth/agents'].resources.assemblies[2], { engineId: 'clerk', modelId: '', gpuUuids: [] });", picks("assemblies.startAssigned") + " await v.hook('system-right-more');"), "seen(v.at('system-right-find', 'c3'))",
     said("c3 oasis модель не названа"), "у сборки нет модели: её запуск не дать, и сказано почему"),
    ("assembly-stop", OPEN + picks("assemblies.stop", "edit") + " await v.hook('system-right-more'); await v.type('system-right-type', 'oasis'); const found = " + FOUND + "; await v.hook('system-right-find', 'c3'); await v.hook('system-right-save');", "[found, v.caravan.asked[0][1].grants.filter((one) => one.action === 'assemblies.stop')]",
     said([["c3 oasis"], [right("assemblies.stop", hostId="dune", cellId="c1"), right("assemblies.stop", hostId="oasis", cellId="c3")]]), "остановить можно любую сборку, ищется она и по машине"),

    # ── the journal
    ("journal", OPEN, LINES, said([
        "25.12, 07:50 Менять айдишники движков и переходники 2 раза подряд сохранено",
        "25.12, 07:48 Дано право: Менять айдишники движков и переходники, читать текст переходников целиком · Останавливать назначенную сборку dune: birch Снято право: Читать алиасы параметров Group 2 сделал администратор mira",
        "25.12, 07:00 Запускать назначенную сборку es 3 раза подряд отказано: нет права Дать право", "24.12, 08:00 Скачивать модели в библиотеку local · oakworks/Cedar-8B принято",
        "23.12, 08:00 Менять форматы весов отказано: нет права Дать право", "22.12, 08:00 Останавливать назначенную сборку birch принято"]),
     "журнал словами: правка прав говорит, что изменилось, одно и то же подряд — одна строка"),
    ("journal-more", OPEN + " const more = seen(v.at('system-journal-more')); await v.hook('system-journal-more');", "[more, " + LINES + ".slice(6), v.at('system-journal-more') === null]",
     said(["Показать ещё 2", ["21.12, 08:00 Токен выдан сделал администратор mira", "20.12, 08:00 Запись создана сделал администратор mira"], True]), "остальное — по кнопке"),
    ("journal-tabs", OPEN + " const tabs = v.row('agents').querySelectorAll('[data-t=\"system-journal-tab\"]').map((one) => seen(one)); await v.hook('system-journal-tab', 'refused'); const no = " + LINES + ".length; await v.hook('system-journal-tab', 'admin');", "[tabs, no, " + LINES + ".length]",
     said([["Всё 11", "Отказы 4", "Токен и права 3"], 2, 3]), "вкладки считают события, а не строки"),
    ("journal-repeats", "const v = await Visit.open({ before: (it) => { const one = it.events[3]; it.events = [one, { ...one, at: one.at - 90, repeats: 2 }, { ...one, at: one.at - 200, target: { cellId: 'c1' }, repeats: null }]; } }); await v.unfold('agents');",
     "[" + LINES + ", v.at('system-journal-tab', 'refused') && seen(v.at('system-journal-tab', 'refused'))]",
     said([["25.12, 07:00 Запускать назначенную сборку es 5 раз подряд отказано: нет права Дать право", "25.12, 06:56 Запускать назначенную сборку birch отказано: нет права Дать право"], "Отказы 6"]),
     "отказы подряд складываются с повторами, которые сосчитал контроллер; другая сборка — другая строка"),
    ("journal-id", OPEN, "v.row('agents').querySelectorAll('[data-t=\"system-event\"]').slice(0, 3).map((one) => one.querySelectorAll('span').map((it) => it.getAttribute('title')).filter(Boolean))", said([["ID операции: op-9"], ["ID операции: op-7"], []]),
     "ID операции — под мышью; у отказа до операции его нет"),
    ("journal-seek", OPEN + " v.at('system-journal-seek').value = ' op-5 '; await v.send('system-journal-seek'); const found = " + LINES + "; await v.type('system-journal-seek', ''); const whole = " + LINES + ".length; v.at('system-journal-seek').value = 'op-99'; v.doc.fire('change', { target: v.at('system-journal-seek') }); await settle();",
     "[found, whole, " + LINES + ".length, v.body('agents').endsWith('Операции с таким ID в журнале нет.')]", said([["24.12, 08:00 Скачивать модели в библиотеку local · oakworks/Cedar-8B принято"], 6, 0, True]), "поиск по ID операции; пустое поле возвращает журнал"),
    ("journal-empty", HERALD, "v.body('agents').endsWith('Записей нет')", "true", "журнал пуст: так и сказано"),
    ("journal-kept", "const v = await Visit.open({ before: (it) => { it.events = Array.from({ length: 100 }, (_, at) => ({ ...it.events[4], at: NOW - at * 60, target: { storeId: 'local', repo: `oakworks/m${at}` } })); } }); await v.unfold('agents'); const early = v.body('agents').includes('не больше'); for (let i = 0; i < 5; i++) await v.hook('system-journal-more');",
     "[early, v.body('agents').endsWith('Страница показывает последние записи: не больше 100.')]", "[false, true]", "контроллер отдаёт последние 100: в конце это сказано"),
    ("journal-unread", before("it.refuses['/api/auth/agent-audit'] = refused(500, 'the journal is broken');"), "[seen(v.at('system-journal-unread')), v.at('system-journal-seek') === null]", said(["Не прочитано: the journal is broken", True]), "журнал не прочитан: права на месте, причина словами"),
    ("journal-cut", OPEN + " v.cut('/api/auth/agent-audit'); await v.beat(); const told = [seen(v.at('system-journal-unread')), v.at('system-journal-seek') !== null, " + LINES + ".length]; v.mend(); await v.beat();", "[told, " + LINES + ".length]",
     said([["Не прочитано: away", True, 0], 6]), "журнал не прочитан в этот раз: его строк нет, причина словами, поле поиска на месте"),
    ("journal-refusals", "const { AgentJournal } = await j('agent-journal.js'); const told = ['insufficient_scope', 'invalid_parameter', 'not_found', 'unverified', 'revision_changed', 'token_not_current', 'made_up'].map((code) => AgentJournal.ended({ actorKind: 'agent', result: 'refused', code })); const how = ['ok', 'accepted', 'allowed', 'looked', 'conflict', 'failed', 'made-up'].map((result) => AgentJournal.ended({ actorKind: 'agent', result }).words);",
     "[told.every((one) => one.refused), told.map((one) => one.words.replace('отказано: ', '')), how]",
     said([True, ["нет права", "неверный запрос", "не нашлось", "Караван не смог проверить", "данные уже изменились", "токен уже не действует", "made_up"], ["сохранено", "принято", "можно", "проверено", "не вышло: данные уже изменились", "не вышло", "made-up"]]),
     "каждый исход словами; незнакомый стоит как есть"),
    ("journal-deleted", "const { AgentJournal } = await j('agent-journal.js'); const { AgentPlaces } = await j('agent-places.js'); const { AgentRights } = await j('agent-rights.js'); const book = new AgentJournal([], new AgentPlaces({ resources: {} }), new AgentRights(null, []));",
     "book.what({ event: { action: 'delete', target: { agentId: 'agent-three', name: 'scribe', grants: [] } }, times: 1 }).replace(/<[^>]+>/g, '')", said("Запись удалена scribe"), "удалённый агент назван в журнале именем"),
    ("journal-not-moved", "const v = await Visit.open({ before: (it) => { it.events = [{ ...it.events[2], target: { before: [], after: [] } }]; } }); await v.unfold('agents');", LINES, said(["25.12, 07:48 Права не изменились сделал администратор mira"]), "запись прав, которая ничего не изменила"),

    # ── a right from the line of its refusal
    ("give", OPEN + " await v.hook('system-event-give', 'assemblies.startAssigned'); const chips = " + CHIPS + ", kept = [v.at('system-right-picker').getAttribute('data-t-id'), v.doc.activeElement === v.at('system-right-save')]; await v.hook('system-right-save');", "[kept, chips, v.caravan.asked, v.at('system-event-give', 'assemblies.startAssigned') === null]",
     said([["assemblies.startAssigned", True], [["birch · dune", False], ["es · dune", True]], [grants(right("assemblies.startAssigned", **VOICE, modelId="es", cellId="c2"))], True]), "право из строки отказа: выбрано то, в чём отказали, и кнопка ушла, когда право дано"),
    ("give-amid", OPEN + ELSEWHERE + " await v.hook('system-event-give', 'assemblies.startAssigned'); elsewhere({ name: 'pathfinder' }); await v.hook('system-right-save'); const told = [" + TOLD + ", " + CHIPS + ".filter(([, on]) => on).length]; await v.hook('system-right-save');",
     "[told, " + SENT_AT + ", v.caravan.asked.at(-1)[1].grants.at(-1)]", said([[MOVED, 1], [4, 9], right("assemblies.startAssigned", **VOICE, modelId="es", cellId="c2")]), "право дают из строки отказа, а запись изменили: то, о чём просит строка, после отказа отмечено снова"),
    ("give-whole", OPEN + " await v.hook('system-event-give', 'weightEndings.write');", "[v.caravan.asked, v.at('system-event-give', 'weightEndings.write') === null]", said([[grants(right("weightEndings.write"))], True]), "право на весь Караван даётся из строки отказа одним нажатием"),
    ("give-not", "const v = await Visit.open({ before: (it) => { it.events = ['insufficient_scope', 'invalid_parameter', 'token_not_current', 'revision_changed'].map((code, at) => ({ ...it.events[3], at: NOW - at, code })); } }); await v.unfold('agents');",
     "[" + LINES + ".length, v.row('agents').querySelectorAll('[data-t=\"system-event-give\"]').map((one) => one.closest('li').querySelectorAll('span').map(seen).includes('отказано: нет права'))]", said([4, [True]]),
     "отказали не из-за права — в параметре, в ключе, в номере записи: права строка не предлагает"),
    ("give-groups", "const v = await Visit.open({ before: (it) => { it.events = [{ ...it.events[3], action: 'params.read', target: { groupId: 'g4' } }]; } }); await v.unfold('agents'); await v.hook('system-event-give', 'params.read');", CHIPS + ".filter(([, on]) => on)", said([["Group 4", True]]),
     "отказали в одной группе: выбрана она одна, а не все"),
    ("give-draft", "const v = await Visit.open({ before: (it) => { it.events = [{ ...it.events[3], action: 'assemblies.start', target: { draftId: 'd-17', revision: 2 } }, ...it.events]; } }); await v.unfold('agents'); const line = " + LINES + "[0]; await v.hook('system-event-give', 'assemblies.start'); const chips = " + CHIPS
     + "; await v.hook('system-right-chip', chips.find(([, on]) => !on)[0]); await v.hook('system-right-save');", "[line, chips, v.caravan.asked.length, " + LINES + ".filter((one) => one.includes('черновик d-17'))]",
     said(["25.12, 07:00 Запускать свой черновик черновик d-17 3 раза подряд отказано: нет права Дать право",
           [["Kiln · Birch-70B Q4 · RTX 3090 · dune", True], ["Reed · en · процессор · dune", False], ["Reed · es · процессор · dune", False]], 1, ["25.12, 07:00 Запускать свой черновик черновик d-17 3 раза подряд отказано: нет права"]]),
     "черновик в отказе назван номером: выбирают модель, и когда право дано, кнопка уходит"),
    ("give-covered", "const { AgentJournal } = await j('agent-journal.js'); const { AgentPlaces } = await j('agent-places.js'); const { AgentRights } = await j('agent-rights.js'); const target = (cards, over = {}) => ({ hostId: 'dune', engineId: 'kiln', modelId: 'm', gpuUuids: cards, ...over }); const rights = new AgentRights({ grants: [{ action: 'assemblies.start', target: target(['a', 'b']) }] }, [{ id: 'assemblies.start', fields: ['hostId', 'engineId', 'modelId', 'gpuUuids'] }]);",
     "[target(['a']), target(['b', 'a']), target([]), target(['c']), target(['a'], { modelId: 'n' })].map((one) => rights.covers('assemblies.start', one))", "[true, true, false, false, false]", "право на две карты покрывает одну из них, но не процессор и не чужую карту"),

    ("journal-seek-stands", OPEN + " v.at('system-journal-seek').value = 'op-3'; await v.send('system-journal-seek'); for (const _ of [1, 2]) await v.hook('system-row-toggle', 'agents'); const again = [v.at('system-journal-seek').value, " + LINES + ".length]; await v.hook('system-agent', 'herald');", "[again, v.at('system-journal-seek').value || '']",
     said([["op-3", 1], ""]), "строку закрыли и открыли: поле говорит, что ищут; у другого агента поле пустое, и журнал его весь"),
    ("journal-slow", OPEN + " const [[beat]] = v.beats, get = v.page.get, held = []; v.page.get = async (path, how) => { const said = await get(path, how); if (path.includes('agent-audit')) await new Promise((free) => held.push(free)); return said; };"
     " v.caravan.events = v.caravan.events.slice(-1); for (const _ of [1, 2]) { beat(); await settle(); } const asked = held.length; held[0](); await settle();", "[asked, " + LINES + "]", said([1, ["20.12, 08:00 Запись создана сделал администратор mira"]]), "журнал идёт дольше такта страницы: второй раз его не спрашивают, и ответ не потерян"),
    ("journal-amid", OPEN + " const [[beat]] = v.beats, get = v.page.get, held = []; v.page.get = async (path, how) => { const said = await get(path, how); if (path.includes('agent-audit')) await new Promise((free) => held.push(free)); return said; };"
     " beat(); await settle();" + picks("engine_ids.write") + " const asked = held.length; held.reverse().forEach((go) => go()); await settle();", "[asked, " + LINES + "[0]]", said([2, "25.12, 08:00 Снято право: Менять айдишники движков и переходники, читать текст переходников целиком сделал администратор mira"]),
     "право сменили, пока журнал ещё читался: журнал спрошен заново, и новая запись в нём есть"),

    # ── a new agent
    ("add", OPEN + " await v.hook('system-agent-add'); const at = v.doc.activeElement === v.at('system-agent-name'); v.at('system-agent-name').value = ' scribe '; await v.send('system-agent-form');", "[at, v.caravan.asked, v.at('system-agent-form') === null, v.at('system-agent', 'scribe').getAttribute('aria-pressed'), v.fact('agents', 'token')]",
     said([True, [["auth/agents", {"action": "create", "name": "scribe"}]], True, "true", "ещё не выдан Выдать токен… Удалить запись…"]), "новый агент: запись создана и открыта"),
    ("add-wrong", OPEN + " await v.hook('system-agent-add'); const told = []; for (const name of ['  ', 'herald']) { v.at('system-agent-name').value = name; await v.send('system-agent-form'); told.push(seen(v.at('system-agent-said'))); }", "[told, v.caravan.asked]", said([["Впишите имя.", "herald уже есть. Впишите другое имя."], []]), "без имени и с занятым именем не отправлено"),
    ("add-refused", OPEN + " await v.hook('system-agent-add'); v.caravan.refuses['POST /api/auth/agents'] = refused(500, 'disk is full'); v.at('system-agent-name').value = 'scribe'; await v.send('system-agent-form');", "[seen(v.at('system-agent-said')), v.at('system-agent-name').value]", said(["disk is full", "scribe"]), "контроллер отказал: причина в форме, имя на месте"),
    ("add-cut", OPEN + " await v.hook('system-agent-add'); v.at('system-agent-name').value = 'scribe'; v.cut(); await v.beat(); const told = [v.says('agents'), v.at('system-agent-name').value, seen(v.at('system-row-unread', 'agents'))]; v.mend(); await v.beat();",
     "[told, v.at('system-agent-name').value, v.says('agents')[0], v.at('system-row-unread', 'agents')]", said([[["none", "Не прочитано: away"], "scribe", "Не прочитано: away. Страница спросит ещё раз сама, через полминуты."], "scribe", "good", None]), "агентов не прочли, пока открыта форма: имя на месте, причина рядом, точка серая"),
    ("add-unread", OPEN + " await v.hook('system-agent-add'); v.at('system-agent-name').value = 'scribe'; v.caravan.refuses['/api/auth/agents'] = refused(503, 'away'); await v.send('system-agent-form'); v.caravan.refuses = {}; await v.page.read();",
     "v.fact('agents', 'number')", said("agent-scribe"), "запись добавлена, а список после неё не прочитан: прочитали позже — открыта новая запись, а не первая"),
    ("add-amid", OPEN + " await v.hook('system-agent-add'); v.at('system-agent-name').value = 'scribe'; const get = v.page.get, held = []; v.page.get = async (path, how) => { if (path === '/api/auth/agents' && !how) await new Promise((free) => held.push(free)); return get(path, how); };"
     " await v.send('system-agent-form'); v.page.paint(); const amid = v.body('agents'); held.shift()(); await settle();", "[amid, v.fact('agents', 'number')]", said(["pathfinder herald + Агент", "agent-scribe"]),
     "запись добавлена, а список ещё читается: строка не говорит, что агентов нет"),
    ("add-shut", OPEN + " await v.hook('system-agent-add'); await v.hook('system-agent-add-shut');", "[v.at('system-agent-form') === null, !!v.at('system-agent-add')]", "[true, true]", "форму можно закрыть"),
    ("switch", OPEN + picks("catalog.read", "edit") + " await v.hook('system-agent', 'herald');", "[v.at('system-right-picker') === null, v.fact('agents', 'number'), v.at('system-agent', 'pathfinder').getAttribute('aria-pressed')]", said([True, "agent-two", "false"]), "другой агент: начатый выбор закрыт"),
    ("arabic", OPEN + " await I.setLang('ar'); const names = v.at('system-right', 'drafts.prepare').hit('.sys-right-where').querySelectorAll('bdi').filter((one) => !one.querySelector('bdi')).map((one) => seen(one)); await I.setLang('ru');", "names",
     said(["dune", "Kiln", "Birch-70B Q4", "RTX 3090", "Reed", "en", "es"]), "в арабской строке имена стоят отдельно"),
]

if __name__ == "__main__":
    sys.exit(run("system agents", "._system_agents_probe.mjs", PREAMBLE, PINS, stubs="dialogs"))
