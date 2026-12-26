#!/usr/bin/env python3
"""The row «People and sign-ins» of /system (#768): who may open the caravan, from which device each of them is signed in, and what is closed by one button."""
import json
import sys

from _js_pins import run
from _js_system_page import PREAMBLE


def said(value):
    return json.dumps(value, ensure_ascii=False)


OPEN = "const v = await Visit.open(); await v.unfold('people');"
ENTRIES = "v.row('people').querySelectorAll('[data-t=\"system-entry\"]').map((one) => seen(one))"
FORM = OPEN + " await v.hook('system-person-add');"
#: What a person has typed and chosen in the form of a new one, and what stands in it.
TYPED = FORM + " v.at('system-person-new-name').value = 'nora'; v.at('system-person-new-password').value = 'eight888'; v.at('system-person-new-role').value = 'admin';"
HOLDS = "['name', 'password', 'role'].map((one) => v.at(`system-person-new-${one}`).value)"
WINDOW = OPEN + " await v.hook('system-person-password', 'otto');"
PINS = [
    ("line", "const v = await Visit.open();", "v.says('people')", said(["good", "2 человека · 5 входов, из них 2 старых", "Закрыть 2 старых"]), "сколько людей и входов, и кнопка для старых"),
    ("line-no-old", "const v = await Visit.open({ before: (it) => { const said = it.answers['/api/auth/overview']; said.sessions = said.sessions.filter((one) => !one.old); } }); await v.unfold('people');",
     "[v.says('people'), v.body('people').includes('Не заходили'), v.at('system-people-close-old') === null]", said([["good", "2 человека · 3 входа"], False, True]), "старых входов нет: нет ни слов о них, ни кнопки"),
    ("people", OPEN, "[seen(v.at('system-person', 'mira')), seen(v.at('system-person', 'otto'))]",
     said(["mira это вы · администратор · с 07.10 Сменить пароль…", "otto только смотрит · с 20.12 Сменить пароль… Сделать администратором Удалить…"]), "у своей записи только пароль, у чужой ещё роль и удаление"),
    ("entries", OPEN, ENTRIES, said([
        "Mac mira · этот браузер · вошёл 25.12, 01:00 · адрес 10.0.0.8", "Mac mira · сейчас открыт · вошёл 30.11, 08:00 · адрес 10.0.0.7", "iPhone otto · был 24.12, 17:00 · вошёл 21.12, 08:00 · адрес 10.0.0.9",
        "Скрипт на Python mira · был 30.11, 08:00 · вошёл 27.11, 08:00 · адрес 10.0.0.21", "Устройство не названо mira · был 16.12, 08:00 · вошёл 16.12, 08:00"]),
     "свой вход первым, у каждого устройство, время и адрес; неназванное устройство не угадано"),
    ("entry-own", OPEN, "[v.at('system-entry-close', 's2') === null, v.at('system-entry-close', 's1').getAttribute('aria-label')]", said([True, "Закрыть этот вход"]), "свой вход отсюда не закрыть"),
    ("machine", "const v = await Visit.open({ before: (it) => { it.host('oasis', { ip: '10.0.0.21' }); } }); await v.unfold('people');", "seen(v.at('system-entry', 's4'))",
     said("Скрипт на Python mira · был 30.11, 08:00 · вошёл 27.11, 08:00 · с машины oasis"), "адрес машины Каравана назван её именем"),
    ("one-person", "const v = await Visit.open({ before: (it) => { it.answers['/api/auth/overview'].users.pop(); } }); await v.unfold('people');", "[v.says('people')[1], seen(v.at('system-entry', 's2'))]",
     said(["1 человек · 5 входов, из них 2 старых", "Mac этот браузер · вошёл 25.12, 01:00 · адрес 10.0.0.8"]), "человек один: его имени у каждого входа нет"),
    ("not-seen", "const v = await Visit.open({ before: (it) => { it.answers['/api/auth/overview'].sessions[0].lastSeen = null; } }); await v.unfold('people');", "seen(v.at('system-entry', 's1'))",
     said("Mac mira · когда был, неизвестно · вошёл 30.11, 08:00 · адрес 10.0.0.7"), "когда входом пользовались, неизвестно: так и сказано"),
    ("clock-off", "const told = []; for (const ahead of [20 * MINUTE, -20 * MINUTE]) { const v = await Visit.open({ ahead, before: (it) => { it.answers['/api/auth/overview'].sessions[2].lastSeen = NOW - 10 * MINUTE; } });"
     " await v.unfold('people'); told.push(['s1', 's3'].map((id) => seen(v.at('system-entry', id)).split(' · ').slice(0, 2).join(' · '))); }", "told", said([["Mac mira · сейчас открыт", "iPhone otto · был 25.12, 07:50"]] * 2),
     "часы компьютера спешат или отстают на 20 минут: открыт ли вход сейчас, считано по часам Каравана"),
    ("close-one", OPEN + " await v.hook('system-entry-close', 's3');", "[ASKED.length, v.caravan.asked, v.at('system-entry', 's3') === null, v.says('people')[1]]",
     said([0, [["auth/sessions/revoke", {"id": "s3"}]], True, "2 человека · 4 входа, из них 2 старых"]), "один вход закрыт без вопроса, список прочитан заново"),
    ("close-amid", OPEN + " const [[beat]] = v.beats, get = v.page.get, held = []; v.page.get = async (path, how) => { const said = await get(path, how); if (path === '/api/auth/overview') await new Promise((free) => held.push(free)); return said; };"
     " beat(); await settle(); await v.hook('system-entry-close', 's3'); const asked = held.length; held.reverse().forEach((go) => go()); await settle();", "[asked, v.at('system-entry', 's3') === null]", "[2, true]",
     "вход закрыли, пока список ещё читался: список спрошен заново, и прежний ответ закрытого входа не вернёт"),
    ("close-gone", OPEN + " v.caravan.refuses['POST /api/auth/sessions/revoke'] = refused(404, 'session not found'); await v.hook('system-entry-close', 's3');", "v.at('system-row-refusal', 'people') === null", "true",
     "этого входа уже нет: он закрыт, это не отказ"),
    ("close-refused", OPEN + " v.caravan.refuses['POST /api/auth/sessions/revoke'] = refused(500, 'disk is full'); await v.hook('system-entry-close', 's3');", "seen(v.at('system-row-refusal', 'people'))", said("disk is full"),
     "не закрылся: причина стоит в строке"),
    ("close-old", "const v = await Visit.open(); await v.hook('system-people-close-old');", "[ASKED.length, v.caravan.asked, v.says('people'), v.said]",
     said([0, [["auth/sessions/revoke", {"old": ["s4", "s5"]}]], ["good", "2 человека · 3 входа"], "Закрыто 2 входа."]), "старые закрыты все разом, прямо из закрытой строки"),
    ("close-old-used", OPEN + " v.caravan.used = ['s5']; await v.hook('system-people-close-old');", "[v.said, !!v.at('system-entry', 's5')]", said(["Закрыт 1 вход. 1 вход остался: им снова пользуются.", True]),
     "старым входом успели воспользоваться: он остался, и это сказано"),
    ("close-old-own", "const v = await Visit.open({ before: (it) => { it.answers['/api/auth/overview'].sessions[1].old = true; } }); await v.unfold('people'); await v.hook('system-people-close-old');", "v.caravan.asked",
     said([["auth/sessions/revoke", {"old": ["s4", "s5"]}]]), "свой вход старым не закрывают"),
    ("close-others", OPEN + " await v.hook('system-people-close-others');", "[[...ASKED], v.caravan.asked, v.says('people')[1], v.at('system-people-close-others') === null, v.said]",
     said([[["Закрыть все входы, кроме этого?", "Закроются 4 входа. Там придётся войти снова.", "Закрыть"]], [["auth/sessions/revoke", {"others": True}]], "2 человека · 1 вход", True, "Закрыто 4 входа."]),
     "закрыть все, кроме своего: сначала вопрос"),
    ("close-others-no", OPEN + " ASKED.agrees = false; await v.hook('system-people-close-others');", "v.caravan.asked", "[]", "отказались: ничего не закрыто"),
    ("role", OPEN + " await v.hook('system-person-role', 'otto'); const up = v.at('system-person-role', 'otto'); const words = seen(up); await v.hook('system-person-role', 'otto');", "[words, v.caravan.asked, seen(v.at('system-person-role', 'otto'))]",
     said(["Только смотреть", [["auth/users", {"action": "set-role", "username": "otto", "role": "admin"}], ["auth/users", {"action": "set-role", "username": "otto", "role": "viewer"}]], "Сделать администратором"]),
     "роль меняется в обе стороны, кнопка говорит, что будет"),
    ("delete", OPEN + " await v.hook('system-person-delete', 'otto');", "[[...ASKED], v.caravan.asked, v.says('people')[1]]",
     said([[["Удалить otto?", "Входы этого человека закроются сразу.", "Удалить"]], [["auth/users", {"action": "delete", "username": "otto"}]], "1 человек · 4 входа, из них 2 старых"]), "удаление человека спрашивает и говорит о его входах"),
    ("delete-no", OPEN + " ASKED.agrees = false; await v.hook('system-person-delete', 'otto');", "v.caravan.asked", "[]", "отказались: человек на месте"),
    ("add", FORM + " v.at('system-person-new-name').value = ' nora '; v.at('system-person-new-password').value = 'eight888'; v.at('system-person-new-role').value = 'admin'; await v.send('system-person-form');",
     "[v.caravan.asked, seen(v.at('system-person', 'nora')), v.at('system-person-form') === null, v.said]",
     said([[["auth/users", {"action": "create", "username": "nora", "password": "eight888", "role": "admin"}]], "nora администратор · с 25.12 Сменить пароль… Сделать наблюдателем Удалить…".replace("Сделать наблюдателем", "Только смотреть"), True,
           "nora: учётная запись создана"]), "новый человек: форма ушла, запись в списке"),
    ("add-viewer", FORM, "v.at('system-person-new-role').querySelectorAll('option').map((one) => [one.getAttribute('value'), seen(one)])", said([["viewer", "только смотрит"], ["admin", "администратор"]]),
     "новый человек по умолчанию только смотрит: этот выбор первый"),
    ("add-wrong", FORM + " const told = []; for (const [name, password] of [['', 'eight888'], ['otto', 'eight888'], ['nora', 'seven77']]) { v.at('system-person-new-name').value = name; v.at('system-person-new-password').value = password; await v.send('system-person-form'); told.push(seen(v.at('system-person-said'))); }",
     "[told, v.caravan.asked, v.at('system-person-new-name').value]", said([["Впишите имя.", "otto уже есть. Впишите другое имя.", "Пароль короче 8 знаков."], [], "nora"]), "что не так, сказано до отправки, написанное остаётся"),
    ("add-refused", FORM + " v.caravan.refuses['POST /api/auth/users'] = refused(409, 'user nora already exists'); v.at('system-person-new-name').value = 'nora'; v.at('system-person-new-password').value = 'eight888'; await v.send('system-person-form');",
     "[seen(v.at('system-person-said')), v.at('system-person-new-name').value]", said(["user nora already exists", "nora"]), "контроллер отказал: причина стоит в форме"),
    ("add-twice", FORM + " const get = v.page.get, held = []; v.page.get = async (path, how) => { if (how?.method === 'POST') await new Promise((free) => held.push(free)); return get(path, how); };"
     " v.at('system-person-new-name').value = 'nora'; v.at('system-person-new-password').value = 'eight888'; await v.send('system-person-form'); await v.send('system-person-form'); held.shift()(); await settle(); held.shift()?.(); await settle();",
     "[v.caravan.asked.length, v.at('system-person-form') === null, v.said]", said([1, True, "nora: учётная запись создана"]), "«Добавить» нажали дважды: человек один, и форма не возвращается с отказом «уже есть»"),
    ("add-cut", TYPED + " v.cut(); await v.beat(); const told = [v.says('people'), " + HOLDS + ", seen(v.at('system-row-unread')), v.at('system-person', 'otto') !== null]; await v.beat(); const again = " + HOLDS + "; v.mend(); await v.beat();",
     "[told, again, " + HOLDS + ", v.says('people')[0], v.at('system-row-unread')]", said([[["none", "Не прочитано: away"], ["nora", "eight888", "admin"], "Не прочитано: away. Страница спросит ещё раз сама, через полминуты.", True], ["nora", "eight888", "admin"], ["nora", "eight888", "admin"], "good", None]),
     "людей не прочли, пока открыта форма: набранное на месте, причина рядом, точка серая; потом всё как было"),
    ("add-cut-sent", TYPED + " v.cut('/api/auth/overview'); await v.beat(); await v.send('system-person-form'); const told = [v.caravan.asked, v.said, v.at('system-person-form') === null, v.body('people')]; v.mend(); await v.beat();", "[told, seen(v.at('system-person', 'nora'))]",
     said([[[["auth/users", {"action": "create", "username": "nora", "password": "eight888", "role": "admin"}]], "nora: учётная запись создана", True, "Не прочитано: away. Страница спросит ещё раз сама, через полминуты."], "nora администратор · с 25.12 Сменить пароль… Только смотреть Удалить…"]),
     "форму отправили сразу после отказа такта: ушло то, что набрано"),
    ("add-cut-shut", TYPED + " v.cut(); await v.beat(); await v.hook('system-person-add-shut'); const shut = v.body('people'); v.mend(); await v.beat(); await v.hook('system-person-add');", "[shut, " + HOLDS + "]", said(["Не прочитано: away. Страница спросит ещё раз сама, через полминуты.", ["", "", ""]]),
     "форму закрыли после отказа такта: пароль забыт"),
    ("add-shut", FORM + " const there = !!v.at('system-person-form'); await v.hook('system-person-add-shut');", "[there, v.at('system-person-form') === null, !!v.at('system-person-add')]", "[true, true, true]", "форму можно закрыть"),
    ("password", WINDOW + " const field = v.at('system-password-field'); const kinds = [field.type]; field.value = 'eight888'; await v.hook('system-password-show'); kinds.push(field.type, field.value, seen(v.at('system-password-show')));"
     " await v.hook('system-password-show'); kinds.push(field.type); const title = seen(v.window.hit('h2')); await v.send('system-password-field');", "[title, kinds, v.caravan.asked, v.window === null, v.said]",
     said(["Новый пароль для otto", ["password", "text", "eight888", "Спрятать знаки", "password"], [["auth/users", {"action": "set-password", "username": "otto", "password": "eight888"}]], True, "Пароль otto сменён"]),
     "новый пароль: знаки скрыты, их можно показать, окно уходит после смены"),
    ("password-short", WINDOW + " v.at('system-password-field').value = 'seven77'; await v.send('system-password-field');", "[seen(v.at('system-password-said')), v.at('system-password-said').hidden, v.caravan.asked, v.at('system-password-field').value]",
     said(["Пароль короче 8 знаков.", False, [], "seven77"]), "короткий пароль: сказано в окне, ничего не отправлено"),
    ("password-refused", WINDOW + " v.caravan.refuses['POST /api/auth/users'] = refused(404, 'no such user: otto'); v.at('system-password-field').value = 'eight888'; await v.send('system-password-field');",
     "[seen(v.at('system-password-said')), !!v.window, v.said]", said(["no such user: otto", True, ""]), "контроллер отказал: окно на месте, причина в нём"),
    ("password-shut-meanwhile", WINDOW + " v.caravan.refuses['POST /api/auth/users'] = refused(404, 'no such user: otto'); const get = v.page.get; let go; const held = new Promise((free) => { go = free; });"
     " v.page.get = async (path, how) => { if (how?.method === 'POST') await held; return get(path, how); }; v.at('system-password-field').value = 'eight888'; await v.send('system-password-field'); await v.hook('system-password-close');"
     " await v.hook('system-person-password', 'mira'); const meanwhile = v.window === null; go(); await settle();",
     "[meanwhile, seen(v.window.hit('h2')), seen(v.at('system-password-said'))]", said([True, "Новый пароль для otto", "no such user: otto"]), "окно закрыли, пока пароль меняют, и сервер отказал: окно возвращается с причиной и с тем же именем"),
    ("password-shut", WINDOW + " v.at('system-password-field').value = 'eight888'; await v.hook('system-password-shut');", "[v.window === null, v.caravan.asked]", "[true, []]", "окно закрыли: пароль прежний"),
    ("viewer", "const v = await Visit.open({ role: 'viewer', before: (it) => { it.answers['/api/auth/overview'].role = 'viewer'; } }); await v.unfold('people');", "[v.says('people'), v.buttons('people'), v.body('people').endsWith('Менять людей и закрывать входы может только администратор.')]",
     said([["good", "2 человека · 5 входов, из них 2 старых"], [], True]), "зритель видит людей и входы, кнопок у него нет, и сказано почему"),
    ("no-accounts", "const v = await Visit.open({ before: (it) => { it.answers['/api/auth/overview'] = { enabled: false, user: null, role: null, users: [], sessions: [] }; } });", "v.says('people')",
     said(["none", "Людей ещё нет: Караван открыт без пароля."]), "учётных записей нет: так и сказано"),
    ("unread", "const v = await Visit.open({ before: (it) => { it.refuses['/api/auth/overview'] = refused(503, 'the sign-in store did not answer'); } }); await v.unfold('people');", "[v.says('people'), v.buttons('people')]",
     said([["none", "Не прочитано: the sign-in store did not answer"], []]), "не прочитано: причина словами, точка серая"),
    ("arabic", "const v = await Visit.open({ lang: 'ar', before: (it) => { it.host('oasis', { ip: '10.0.0.21' }); } }); await I.setLang('ar'); await v.unfold('people'); const names = v.at('system-entry', 's4').querySelectorAll('bdi').map((one) => seen(one)); await I.setLang('ru');",
     "names", said(["mira", "oasis"]), "в арабской строке имена стоят отдельно"),
]

if __name__ == "__main__":
    sys.exit(run("system people", "._system_people_probe.mjs", PREAMBLE, PINS, stubs="dialogs"))
