#!/usr/bin/env python3
"""The row «Scouts» of /system (#768): which machines the controller hears, which scouts are old, and the token the scouts are known by."""
import json
import sys

from _js_pins import run
from _js_system_page import PREAMBLE, UNREAD


def said(value):
    return json.dumps(value, ensure_ascii=False)


SILENT = "it.host('dune', { online: false, lastSeen: NOW - 12 * MINUTE });"
OLD = "it.answers['/api/fleet/scout-release'] = ({ hostId }) => ({ release: { commit: 'r2' }, running: hostId === 'dune' ? 'r1' : 'r2', sameScout: false });"
TOKEN = "Токен скаутов По нему Караван узнаёт своих скаутов. Новая машина получает токен сама, когда вы добавляете её на главной доске."
PINS = [
    ("connected", "const v = await Visit.open(); await v.unfold('scouts');", "[v.says('scouts'), seen(v.at('system-machine', 'dune')), seen(v.at('system-machine', 'oasis')), v.buttons('scouts')]",
     said([["good", "2 из 2 на связи · версия 2.24.0"], "dune Linux · скаут 2.24.0 · на связи", "oasis macOS · скаут 2.24.0 · на связи", ["Показать токен", "Заменить…"]]),
     "машины на связи: сколько их, какая версия, какая система"),
    ("two-versions", "const v = await Visit.open({ before: (it) => { it.host('oasis', { scoutVersion: '2.23.1' }); } });", "v.says('scouts')", said(["good", "2 из 2 на связи · версии 2.24.0 и 2.23.1"]),
     "разные версии названы обе"),
    ("silent", f"const v = await Visit.open({{ before: (it) => {{ {SILENT} }} }}); await v.unfold('scouts');", "[v.says('scouts'), seen(v.at('system-machine', 'dune')), v.at('system-machine', 'dune').getAttribute('data-t-state')]",
     said([["bad", "dune не отвечает 12 минут, сборки там не видны"], "dune Linux · скаут 2.24.0 · последний ответ 25.12, 07:48", "bad"]), "машина молчит: сколько времени и когда был последний ответ"),
    ("silent-spans", "const at = async (ago) => (await Visit.open({ before: (it) => { it.host('dune', { online: false, lastSeen: NOW - ago }); } })).says('scouts')[1];",
     "[await at(40), await at(MINUTE), await at(3 * HOUR), await at(47 * HOUR), await at(8 * DAY)]",
     said([f"dune не отвечает {span}, сборки там не видны" for span in ("меньше минуты", "1 минуту", "3 часа", "47 часов", "8 дней")]), "сколько машина молчит, сказано целыми словами"),
    ("silent-both", f"const v = await Visit.open({{ before: (it) => {{ {SILENT} it.host('oasis', {{ online: false, lastSeen: 0 }}); }} }}); await v.unfold('scouts');", "[v.says('scouts'), seen(v.at('system-machine', 'oasis'))]",
     said([["bad", "Не отвечают: dune и oasis, сборки там не видны"], "oasis macOS · скаут 2.24.0 · ещё не отвечал"]), "молчат две машины: названы обе"),
    ("waiting", "const v = await Visit.open({ before: (it) => { it.host('dune', { online: false, waiting: true, scoutVersion: '' }); } }); await v.unfold('scouts');", "[v.says('scouts'), seen(v.at('system-machine', 'dune'))]",
     said([["none", "1 из 2 на связи · ждём первый отчёт: dune"], "dune Linux · ждём первый отчёт"]), "контроллер только что запущен: первый отчёт — не молчание"),
    ("old", f"const v = await Visit.open({{ before: (it) => {{ {OLD} }} }}); await v.unfold('scouts');", "[v.says('scouts'), seen(v.at('system-machine', 'dune')), v.at('system-machine', 'oasis').getAttribute('data-t-state')]",
     said([["todo", "2 из 2 на связи · старая версия скаута: dune"],
           "dune Linux · скаут 2.24.0 · на связи Есть версия новее. Обновите скаута на главной доске: меню «…» машины, «Обновить скаута…».", "good"]), "скаут старше выпуска контроллера: жёлтая точка и где его обновить"),
    ("old-no-version", "const v = await Visit.open({ before: (it) => { it.host('dune', { scoutVersion: '' }); } }); await v.unfold('scouts');", "[v.says('scouts')[0], seen(v.at('system-machine', 'dune')).slice(0, 40)]",
     said(["todo", "dune Linux · версию не назвал · на связи"]), "скаут без версии — старый"),
    ("release-unread", "const v = await Visit.open({ before: (it) => { it.refuses['/api/fleet/scout-release'] = refused(500, 'away'); } });", "v.says('scouts')", said(["good", "2 из 2 на связи · версия 2.24.0"]),
     "о выпуске не ответили: старым скаута не называют"),
    ("same-scout", "const v = await Visit.open({ before: (it) => { it.answers['/api/fleet/scout-release'] = () => ({ release: { commit: 'r2' }, running: 'r1', sameScout: true }); } });", "v.says('scouts')[0]",
     said("good"), "другой выпуск с той же программой скаута — не старая версия"),
    ("machines-unread", "const v = await Visit.open({ before: (it) => it.unreads(['admin-state']) }); await v.unfold('scouts'); const told = [v.says('scouts'), v.body('scouts')]; v.caravan.unreads([]); await v.beat();", "[told, v.says('scouts')]",
     said([[["none", "Не прочитано: admin.json"], f"Не прочитано: {UNREAD} {TOKEN} Показать токен Заменить…"], ["good", "2 из 2 на связи · версия 2.24.0"]]), "машины записаны в файле, который Караван не прочёл: «машин нет» страница не говорит"),
    ("machines-heard", "const v = await Visit.open({ before: (it) => { it.answers['/api/models/unused'].ownersUnknown = UNREAD; } });", "v.says('scouts')", said(["good", "2 из 2 на связи · версия 2.24.0"]), "файл не прочитан, а машины Караван всё же назвал: они и показаны"),
    ("no-machines", "const v = await Visit.open({ before: (it) => { it.answers['/api/topology'].nodes = []; } }); await v.unfold('scouts');", "[v.says('scouts'), v.body('scouts')]",
     said([["none", "Машин пока нет. Машину добавляют на главной доске: «Добавить скаута»."], f"{TOKEN} Показать токен Заменить…"]), "машин нет: сказано, где добавить первую"),
    ("token", "const v = await Visit.open(); await v.unfold('scouts'); const shut = v.at('system-scout-token'); await v.hook('system-scout-token-show'); const shown = [seen(v.at('system-scout-token')), v.buttons('scouts')];"
     " await v.hook('system-scout-token-show');", "[shut, shown, v.at('system-scout-token'), v.caravan.asked]",
     said([None, ["made-up-token", ["Спрятать", "Заменить…"]], None, [["auth/fleet-token", {}]]]), "токен виден по нажатию и прячется следующим"),
    ("token-reopened", "const v = await Visit.open(); await v.unfold('scouts'); await v.hook('system-scout-token-show'); const shown = v.at('system-scout-token') !== null; for (const _ of [1, 2]) await v.hook('system-row-toggle', 'scouts');", "[shown, v.at('system-scout-token') === null]", "[true, true]",
     "строку закрыли и открыли: токен снова спрятан"),
    ("token-swap", "const v = await Visit.open(); await v.unfold('scouts'); await v.hook('system-scout-token-swap');", "[ASKED[0], v.caravan.asked, seen(v.at('system-scout-token')), v.said]",
     said([["Заменить токен скаутов?", "2 машины сразу отключатся. Каждую надо будет добавить заново на главной доске.", "Заменить токен"], [["auth/fleet-token", {"regenerate": True}]], "made-up-new-token",
           "Токен заменён. Добавьте каждую машину заново на главной доске."]), "замена токена спрашивает, говорит, что отключится, и показывает новый"),
    ("token-swap-no", "const v = await Visit.open(); await v.unfold('scouts'); ASKED.agrees = false; await v.hook('system-scout-token-swap');", "[ASKED.length, v.caravan.asked]", "[1, []]", "отказались: токен прежний"),
    ("token-refused", "const v = await Visit.open({ before: (it) => { it.refuses['POST /api/auth/fleet-token'] = refused(403, 'only an administrator'); } }); await v.unfold('scouts'); await v.hook('system-scout-token-show');",
     "[seen(v.at('system-row-refusal', 'scouts')), v.at('system-scout-token')]", said(["Это может только администратор.", None]), "токен не дали: причина стоит в строке"),
    ("arabic", "const v = await Visit.open({ lang: 'ar', before: (it) => { it.host('dune', { online: false, lastSeen: NOW - 12 * MINUTE }); } });", "v.row('scouts').querySelectorAll('.sys-state bdi').map((one) => seen(one))",
     said(["dune", "12 دقيقة"]), "в арабской фразе имя и срок стоят отдельно"),
]

if __name__ == "__main__":
    sys.exit(run("system scouts", "._system_scouts_probe.mjs", PREAMBLE, PINS, stubs="dialogs"))
