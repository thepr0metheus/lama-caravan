#!/usr/bin/env python3
"""The row «Card driver» of /system (#768): every machine with a card, what may be installed on it, an install followed to its end, and the two switches."""
import json
import sys

from _js_pins import run
from _js_system_page import PREAMBLE, UNREAD


def said(value):
    return json.dumps(value, ensure_ascii=False)


OPEN = "const v = await Visit.open({ before: (it) => { %s } }); await v.unfold('driver');"
CLOSED = "const v = await Visit.open({ before: (it) => { %s } });"
SWITCHES = "Каждые 6 часов смотреть, нет ли драйвера новее Ставить самому. Перезагрузку всё равно делаете вы После установки новые запуски сборок на этой машине не пройдут до перезагрузки."
INSTALL = " await v.hook('system-driver-install');"
SECOND = "it.carded({ cards: ['RTX 5080'] }, 1); const one = it.answers['/api/gpu-driver']; it.answers['/api/gpu-driver'] = ({ hostId }) => ({ ...one, hostId, name: hostId, %s });"
LOST = ("it.driver({ offers: [], rebootForDriver: true, installed: { package: 'nvidia-driver-615-open', version: '615.78.08-0ubuntu1' } });"
        " it.driver({ nextBoot: { kernel: '7.0.0-46-generic', loader: %s, kernelRunning: '7.0.0-44-generic', secureBoot: true, module: null, warnings: [{ kind: 'rebootForDriver', loaded: '615.71.09', installed: '615.78.08' },"
        " { kind: 'nextBootNoDriver', reason: 'missing', kernel: '7.0.0-46-generic', package: 'linux-modules-nvidia-615-open-7.0.0-46-generic' }] } });")
BOOTS = (OPEN % "") + (" const row = v.row('driver'), driver = v.page.rows.find((one) => one.id === 'driver'), look = driver.looks.get('dune'), first = look.value.nextBoot;"
                       " const both = (over) => { look.value.nextBoot = { ...first, ...over }; v.page.paint(); return v.fact('driver', 'next-boot'); };")
#: An install the page sees to its end, which is no good one: the machine tells of it as the last it had, and the look at the machine says the same install, without its lines.
FAILED = (" const ends = { running: false, done: true, rc: 100, error: null, startedAt: NOW }; v.caravan.answers['/api/gpu-driver/update-status'] = { ...ends, lines: ['E: held packages'] };"
          " v.caravan.driver({ job: ends }); await v.wait();")
WORDS = ("const { DriverWarning } = await j('driver-warning.js'), { LANGS } = await j('i18n-data.js');"
         " const tables = await Promise.all(LANGS.map(async ({ code }) => [code, (await j(`i18n/${code}.js`)).default]));")
PINS = [
    ("pick-cut", "const v = await Visit.open(); await v.unfold('driver'); const box = v.at('system-driver-offer', 'nvidia-driver-620-open'); box.checked = true; box.value = 'nvidia-driver-620-open'; v.doc.fire('change', { target: box }); await settle(); v.cut(); await v.beat(); v.mend(); await v.beat();",
     "v.row('driver').querySelectorAll('[data-t=\"system-driver-offer\"]').map((one) => [one.getAttribute('data-t-id'), one.checked])", said([["nvidia-driver-615-open", False], ["nvidia-driver-620-open", True]]), "связь пропадала на такт: выбранная версия драйвера осталась выбранной"),
    ("newer", OPEN % "", "[v.says('driver'), ['machine', 'running', 'offers', 'checked', 'install', 'system-reboot'].map((id) => v.fact('driver', id)), v.buttons('driver')]",
     said([["todo", "dune: 615.71.09 · можно обновить до 615.78.08"],
           ["dune · RTX 3090, RTX 5090", "615.71.09 · nvidia-driver-615-open", "615.78.08 та же серия, что сейчас · nvidia-driver-615-open 620.73.04 новая серия · nvidia-driver-620-open", "25.12, 07:00", None, None],
           ["Обновить до 615.78.08…", "Проверить сейчас", "", ""]]), "есть версия новее: что работает, что можно поставить и откуда"),
    ("closed-button", CLOSED % "", "v.says('driver')", said(["todo", "dune: 615.71.09 · можно обновить до 615.78.08", "Обновить…"]), "закрытая строка держит кнопку обновления"),
    ("current", OPEN % "it.driver({ offers: [] });", "[v.says('driver'), v.fact('driver', 'offers'), v.buttons('driver')[0]]", said([["good", "dune: 615.71.09 · новее ничего нет"], "новее ничего нет", "Проверить сейчас"]), "новее ничего нет"),
    ("reboot", OPEN % "it.driver({ offers: [], rebootForDriver: true, installed: { package: 'nvidia-driver-615-open', version: '615.78.08-0ubuntu1' } });", "[v.says('driver'), v.fact('driver', 'running'), v.fact('driver', 'installed'), v.fact('driver', 'offers')]",
     said([["todo", "dune: 615.78.08 поставлен, нужна перезагрузка"], "615.71.09", "615.78.08, заработает после перезагрузки dune", None]), "поставлен и ждёт перезагрузки: пакет не приписан той версии, что работает"),
    ("system-reboot", OPEN % "it.driver({ offers: [], rebootPending: true, rebootPendingPackages: ['linux-base', 'libc6'] });", "[v.says('driver')[0], v.fact('driver', 'system-reboot')]",
     said(["good", "её просит система, а не драйвер: linux-base и libc6"]), "перезагрузку просит система: сказано словами, точка от этого не желтеет"),
    ("next-boot", OPEN % "", "v.fact('driver', 'next-boot')", said("карты поднимутся, модуль ядра 7.0.0-44-generic подписан Canonical Ltd. Kernel Module Signing"), "перезагрузка карт не отнимет: какое ядро загрузится и чей у него модуль"),
    ("next-boot-lost", OPEN % (LOST % "'grub'"), "[v.says('driver'), v.fact('driver', 'next-boot')]",
     said([["todo", "dune: после перезагрузки карты не будет"], "После перезагрузки карты не будет: у ядра 7.0.0-46-generic нет драйвера NVIDIA. Поставьте linux-modules-nvidia-615-open-7.0.0-46-generic до перезагрузки."]),
     "после перезагрузки карты не будет: об этом сказано раньше, чем о самой перезагрузке и о новой версии, и теми же словами, что в открытой строке"),
    ("next-boot-words", WORDS, "[tables.length, tables.filter(([, words]) => Object.values(DriverWarning.LOST).some((key) => !words[key].toLowerCase().startsWith(words.sysDriverLosesWhat.toLowerCase()))).map(([code]) => code)]",
     said([6, []]), "закрытая строка говорит начало той же фразы, что открытая, на каждом из 6 языков"),
    ("next-boot-guessed", OPEN % (LOST % "null"), "[v.says('driver'), v.fact('driver', 'next-boot')]", said([["todo", "dune: 615.78.08 поставлен, нужна перезагрузка"], None]), "скаут не читает выбор загрузчика: его догадку страница не повторяет"),
    ("next-boot-new-word", BOOTS, "[both({ warnings: [{ kind: 'moonPhase', reason: 'missing', kernel: '7.0.0-44-generic' }] }), v.page.rows.find((one) => one.id === 'driver').verdict({ hostId: 'dune', online: true }).state]",
     said(["карты поднимутся, модуль ядра 7.0.0-44-generic подписан Canonical Ltd. Kernel Module Signing", "newer"]), "предупреждение, которого страница не знает, потерей карт не названо"),
    ("next-boot-others", BOOTS, "[both({ kernel: null }), both({ secureBoot: false, module: { version: '615.71.09', signer: '' } }), both({ secureBoot: null, module: { version: '615.71.09', signer: '' } }), both({ module: null })]",
     said(["не прочитать, какое ядро загрузится", "карты поднимутся, модуль ядра 7.0.0-44-generic на месте"] + ["загрузится ядро 7.0.0-44-generic, поднимутся ли карты, не узнать"] * 2), "чего не прочитали, того страница не обещает"),
    ("next-boot-busy", OPEN % "it.driver({ job: { running: true, startedAt: NOW - 3 * MINUTE, done: false, rc: null } });", "v.fact('driver', 'next-boot')", said(None), "идёт установка: прежний модуль уже ничего не говорит о следующей загрузке"),
    ("rejected", OPEN % "it.driver({ running: '', runningError: 'no module', moduleRejected: true, offers: [] });", "[v.says('driver'), v.fact('driver', 'running')]", said([["bad", "dune: Secure Boot не пустил драйвер"], "не работает no module"]),
     "Secure Boot не пустил драйвер: красная точка и причина"),
    ("none-yet", OPEN % "const it2 = it.driver({ running: '', runningError: '', installed: null }); it2.offers = it2.offers.slice(1);", "[v.says('driver'), v.fact('driver', 'running'), v.buttons('driver')[0]]",
     said([["todo", "dune: драйвера нет · можно поставить 620.73.04"], "драйвера нет", "Поставить 620.73.04…"]), "карта есть, драйвера нет: предложено поставить"),
    ("none-at-all", CLOSED % "it.driver({ running: '', runningError: '', installed: null, offers: [] });", "v.says('driver')", said(["bad", "dune: драйвер не работает"]), "драйвера нет, и ставить нечего"),
    ("silent", OPEN % "it.carded({ online: false });", "[v.says('driver'), v.body('driver'), v.caravan.calls.filter(([, path]) => path.startsWith('/api/gpu-driver?')).length]",
     said([["none", "dune не на связи, драйвер не прочитать"], f"Когда скаут dune снова ответит, здесь появятся версии. Кнопки обновления пока нет. {SWITCHES}", 0]), "машина молчит: кнопки нет, саму машину не спрашивают"),
    ("waiting", CLOSED % "it.carded({ online: false, waiting: true });", "v.says('driver')", said(["none", "dune: ждём первый отчёт, драйвер ещё не прочитан"]), "контроллер только что запущен"),
    ("refused", OPEN % "it.refuses['/api/gpu-driver'] = refused(409, 'x', { key: 'driverScoutOld', params: { host: 'dune', have: '2.20.0', need: '2.24.0' } });", "[v.says('driver'), v.buttons('driver')[0]]",
     said([["none", "dune: скаут 2.20.0 не умеет читать драйвер. Обновите его до 2.24.0."], "Проверить сейчас"]), "отказ машины сказан на языке страницы"),
    ("machines-unread", OPEN % "it.unreads(['admin-state']);" + " const told = [v.says('driver'), v.body('driver')]; v.caravan.unreads([]); await v.beat();", "[told, v.says('driver')[0]]",
     said([[["none", "Не прочитано: admin.json"], f"Не прочитано: {UNREAD}"], "todo"]), "машины записаны в файле, который Караван не прочёл: «видеокарт нет» страница не говорит"),
    ("no-cards", OPEN % "it.carded({ cards: [] });", "[v.says('driver'), v.body('driver')]", said([["none", "Видеокарт NVIDIA на машинах нет"], "Драйвер нужен машине с видеокартой NVIDIA. Такой машины у Каравана сейчас нет."]), "видеокарт нет: это не поломка"),
    ("no-cards-heard", OPEN % "it.carded({ cards: [] }); it.answers['/api/models/unused'].ownersUnknown = UNREAD;", "v.says('driver')", said(["none", "Видеокарт NVIDIA на машинах нет"]), "файл не прочитан, а машины Караван всё же назвал: карт на них нет"),
    ("cards-unread", OPEN % "it.carded({ cards: null }); it.driver({ cards: null });", "[v.says('driver')[0], v.fact('driver', 'machine')]", said(["todo", "dune · карты не прочитаны"]), "карты не назвались: машина не пропала из строки"),
    ("list-refused", OPEN % "it.refuses['/api/gpu-driver/machines'] = refused(500, 'away');", "v.says('driver')", said(["none", "Не прочитано: away"]), "список машин не прочитан"),
    ("two-machines", OPEN % (SECOND % "...(hostId === 'oasis' ? { rebootForDriver: false, offers: [], running: '', installed: one.installed, runningError: 'gone' } : {})") + " const chips = v.row('driver').querySelectorAll('[data-t=\"system-driver-host\"]');",
     "[v.says('driver'), chips.map((one) => [seen(one), one.getAttribute('aria-pressed')]), v.fact('driver', 'machine')]",
     said([["bad", "oasis: драйвер не работает"], [["dune", "false"], ["oasis", "true"]], "oasis · RTX 3090, RTX 5090"]), "две машины: строка говорит о той, которой человек нужнее"),
    ("choose-machine", OPEN % (SECOND % "") + " await v.hook('system-driver-host', 'oasis');", "[v.says('driver')[1], v.fact('driver', 'machine')]", said(["dune: 615.71.09 · можно обновить до 615.78.08", "oasis · RTX 3090, RTX 5090"]), "машину выбирает человек"),
    ("ask", OPEN % "it.host('dune', { servers: [{ cellId: 'c1', phase: 'running' }, { cellId: 'c2', phase: 'running' }, { cellId: 'c3', phase: 'stopped' }] });" + " ASKED.agrees = false;" + INSTALL, "[[...ASKED], v.caravan.asked]",
     said([[["Поставить драйвер 615.78.08 на dune?", "Сейчас работают 2 сборки. Их установка не остановит.\nДо перезагрузки новые запуски сборок не пройдут.\nПерезагрузку dune делаете вы, когда удобно.", "Поставить"]], []]),
     "вопрос называет машину, работающие сборки и перезагрузку; отказались — ничего не ушло"),
    ("ask-idle", OPEN % "it.host('dune', { servers: [] });" + INSTALL, "ASKED[0][1].split('\\n')[0]", said("Сейчас на этой машине ни одна сборка не работает."), "сборки не работают: сказано"),
    ("install", OPEN % "" + INSTALL, "[v.says('driver'), v.caravan.asked, v.fact('driver', 'install'), v.fact('driver', 'offers'), v.buttons('driver')]",
     said([["good", "dune: ставлю 615.78.08…"], [["gpu-driver/update", {"hostId": "dune", "package": "nvidia-driver-615-open", "version": "615.78.08-0ubuntu1"}]], "идёт меньше минуты", None, ["", ""]]),
     "установка: ушла ровно предложенная версия, кнопки больше нет"),
    ("pick", OPEN % "" + " const box = v.at('system-driver-offer', 'nvidia-driver-620-open'); box.value = 'nvidia-driver-620-open'; await v.tick('system-driver-offer', 'nvidia-driver-620-open');" + INSTALL,
     "[v.caravan.asked[0][1].version, ASKED[0][0], v.says('driver')[1]]", said(["620.73.04-0ubuntu1", "Поставить драйвер 620.73.04 на dune?", "dune: ставлю 620.73.04…"]), "выбрана новая серия: ставится она"),
    ("missed", OPEN % "" + INSTALL + " v.caravan.refuses['/api/gpu-driver/update-status'] = refused(502, 'x', { key: 'engineMachineSilent', params: { host: 'dune' } }); const waits = [await v.wait(), await v.wait(), await v.wait()];"
     " const silent = [v.says('driver')[1], seen(v.at('system-driver-missed'))]; delete v.caravan.refuses['/api/gpu-driver/update-status']; await v.wait();",
     "[waits, silent, v.at('system-driver-missed') === null, seen(v.at('system-driver-log'))]",
     said([[2000, 2000, 5000], ["dune: ставлю 615.78.08…", "dune сейчас не отвечает. Установка идёт без страницы. Страница спросит ещё раз."], True, "Reading package lists... Unpacking nvidia-driver-615-open"]),
     "машина не ответила три раза подряд: показ установки идёт дальше"),
    ("other-machine", OPEN % "" + INSTALL + " const other = refused(502, 'x', { key: 'driverOtherMachine', params: { host: 'dune', other: 'reef' } }); Object.assign(v.caravan.refuses, { '/api/gpu-driver/update-status': other, '/api/gpu-driver': other }); await v.wait();",
     "[v.later.length, v.says('driver'), v.at('system-driver-missed') === null]", said([0, ["none", "По адресу машины «dune» отвечает другая машина «reef»."], True]), "по адресу отвечает другая машина: об установке её не спрашивают, сказано, кто ответил"),
    ("other-machine-found", OPEN % "it.driver({ job: { running: true, startedAt: NOW - 3 * MINUTE, done: false, rc: null } });" + " const before = v.says('driver')[1], other = refused(502, 'x', { key: 'driverOtherMachine', params: { host: 'dune', other: 'reef' } });"
     " Object.assign(v.caravan.refuses, { '/api/gpu-driver/update-status': other, '/api/gpu-driver': other }); await v.wait();", "[before, v.says('driver')]",
     said(["dune: ставлю драйвер…", ["none", "По адресу машины «dune» отвечает другая машина «reef»."]]), "установку нашли уже идущей, а потом ответила другая машина: строка не говорит «ставлю» без конца"),
    ("done", OPEN % "" + INSTALL + " v.caravan.answers['/api/gpu-driver/update-status'] = { running: false, done: true, rc: 0, error: null, startedAt: NOW, lines: ['ok'] };"
     " v.caravan.driver({ offers: [], rebootForDriver: true, installed: { package: 'nvidia-driver-615-open', version: '615.78.08-0ubuntu1' } }); await v.wait();",
     "[v.says('driver'), v.later.length, v.caravan.calls.filter(([, path]) => path.includes('force=1')).length]", said([["todo", "dune: 615.78.08 поставлен, нужна перезагрузка"], 0, 1]), "установка кончилась: драйвер прочитан заново, больше не спрашивают"),
    ("failed", OPEN % "" + INSTALL + FAILED,
     "[v.says('driver'), v.fact('driver', 'install'), seen(v.at('system-driver-log')), v.buttons('driver')[0]]",
     said([["bad", "dune: установка не прошла"], "не прошла, начата 25.12, 08:00 Программа установки закончила с кодом 100.", "E: held packages", "Обновить до 615.78.08…"]), "установка не прошла: точка красная, причина и ход на месте, можно снова"),
    ("failed-mended", OPEN % "" + INSTALL + FAILED + " const before = v.says('driver')[0]; v.caravan.driver({ offers: [], running: '615.78.08', job: { running: false, startedAt: 0, done: false, rc: null } }); await v.page.read(); await settle();",
     "[before, v.says('driver'), v.fact('driver', 'install'), v.at('system-driver-log') === null]", said(["bad", ["good", "dune: 615.78.08 · новее ничего нет"], None, True]), "после неудачи драйвер поставили руками и перезагрузили машину: о неудаче строка больше не говорит"),
    ("found-running", OPEN % "it.driver({ job: { running: true, startedAt: NOW - 3 * MINUTE, done: false, rc: null } });", "[v.says('driver'), v.fact('driver', 'install'), v.later.length]", said([["good", "dune: ставлю драйвер…"], "идёт 3 минуты", 1]),
     "страницу открыли посреди установки: она за ней следит"),
    ("clock-behind", "const v = await Visit.open({ ahead: -20 * MINUTE, before: (it) => { it.driver({ job: { running: true, startedAt: NOW - 3 * MINUTE, done: false, rc: null } }); } }); await v.unfold('driver');", "v.fact('driver', 'install')",
     said("идёт 3 минуты"), "часы компьютера отстают на 20 минут: сколько идёт установка, считано по часам Каравана"),
    ("another-install", OPEN % "" + INSTALL + " const now = v.says('driver')[1]; v.caravan.answers['/api/gpu-driver/update-status'] = { running: false, done: true, rc: 0, error: null, startedAt: NOW, lines: [] }; await v.wait();"
     " v.caravan.driver({ job: { running: true, startedAt: NOW, done: false, rc: null } }); await v.page.read(); await settle();", "[now, v.says('driver')[1]]", said(["dune: ставлю 615.78.08…", "dune: ставлю драйвер…"]),
     "следующую установку начали не здесь: прежний номер ей не приписан"),
    ("followed-once", OPEN % "" + INSTALL + " v.caravan.driver({ job: { running: true, startedAt: NOW, done: false, rc: null } }); await v.page.rows.find((row) => row.id === 'driver').look('dune', true);", "[v.later.length, v.says('driver')[1]]", said([1, "dune: ставлю 615.78.08…"]),
     "взгляд на машину посреди установки: за одной установкой следят один раз"),
    ("offer-gone", OPEN % "it.refuses['POST /api/gpu-driver/update'] = refused(409, 'x', { key: 'driverOfferGone', params: { host: 'dune', package: 'nvidia-driver-615-open', version: '615.78.08' } });" + INSTALL,
     "[seen(v.at('system-row-refusal', 'driver')), v.says('driver')[0], v.caravan.calls.filter(([, path]) => path.includes('force=1')).length]",
     said(["dune: nvidia-driver-615-open 615.78.08 больше не предлагают. Ничего не поставлено.", "todo", 1]), "версию больше не предлагают: причина стоит в строке, машина прочитана заново"),
    ("refusal-goes", OPEN % "it.refuses['POST /api/gpu-driver/update'] = refused(500, 'away');" + INSTALL + " const before = seen(v.at('system-row-refusal', 'driver')); await v.hook('system-driver-check');", "[before, v.at('system-row-refusal', 'driver') === null]",
     said(["away", True]), "отказ стоит до следующего нажатия"),
    ("check", OPEN % "" + " await v.hook('system-driver-check');", "v.caravan.calls.filter(([, path]) => path.startsWith('/api/gpu-driver?')).map(([, path]) => path.split('?')[1])", said(["hostId=dune", "hostId=dune&force=1"]), "«Проверить сейчас» спрашивает саму машину"),
    ("rebooted", OPEN % "it.driver({ offers: [], rebootForDriver: true, installed: { package: 'nvidia-driver-615-open', version: '615.78.08-0ubuntu1' } });" + " const before = v.says('driver'); v.caravan.driver({ rebootForDriver: false, running: '615.78.08' });"
     " await v.page.read(); await settle();", "[before, v.says('driver')]", said([["todo", "dune: 615.78.08 поставлен, нужна перезагрузка"], ["good", "dune: 615.78.08 · новее ничего нет"]]), "машину перезагрузили, а страница всё открыта: строка сама говорит, что стало"),
    ("slow-look", OPEN % "" + " const get = v.page.get, looks = []; v.page.get = async (path, how) => { const said = await get(path, how); if (path.startsWith('/api/gpu-driver?')) await new Promise((free) => looks.push(free)); return said; };"
     " v.caravan.driver({ offers: [] }); for (const _ of [1, 2]) { void v.page.read(); await settle(); } const n = looks.length; looks[0]?.(); await settle();", "[n, v.says('driver')[1]]", said([1, "dune: 615.71.09 · новее ничего нет"]),
     "машина отвечает дольше такта страницы: второй раз её не спрашивают, и ответ не потерян"),
    ("look-overtaken", OPEN % "it.driver({ job: { running: true, startedAt: NOW - 3 * MINUTE, done: false, rc: null, lines: [] } });" + " v.caravan.driver({ job: { running: false, startedAt: NOW - 3 * MINUTE, done: true, rc: 0, lines: [] } }); v.caravan.answers['/api/gpu-driver/update-status'] = { running: false, startedAt: NOW - 3 * MINUTE, done: true, rc: 0, lines: [] };"
     " const get = v.page.get, looks = []; v.page.get = async (path, how) => { const said = await get(path, how); if (path.startsWith('/api/gpu-driver?')) await new Promise((free) => looks.push(free)); return said; };"
     " await v.wait(); v.page.paint(); await v.hook('system-driver-check'); const n = looks.length; looks[0](); await settle();", "[n, v.says('driver')[1].includes('ставлю')]", said([2, False]),
     "установка кончилась, и человек нажал «Проверить сейчас»: ответ на прежний вопрос не возвращает «ставлю»"),
    ("look-not-amid", OPEN % "" + INSTALL + " const looks = () => v.caravan.calls.filter(([, path]) => path.startsWith('/api/gpu-driver?')).length, before = looks(); await v.page.read(); await settle();", "looks() - before", said(0),
     "идёт установка: пакеты машины на каждом такте не перечитывают"),
    ("switches-off", OPEN % "", "v.row('driver').querySelectorAll('[role=\"switch\"]').map((one) => one.getAttribute('aria-checked'))", said(["false", "false"]), "оба выключателя выключены, пока их не включит человек"),
    ("switch-install", OPEN % "" + " await v.hook('system-driver-auto', 'install'); const on = v.row('driver').querySelectorAll('[role=\"switch\"]').map((one) => one.getAttribute('aria-checked')); await v.hook('system-driver-auto', 'check');",
     "[v.caravan.asked.map(([, body]) => body), on, v.row('driver').querySelectorAll('[role=\"switch\"]').map((one) => one.getAttribute('aria-checked'))]",
     said([[{"hostId": "dune", "check": True, "install": True}, {"hostId": "dune", "check": False, "install": False}], ["true", "true"], ["false", "false"]]), "«ставить самому» включает проверку, а без проверки сам не ставит"),
    ("switch-install-off", OPEN % "it.carded({ auto: { check: true, install: true, lastCheckAt: NOW, lastInstall: { package: 'nvidia-driver-615-open', version: '615.78.08-0ubuntu1', at: NOW - DAY } } });"
     + " const last = seen(v.at('system-driver-auto-last')); await v.hook('system-driver-auto', 'install');", "[last, v.caravan.asked[0][1]]",
     said(["24.12, 08:00 Караван сам поставил 615.78.08.", {"hostId": "dune", "check": True, "install": False}]), "сняли «ставить самому»: проверка остаётся; что Караван поставил сам, сказано"),
    ("switch-over-reading", OPEN % "" + " const get = v.page.get, machines = []; v.page.get = async (path, how) => { const said = await get(path, how); if (path.endsWith('/machines')) await new Promise((free) => machines.push(free)); return said; };"
     " const beat = v.page.read(); await settle(); await v.hook('system-driver-auto', 'install'); machines[1]?.(); await settle(); const now = v.at('system-driver-auto', 'install').getAttribute('aria-checked'); machines[0](); await beat;",
     "[now, v.at('system-driver-auto', 'install').getAttribute('aria-checked')]", said(["true", "true"]), "список машин спросили до щелчка, а ответ пришёл после: выключатель стоит, как сохранён"),
    ("switch-refused", OPEN % "it.refuses['POST /api/gpu-driver/auto'] = refused(409, 'the settings cannot be read');" + " await v.hook('system-driver-auto', 'check');", "[seen(v.at('system-row-refusal', 'driver')), v.at('system-driver-auto', 'check').getAttribute('aria-checked')]",
     said(["the settings cannot be read", "false"]), "выключатель не сохранился: он стоит как был, причина в строке"),
    ("viewer", "const v = await Visit.open({ role: 'viewer' }); await v.unfold('driver');", "[v.says('driver'), v.buttons('driver'), v.body('driver').endsWith('Ставить драйвер может только администратор.'), v.row('driver').querySelectorAll('input').every((one) => one.disabled)]",
     said([["todo", "dune: 615.71.09 · можно обновить до 615.78.08"], ["Проверить сейчас", " (выкл)", " (выкл)"], True, True]), "зритель видит версии, ставить не может, и сказано почему"),
    ("viewer-log", "const job = { running: true, startedAt: NOW - 3 * MINUTE, done: false, rc: null, error: null }, v = await Visit.open({ role: 'viewer', before: (it) => { it.driver({ job });"
     " it.answers['/api/gpu-driver/update-status'] = { ...job, lines: ['Get:1 http://‹hidden›@mirror.example noble', 'Unpacking'] }; } }); await v.unfold('driver'); await v.wait();",
     "seen(v.at('system-driver-log')).replaceAll('\\u2063', '')", said("Get:1 http://скрыто@mirror.example noble Unpacking"), "зритель следит за установкой: что от него скрыто, сказано словом его языка"),
]

if __name__ == "__main__":
    sys.exit(run("system driver", "._system_driver_probe.mjs", PREAMBLE, PINS, stubs="dialogs"))
