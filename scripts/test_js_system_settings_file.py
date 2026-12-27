#!/usr/bin/env python3
"""The row «Settings file» of /system (#768): everything the caravan is set to in one file, and back from it.

What broke before it: what the file holds was said after it was saved, by the names of the controller's sections and their lengths in characters. Here the row counts it from the
file before the press, and a file to be loaded says first what of the present it takes the place of."""
import json
import sys

from _js_pins import run
from _js_system_page import PREAMBLE, UNREAD, UNREAD_LIST


def said(value):
    return json.dumps(value, ensure_ascii=False)


OPEN = "const v = await Visit.open(); await v.unfold('settings');"
PARTS = "v.at('system-file-parts').querySelectorAll('li').map((one) => seen(one))"
CHANGES = "v.row('settings').querySelectorAll('[data-t=\"system-file-change\"]').map((one) => seen(one))"
WARNED = "v.row('settings').querySelectorAll('[data-t=\"system-file-warning\"]').map((one) => seen(one))"
KEYS = "v.caravan.calls.filter(([, path]) => path.includes('settings/export')).map(([method, path, body]) => [method, path.replace('/api/settings/', ''), body ?? null])"
INSIDE = ["Машины, 3 сборки и 2 группы", "7 алиасов и 1 набор параметров", "Движки и их айдишники", "Тексты 5 моделей", "11 маршрутов и правила прокси", "Облака и 5 пулов моделей", "Список облачных моделей"]
ADMIN = " · ".join(INSIDE[:4])
#: One more assembly, kept from another page.
MORE = " v.caravan.settings['admin-state'].topology.serverSlots['more-%d'] = {};"
#: A file of another day: two assemblies fewer, one pool fewer, the rest as it is now.
OTHER = " const file = v.caravan.bundle(%s); const was = structuredClone(file); was.exportedAt = NOW - 5 * DAY; delete was.files['admin-state'].content.topology.serverSlots['one-0']; was.files['cloud-providers'].content.pools.pop(); %s await v.file('caravan-settings-20261220-0800.json', 'system-file-input', was);"


def other(keys="false", more=""):
    return OTHER % (keys, more)


#: What the opened row says while the controller would make no file: the switch and the two buttons, nothing of what is inside and nothing twice.
UNSAID = "Вместе с ключами облаков, токеном Hugging Face и учётными записями Сохранить файл Загрузить из файла…"
PINS = [
    ("line", "const v = await Visit.open();", "[v.says('settings'), " + KEYS + "]", said([["good", "Все настройки Каравана одним файлом", "Сохранить"], []]), "закрытая строка: одна кнопка, файл ещё не спрошен"),
    ("inside", OPEN, "[" + PARTS + ", v.body('settings').includes('Файлов моделей, журналов и истории токенов в нём нет.'), v.says('settings').length, " + KEYS + "]", said([INSIDE, True, 2, [["GET", "export?secrets=0", None]]]),
     "открыли: что попадёт в файл, сосчитано из него самого, ключей страница не просила"),
    ("inside-less", "const v = await Visit.open({ before: (it) => { it.settings['cloud-providers'] = null; it.settings['agent-proxies'].routes.length = 1; it.settings['controller-config'] = '#!/bin/sh'; delete it.settings['admin-state'].topology.onDemandGroups; } }); await v.unfold('settings');", PARTS,
     said(["Машины, 3 сборки и 0 групп", *INSIDE[1:4], "1 маршрут и правила прокси", "Список облачных моделей", "Команда запуска прежнего сервера"]), "чего на этом контроллере нет, того нет и в списке"),
    ("inside-anew", OPEN + MORE % 1 + " await v.page.read(); const open = " + PARTS + "[0]; await v.hook('system-row-toggle', 'settings'); const asked = " + KEYS + ".length;" + MORE % 2 + " await v.page.read(); const shut = " + KEYS + ".length - asked;"
     " await v.hook('system-row-toggle', 'settings');", "[open, shut, " + PARTS + "[0]]", said(["Машины, 4 сборки и 2 группы", 0, "Машины, 5 сборок и 2 группы"]),
     "пока страница открыта, сборок стало больше: строка говорит, что попадёт в файл сейчас; закрытая файла не просит"),
    ("inside-slow", OPEN + MORE % 1 + " const [[beat]] = v.beats, get = v.page.get, held = []; v.page.get = async (path, how) => { const said = await get(path, how); if (path.includes('/export')) await new Promise((free) => held.push(free)); return said; };"
     " for (const _ of [1, 2]) { beat(); await settle(); } const asked = held.length; held[0](); await settle();", "[asked, " + PARTS + "[0]]", said([1, "Машины, 4 сборки и 2 группы"]), "ответ идёт дольше такта страницы: второй раз не спрашивают, и ответ не потерян"),
    ("inside-unread", "const v = await Visit.open({ before: (it) => { it.refuses['/api/settings/export'] = refused(409, UNREAD.error, UNREAD); } }); await v.unfold('settings'); const told = seen(v.at('system-file-unread')), left = v.buttons('settings'); v.caravan.refuses = {}; await v.page.read();",
     "[told, left, " + PARTS + ".length]", said(["Не прочитано: " + UNREAD, ["", "Сохранить файл", "Загрузить из файла…"], 7]), "Караван не прочёл настройки: причина словами, загрузить файл можно, страница спрашивает ещё раз"),
    # ── a file of the settings that the caravan has not read: what the dots and the lines say is pinned with the row «Caravan»
    *((f"unread-{one}", f"const v = await Visit.open({{ before: (it) => it.unreads(['{one}']) }}); const shut = v.says('settings').length; await v.unfold('settings');",
       "[shut, v.buttons('settings'), v.at('system-file-save').getAttribute('title'), v.body('settings')]", said([2, ["", "Сохранить файл (выкл)", "Загрузить из файла…"], words, UNSAID]),
       f"не прочитана группа настроек {one}: файла Караван не даст, «Сохранить» нет, причина один раз — в строке, загрузить файл можно")
      for one, words in {"admin-state": "Не прочитано: " + UNREAD, **{one: UNREAD_LIST % f"{one}.json" for one in ("agent-proxies", "cloud-providers")}}.items()),
    ("unread-keys", "const v = await Visit.open({ before: (it) => it.unreads(['provider-secrets']) }); await v.hook('system-file-quick'); const quick = [v.says('settings')[2], v.saved.length]; await v.unfold('settings');"
     " const without = [v.at('system-file-save').disabled, " + PARTS + ".length]; await v.hook('system-file-secrets'); const along = [v.at('system-file-save').disabled, v.at('system-file-save').getAttribute('title'), " + PARTS + ".length]; await v.hook('system-file-secrets');",
     "[quick, without, along, v.at('system-file-save').disabled, v.at('system-file-save').getAttribute('title')]", said([["Сохранить", 1], [False, 7], [True, UNREAD_LIST % "provider-secrets.json", 7], False, None]),
     "не прочитаны ключи: файл без ключей Караван даёт, файл с ключами — нет"),
    ("unread-amid", OPEN + " await v.hook('system-file-secrets'); await v.type('system-file-pass', 'open'); v.caravan.unreads(['admin-state']); await v.beat(); const typed = [v.at('system-file-pass').value, v.at('system-file-save').disabled]; v.caravan.unreads([]); await v.beat();"
     " await v.hook('system-file-save');", "[typed, v.at('system-file-pass').value, " + KEYS + ".at(-1)]", said([["open", True], "open", ["POST", "export", {"secrets": True, "passphrase": "open"}]]), "файл настроек сломался, пока набирали пароль: пароль на месте"),
    ("unread-out", "const v = await Visit.open({ before: (it) => it.unreads(['admin-state']) }); await v.unfold('settings');" + other() + " const amid = [v.says('settings')[0], " + CHANGES + ".length]; v.caravan.unreads(['admin-state']); await v.beat(); const stands = "
     + CHANGES + ".length; await v.hook('system-file-do');", "[amid, stands, v.says('settings'), seen(v.at('system-file-done')).split('. ')[0], v.at('system-file-save').disabled]",
     said([["bad", 4], 4, ["good", "Все настройки Каравана одним файлом"], "Настройки загружены", False]), "выход из положения: файл выбирают и загружают, и точка снова зелёная"),
    ("viewer", "const v = await Visit.open({ role: 'viewer' }); await v.unfold('settings');", "[v.says('settings'), v.body('settings'), v.buttons('settings'), v.at('system-file-save').getAttribute('title'), " + KEYS + "]",
     said([["good", "Все настройки Каравана одним файлом"], "Сохранять и загружать настройки может только администратор. Файлов моделей, журналов и истории токенов в нём нет. Сохранить файл Загрузить из файла…",
           ["Сохранить файл (выкл)", "Загрузить из файла… (выкл)"], "Сохранять и загружать настройки может только администратор.", []]), "зритель: кнопки не работают и говорят почему, контроллер не спрошен"),
    ("refused-role", OPEN + " v.caravan.refuses['/api/settings/export'] = refused(403, 'read-only account', { key: 'onlyAdminSees', params: { path: '/api/settings/export' } }); await v.hook('system-file-save');",
     "[seen(v.at('system-row-refusal', 'settings')), v.saved]", said(["Это видит только администратор", []]), "контроллер отказал учётной записи (403): сказано словами, файла нет"),
    ("refused-role-keys", OPEN + " v.caravan.refuses['POST /api/settings/export'] = refused(403, 'read-only account'); await v.hook('system-file-secrets'); await v.type('system-file-pass', 'made up'); await v.hook('system-file-save');",
     "[seen(v.at('system-row-refusal', 'settings')), v.saved]", said(["Это может только администратор.", []]), "то же о файле с паролем: его просят записью, и у контроллера для неё слов страницы нет"),

    # ── saving
    ("quick", "const v = await Visit.open(); await v.hook('system-file-quick');", "[v.saved.map(([name, file]) => [name, file.includesSecrets]), " + KEYS + ", v.said, v.opened]",
     said([[["caravan-settings-20261225-0800.json", False]], [["GET", "export?secrets=0", None]], "caravan-settings-20261225-0800.json сохранён без ключей и паролей.", []]), "кнопка закрытой строки: файл без ключей"),
    ("save", OPEN + " await v.hook('system-file-save');", "[v.saved.length, v.saved[0][1].files['admin-state'].content.launchSets !== undefined, v.said]", said([1, True, "caravan-settings-20261225-0800.json сохранён без ключей и паролей."]), "файл сохранён таким, каким его дал контроллер"),
    ("secrets", OPEN + " await v.hook('system-file-secrets'); const bare = seen(v.at('system-file-bare')); await v.hook('system-file-save');", "[bare, " + KEYS + ".at(-1), v.saved[0][1].includesSecrets, v.said]",
     said(["Без пароля ключи будут лежать в файле открытым текстом", ["GET", "export?secrets=1", None], True, "caravan-settings-20261225-0800.json сохранён вместе с ключами. Храните его как пароль."]), "с ключами и без пароля: предупреждение до сохранения"),
    ("secrets-shut", OPEN + " await v.hook('system-file-secrets'); await v.type('system-file-pass', 'open'); const bare = v.at('system-file-bare') === null; await v.hook('system-file-save');", "[bare, " + KEYS + ".at(-1), !!v.saved[0][1].files['auth-db'].content.enc]",
     said([True, ["POST", "export", {"secrets": True, "passphrase": "open"}], True]), "пароль едет в теле запроса, а не в адресе"),
    ("secrets-off", OPEN + " await v.hook('system-file-secrets'); await v.type('system-file-pass', 'open'); await v.hook('system-file-secrets'); const gone = v.at('system-file-pass') === null; await v.hook('system-file-save'); await v.hook('system-file-secrets');", "[gone, " + KEYS + ".at(-1), seen(v.at('system-file-bare'))]",
     said([True, ["GET", "export?secrets=0", None], "Без пароля ключи будут лежать в файле открытым текстом"]), "выключатель сняли: ключей нет, прежний пароль забыт"),
    ("secrets-reopened", OPEN + " await v.hook('system-file-secrets'); await v.type('system-file-pass', 'open'); for (const _ of [1, 2]) await v.hook('system-row-toggle', 'settings'); const stands = [v.at('system-file-pass').value || '', v.at('system-file-bare') !== null]; await v.hook('system-file-save');",
     "[stands, " + KEYS + ".at(-1)]", said([["", True], ["GET", "export?secrets=1", None]]), "строку закрыли и открыли: поле пустое, и файл не закрывается паролем, которого в поле нет"),
    ("secrets-closed", OPEN + " await v.hook('system-file-secrets'); await v.hook('system-row-toggle', 'settings'); await v.hook('system-file-quick');", KEYS + ".at(-1)", said(["GET", "export?secrets=0", None]), "из закрытой строки ключи не уходят: выключателя не видно"),
    ("save-refused", OPEN + " v.caravan.refuses['/api/settings/export'] = refused(500, 'the admin state did not save: disk is full'); await v.hook('system-file-save');", "[seen(v.at('system-row-refusal', 'settings')), v.saved, v.at('system-file-save').disabled]",
     said(["the admin state did not save: disk is full", [], False]), "контроллер отказал: причина в строке"),

    # ── loading
    ("load-sees", OPEN + other(), "[seen(v.row('settings').hit('h3')), " + CHANGES + ", v.buttons('settings'), v.body('settings').includes('Ключей в файле нет: останутся те, что стоят сейчас. Прежние настройки Караван сначала сохранит рядом.'), v.caravan.asked.map(([path, body]) => [path, body.dryRun])]",
     said(["caravan-settings-20261220-0800.json сохранён 20.12, 08:00", [ADMIN.replace("3 сборки", "2 сборки") + " заменится", "11 маршрутов и правила прокси без изменений", "Облака и 4 пула моделей заменится", "Список облачных моделей без изменений"],
           ["Загрузить 2 раздела", "Отмена"], True, [["settings/import", True]]]), "файл выбран: видно, что заменится, и ничего ещё не заменено"),
    ("load", OPEN + other() + " await v.hook('system-file-do');", "[v.caravan.asked.at(-1)[1].dryRun === undefined, seen(v.at('system-file-done')), " + PARTS + ".slice(0, 1), v.at('system-file-do') === null]",
     said([True, "Настройки загружены. Прежние лежат на контроллере: /data/state/settings-backups/20261225-080000-000001-before-import.json.", ["Машины, 2 сборки и 2 группы"], True]), "загружено: сказано, где прежние, и список уже новый"),
    ("load-empties", OPEN + " v.caravan.leaves = { emptied: ['admin-state.hfToken', 'agent-proxies.routes[harp].apiKey', 'something.new'] };" + other(), "[" + WARNED + ", v.buttons('settings')[0]]",
     said([["После загрузки останется пустым: токен HF, ключ API клиента harp, something.new. В файле на этом месте только заглушка, а прежнего значения у Каравана нет. После загрузки введите его заново."], "Загрузить 2 раздела"]),
     "прежних ключей у Каравана нет: какие места останутся пустыми, сказано до загрузки"),
    ("load-amid", OPEN + other() + " const [[beat]] = v.beats, get = v.page.get, held = []; v.page.get = async (path, how) => { const said = await get(path, how); if (path.includes('/export')) await new Promise((free) => held.push(free)); return said; };"
     " beat(); await settle(); await v.hook('system-file-do'); const asked = held.length; held.reverse().forEach((go) => go()); await settle();", "[asked, " + PARTS + "[0]]", said([2, "Машины, 2 сборки и 2 группы"]),
     "файл загрузили, пока состав настроек ещё читался: состав спрошен заново, и прежний ответ его не заменит"),
    ("load-still-unread", OPEN + " v.caravan.leaves = { stillUnread: [{ ...UNREAD, part: 'admin-state' }] };" + other("false", "delete was.files['admin-state'];") + " const warned = " + WARNED + "; await v.hook('system-file-do');", "[warned, seen(v.at('system-file-done'))]",
     said([["В этом файле нет основных настроек Каравана (admin-state). После загрузки Караван по-прежнему откажет в правках: файл admin.json не прочитан."],
           "Караван по-прежнему отказывает в правках: в загруженном файле нет основных настроек (admin-state), а admin.json не прочитан. Остальное из файла загружено. Прежние лежат на контроллере: /data/state/settings-backups/20261225-080000-000001-before-import.json."]),
     "файл без основных настроек: и до загрузки, и после неё сказано, что Караван правок не примет, а не «загружено»"),
    ("load-parts-unread", OPEN + " v.caravan.leaves = { stillUnread: ['agent-proxies', 'cloud-providers'].map((part) => ({ ...UNREAD, params: { file: `${part}.json`, why: 'EOF' }, part })) };"
     + other("false", "for (const one of ['agent-proxies', 'cloud-providers']) delete was.files[one];") + " const warned = " + WARNED + "; await v.hook('system-file-do');", "[warned, seen(v.at('system-file-done'))]",
     said([[f"В этом файле нет группы настроек {part}. После загрузки Караван по-прежнему откажет в правках этих данных: файл {part}.json не прочитан." for part in ("agent-proxies", "cloud-providers")],
           " ".join(f"Караван по-прежнему отказывает в правках части данных: в загруженном файле нет группы настроек {part}, а {part}.json не прочитан. Остальное из файла загружено." for part in ("agent-proxies", "cloud-providers"))
           + " Прежние лежат на контроллере: /data/state/settings-backups/20261225-080000-000001-before-import.json."]),
     "файл без маршрутов и пулов, а прежние не прочитаны: названа каждая группа и её файл, а не «основные настройки»"),
    ("load-warns-not", OPEN + other(), WARNED, "[]", "всё на месте: предупреждать не о чем"),
    ("load-shut", OPEN + other() + " await v.hook('system-file-shut');", "[v.caravan.asked.length, " + PARTS + "[0]]", said([1, INSIDE[0]]), "отказались: настройки прежние"),
    ("load-same", OPEN + " await v.file('caravan-settings-20261225-0800.json', 'system-file-input', v.caravan.bundle(false));", "[" + CHANGES + ".every((one) => one.endsWith('без изменений')), v.buttons('settings'), v.body('settings').includes('В файле то же, что стоит сейчас: загружать нечего.')]",
     said([True, ["Загрузить 0 разделов (выкл)", "Отмена"], True]), "в файле то же самое: загружать нечего"),
    ("load-keys", OPEN + other("true"), "[" + CHANGES + ".slice(-2), v.buttons('settings')[0], seen(v.at('system-file-accounts')), v.body('settings').includes('Ключей в файле нет')]",
     said([["Ключи облаков заменится", "Учётные записи и входы заменится"], "Загрузить 4 раздела", "Учётные записи заменятся теми, что в файле. Возможно, вам придётся войти заново.", False]), "в файле ключи и учётные записи: сказано, что вход может закрыться"),
    ("load-locked", OPEN + other("true, 'open'") + " const early = [" + CHANGES + ".slice(-2), v.buttons('settings')[0], v.at('system-file-accounts') === null]; await v.type('system-file-pass', 'open'); const late = [v.buttons('settings')[0], v.at('system-file-accounts') === null]; await v.hook('system-file-do');",
     "[early, late, v.caravan.asked.at(-1)[1].passphrase, seen(v.at('system-file-done')).includes('Не загружено')]",
     said([[["Ключи облаков под паролем", "Учётные записи и входы под паролем"], "Загрузить 2 раздела", True], ["Загрузить 4 раздела", False], "open", False]), "ключи под паролем: без него они не в счёте"),
    ("load-locked-left", OPEN + other("true, 'open'") + " await v.hook('system-file-do');", "seen(v.at('system-file-done')).split('. ').at(-1)", said("Не загружено: Ключи облаков, Учётные записи и входы."), "пароля не дали: сказано, что осталось незагруженным"),
    ("load-wrong", OPEN + other("true, 'open'") + " await v.type('system-file-pass', 'shut'); const before = v.caravan.calls.length; await v.hook('system-file-do');",
     "[seen(v.at('system-row-refusal', 'settings')), v.at('system-file-pass') !== null, v.caravan.calls.slice(before).some(([, path]) => path === '/api/state')]", said(["Пароль не подошёл к ключам и учётным записям этого файла. Ничего не загружено.", True, True]), "пароль не подошёл: причина в строке словами страницы (#772), файл ещё выбран, всё прочитано заново"),
    ("load-retired", OPEN + other("false", "was.files['client-labels'] = { kind: 'json', content: { a: 1 } };") + " const line = " + CHANGES + ".at(-1); await v.hook('system-file-do');", "[line, seen(v.at('system-file-done')).split('. ').at(-1)]",
     said(["Раздел client-labels пропустится", "Не загружено: Раздел client-labels."]), "раздел, которого в Караване больше нет, назван и пропущен"),
    ("load-not-json", OPEN + " await v.file('photo.png', 'system-file-input', 'not a json');", "[seen(v.at('system-row-refusal', 'settings')), v.caravan.asked]", said(["photo.png — не файл настроек Каравана.", []]), "выбран другой файл: он назван, контроллер не спрошен"),
    ("load-foreign", OPEN + " await v.file('other.json', 'system-file-input', { kind: 'something', files: {} });", "seen(v.at('system-row-refusal', 'settings'))", said("Это не файл настроек Каравана."), "контроллер не узнал файл: отказ сказан словами страницы (#772)"),
    ("load-moves-unread", OPEN + " v.caravan.answers['POST /api/settings/import'] = { ok: false, error: 'engineMoves.sierra.last in this settings file does not read', key: 'settingsMovesUnread', params: { place: 'engineMoves.sierra.last' } };"
     + other(), "[seen(v.at('system-row-refusal', 'settings')), v.at('system-file-do'), v.caravan.asked.length]",
     said(["В этом файле не читается место engineMoves.sierra.last. Ничего не загружено. Уберите это место из файла и загрузите его снова.", None, 1]),
     "отказ с ключом сказан словами страницы, а не английской причиной контроллера, и загружать нечего (#772)"),
    ("load-again", OPEN + " v.at('system-file-input').value = 'C:/fakepath/caravan-settings-20261220-0800.json';" + other(), "[v.at('system-file-input').value, " + CHANGES + ".length]", said(["", 4]), "тот же файл можно выбрать ещё раз: поле его не помнит"),
    ("load-word", OPEN + other() + " await v.hook('system-file-do'); const stood = v.at('system-file-done') !== null; await v.page.read(); const still = v.at('system-file-done') !== null; await v.hook('system-file-secrets');", "[stood, still, v.at('system-file-done') === null]", "[true, true, true]",
     "что сделала загрузка, стоит до следующего нажатия"),
    ("busy", OPEN + " let answer; const ask = v.page.get; v.page.get = (path, options) => (path.includes('/export') ? new Promise((done) => { answer = () => done(ask(path, options)); }) : ask(path, options)); const press = v.hook('system-file-save'); await press;"
     " const during = [...v.buttons('settings'), v.at('system-file-secrets').disabled]; answer(); await settle();", "[during, v.buttons('settings'), v.saved.length]", said([[" (выкл)", "Сохранить файл (выкл)", "Загрузить из файла… (выкл)", True], ["", "Сохранить файл", "Загрузить из файла…"], 1]),
     "пока контроллер собирает файл, второй раз не нажать"),
    ("load-choose", OPEN + " let opened = 0; v.at('system-file-input').click = () => { opened += 1; }; await v.hook('system-file-load');", "[opened, v.at('system-file-input').hasAttribute('hidden')]", "[1, true]", "кнопка открывает выбор файла на этом компьютере"),
]

if __name__ == "__main__":
    sys.exit(run("system settings file", "._system_settings_probe.mjs", PREAMBLE, PINS, stubs="dialogs"))
