#!/usr/bin/env python3
"""The row «Caravan» of /system (#768): the controller, the agents' proxy, the data folder, and the mode of before while it is on."""
import json
import sys

from _js_pins import run
from _js_system_page import PREAMBLE, UNREAD, UNREAD_LIST


def said(value):
    return json.dumps(value, ensure_ascii=False)


PROXY_DOWN = "Object.assign(it.answers['/api/controller-info'].services[1], { active: 'failed', sub: 'dead', since: '' });"
FIX = "Караван запускает прокси заново сам, за несколько секунд. Если он не поднялся за минуту, перезапустите контейнер контроллера: docker restart lama-caravan."
#: Each file of the settings by its section of the settings file, and what the page says while it is not read.
FILES = {"admin-state": "Не прочитано: " + UNREAD, **{one: UNREAD_LIST % f"{one}.json" for one in ("agent-proxies", "cloud-providers", "provider-secrets")}}
#: The dots of the two rows that speak of the settings' files, and their words.
TWO = "['caravan', 'settings'].map((id) => v.says(id).slice(0, 2))"
#: The same two rows while every file is read.
WELL = [["good", "Работает с 25.12, 06:55 · версия 2.3.1"], ["good", "Все настройки Каравана одним файлом"]]
PINS = [
    ("works", "const v = await Visit.open(); await v.unfold('caravan');", "[v.says('caravan'), ...['version', 'controller', 'proxy', 'data'].map((id) => v.fact('caravan', id))]",
     said([["good", "Работает с 25.12, 06:55 · версия 2.3.1"], "2.3.1, сборка программы abc1234de", "работает с 25.12, 06:55",
           "работает с 25.12, 06:56, 11 маршрутов Со старта контроллера сам заново не запускался.", "/data, запись идёт"]), "Караван работает: версия, две программы, маршруты, папка данных"),
    ("proxy-down", f"const v = await Visit.open({{ before: (it) => {{ {PROXY_DOWN} }} }}); await v.unfold('caravan');", "[v.says('caravan'), v.fact('caravan', 'proxy')]",
     said([["bad", "Прокси агентов не работает, запросы агентов не проходят"], f"не работает {FIX}"]), "прокси не работает: красная точка, и рядом совет, что делать"),
    ("data-shut", "const v = await Visit.open({ before: (it) => { it.check('data dir writable', { kind: 'bad', detail: 'mount a writable volume at the data dir' }); } }); await v.unfold('caravan');",
     "[v.says('caravan'), v.fact('caravan', 'data')]",
     said([["bad", "Папка данных не пишется, настройки не сохранятся"], "/data, писать нельзя Подключите к контейнеру контроллера папку, в которую можно писать, и перезапустите его."]),
     "папка данных не пишется: красная точка и совет"),
    # ── a file of the settings that the caravan has not read
    *((f"unread-{one}", f"const v = await Visit.open({{ before: (it) => it.unreads(['{one}']) }}); const told = {TWO}; v.caravan.unreads([]); await v.beat();", f"[told, {TWO}]",
       said([[["bad", words]] * 2, WELL]), f"не прочитана группа настроек {one}: обе точки красные, причина в строке; прочитана снова — следующий такт возвращает зелёные") for one, words in FILES.items()),
    ("unread-two", f"const v = await Visit.open(); v.caravan.unreads(['agent-proxies', 'cloud-providers']); await v.beat(); const two = {TWO}; v.caravan.unreads(['provider-secrets', 'admin-state']); await v.beat();", f"[two, {TWO}]",
     said([[["bad", f"{FILES['agent-proxies']} {FILES['cloud-providers']}"]] * 2, [["bad", f"{FILES['admin-state']} {FILES['provider-secrets']}"]] * 2]), "не прочитаны сразу два файла: названы оба"),
    ("unread-held", f"const v = await Visit.open({{ before: (it) => it.unreads(['agent-proxies'], {{ known: true }}) }});", TWO,
     said([["bad", "Караван не может прочесть файл agent-proxies.json: expected value at line 1. Действует прочитанное в последний раз: запросы идут по нему, правки не принимаются. Исправьте файл, и Караван прочтёт его сам, или загрузите настройки из файла на странице «Система»."]] * 2),
     "файл сломался на ходу, действует прочитанное раньше: правок всё равно нет, точки красные"),
    ("unread-silent", f"const v = await Visit.open({{ before: (it) => {{ for (const one of ['/api/models/unused', '/api/topology']) it.refuses[one] = refused(502, 'away'); }} }}); const early = {TWO}; v.mend(); v.caravan.unreads(['admin-state', 'cloud-providers']); await v.beat(); const told = {TWO};"
     f" v.cut('/api/models/unused', '/api/topology'); await v.beat(); await v.beat(); const still = {TWO}; v.mend(); v.caravan.unreads([]); await v.beat();", f"[early, told, still, {TWO}]",
     said([WELL, *[[["bad", f"{FILES['admin-state']} {FILES['cloud-providers']}"]] * 2] * 2, WELL]), "ответ, где стоит причина, сам не прочёлся: красной точки от этого нет, и прежняя красная не становится зелёной"),
    ("unread-no-folder", f"const v = await Visit.open({{ before: (it) => {{ it.unreads(['admin-state']); Object.assign(it.answers['/api/models/unused'], {{ ok: false, files: [] }}); }} }}); await v.unfold('disk');",
     f"[{TWO}, v.body('disk').includes('Папки моделей нет.')]", said([[["bad", FILES["admin-state"]]] * 2, True]), "папки моделей нет, и главный файл не прочитан: сказано и то, и другое"),
    ("unread-proxy-down", f"const v = await Visit.open({{ before: (it) => {{ {PROXY_DOWN} it.unreads(['admin-state']); }} }}); await v.unfold('caravan');", "[v.says('caravan'), v.fact('caravan', 'version'), v.says('settings')[0]]",
     said([["bad", "Прокси агентов не работает, запросы агентов не проходят"], "2.3.1, сборка программы abc1234de", "bad"]), "не работает и прокси: строка «Караван» говорит о прокси, о файле говорит «Файл настроек»"),
    ("respawns", "const v = await Visit.open({ before: (it) => { it.check('proxy child', { detail: 'pid 9, respawns 4' }); } }); await v.unfold('caravan');", "[v.says('caravan')[0], v.fact('caravan', 'proxy')]",
     said(["good", "работает с 25.12, 06:56, 11 маршрутов Со старта контроллера прокси запускался заново 4 раза. Сюда входят и замены при выпуске новой версии."]),
     "сколько раз прокси запускался заново, сказано словами и точку не меняет"),
    ("respawns-unsaid", "const v = await Visit.open({ before: (it) => { it.check('proxy child', { detail: 'pid 9' }); } }); await v.unfold('caravan');", "v.fact('caravan', 'proxy')",
     said("работает с 25.12, 06:56, 11 маршрутов"), "контроллер не назвал число запусков: страница его не выдумывает"),
    ("no-picture", "const v = await Visit.open({ before: (it) => { it.refuses['/api/topology'] = refused(502, 'away'); } }); await v.unfold('caravan');", "[v.says('caravan')[0], v.fact('caravan', 'proxy')]",
     said(["good", "работает с 25.12, 06:56 Со старта контроллера сам заново не запускался."]), "картина доски не прочитана: число маршрутов не сказано, строка читается"),
    ("systemd-stamp", "const v = await Visit.open({ before: (it) => { it.answers['/api/controller-info'].services[0].since = 'Thu 2025-11-20 23:52:41 +04'; } });", "v.says('caravan')[1]",
     said("Работает с 20.11.2025, 23:52 · версия 2.3.1"), "время службы systemd читается, год прошлого года виден"),
    ("no-stamp", "const v = await Visit.open({ before: (it) => { it.answers['/api/controller-info'].services[0].since = ''; } }); await v.unfold('caravan');", "[v.says('caravan')[1], v.fact('caravan', 'controller')]",
     said(["Работает · версия 2.3.1", "работает"]), "время старта неизвестно: строка его не называет"),
    ("checkout", "const v = await Visit.open({ before: (it) => { it.answers['/api/controller-info'].projectGit = { ok: true, baked: false, branch: 'main', head: 'abc1234', dirtyCount: 3 }; } }); await v.unfold('caravan');",
     "v.at('system-fact', 'version').hit('dd').textContent", said("2.3.1, ветка main, коммит abc1234 3 файла изменены, но не записано в git"), "Караван из рабочей папки: ветка, коммит и незаписанные файлы"),
    ("no-container", "const v = await Visit.open({ before: (it) => { it.answers['/api/state'].diagnostics.checks = [{ kind: 'bad', title: 'systemd user bus', detail: 'is missing' }]; } }); await v.unfold('caravan');",
     "[v.says('caravan')[0], v.fact('caravan', 'data'), v.at('system-legacy')]", said(["good", None, None]), "контроллер не в контейнере и о папке не говорит: страница тоже"),
    ("legacy", "const v = await Visit.open({ before: (it) => { Object.assign(it.answers['/api/state'].diagnostics, { legacyActive: true, checks: [{ kind: 'bad', title: 'systemd user bus', detail: 'is missing' }] }); } });"
     " await v.unfold('caravan'); const shown = seen(v.at('system-legacy')); await v.hook('system-repair-service');", "[shown, ASKED[0].slice(0, 1), v.caravan.asked, v.said]",
     said(["Старый режим одного сервера Включён: служба llamacpp-current.service запускает одну модель без скаута. systemd user bus is missing Починить user-service",
           ["Починить user-service?"], [["repair/user-service", {}]], "User-service починен."]), "старый режим виден, только пока включён, и его службу можно починить"),
    ("legacy-no", "const v = await Visit.open({ before: (it) => { it.answers['/api/state'].diagnostics.legacyActive = true; } }); await v.unfold('caravan'); ASKED.agrees = false; await v.hook('system-repair-service');",
     "[ASKED.length, v.caravan.asked]", "[1, []]", "отказались чинить: контроллер ни о чём не просят"),
    ("legacy-viewer", "const v = await Visit.open({ role: 'viewer', before: (it) => { it.answers['/api/state'].diagnostics.legacyActive = true; } }); await v.unfold('caravan');",
     "[v.at('system-legacy') !== null, v.at('system-repair-service')]", "[true, null]", "кто только смотрит, чинить не может"),
    ("legacy-refused", "const v = await Visit.open({ before: (it) => { it.answers['/api/state'].diagnostics.legacyActive = true; it.refuses['POST /api/repair/user-service'] = refused(500, 'systemctl failed'); } });"
     " await v.unfold('caravan'); await v.hook('system-repair-service');", "seen(v.at('system-row-refusal', 'caravan'))", said("systemctl failed"), "починить не вышло: причина стоит в строке"),
]

if __name__ == "__main__":
    sys.exit(run("system caravan", "._system_caravan_probe.mjs", PREAMBLE, PINS, stubs="dialogs"))
