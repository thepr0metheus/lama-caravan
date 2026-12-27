#!/usr/bin/env python3
"""The row «Models' disk» of /system and the window that frees its room (#768), on the real page over a made-up caravan."""
import json
import sys

from _js_pins import run
from _js_system_page import PREAMBLE, UNREAD


def said(value):
    return json.dumps(value, ensure_ascii=False)


OPEN = "const v = await Visit.open({ before: (it) => { %s } }); await v.unfold('disk');"
WINDOW = "const v = await Visit.open({ before: (it) => { %s } }); await v.hook('system-free-space-open');"
#: What the window's list says: each group's line, then each model's under it.
LIST = "[...v.at('system-free-list').children].map((one) => seen(one))"
BIRCH, CEDAR, FERN = "Birch-70B/oakworks", "Cedar-8B/oakworks", "Fern-2B/pinelab"
FREE = "/api/controller-info"
#: The controller's answer to a deletion comes when `held.go()` lets it.
HELD = (" const held = {}, sent = globalThis.fetch; globalThis.fetch = async (path, how) => { if (path.endsWith('/models/gc')) await new Promise((free) => { held.go = free; }); return sent(path, how); };")
#: The list changes while the page stands: `come` a file, or a folder, that is new; `grow` one that takes another size; `beat` the page reads the list again by itself.
MOVES = (" const rows = v.caravan.answers['/api/models/unused'].files, beat = async () => { await v.beats[0][0](); await settle(); }, grow = (path, gb) => { rows.find((one) => one.path === path).sizeBytes = gb * 2 ** 30; };"
         " const come = (path, gb, more = {}) => { rows.push({ path, sizeBytes: gb * 2 ** 30, ageDays: 0, referenced: false, referencedBy: [], readBy: [], group: path, ...more }); };")
#: What the boxes say: of a model or of a group, whether everything, some or nothing of it is ticked.
BOXES = "(...ids) => ids.map((id) => { const box = v.at('system-free-pick', id) || v.at('system-free-pick-all', id); return box.checked ? 'all' : box.indeterminate ? 'some' : 'none'; })"
#: A deletion the controller refuses once, for its list is another by then; `then` is what else came meanwhile.
REFUSES_ONCE = (" const gc = v.caravan.answers['POST /api/models/gc']; v.caravan.answers['POST /api/models/gc'] = () => { v.caravan.answers['POST /api/models/gc'] = gc; %s"
                " throw Object.assign(new Error('x'), { status: 409, data: { ok: false, stale: true, error: 'x' } }); };")
NEW, GROWN = "Cedar-8B/oakworks/Q8/cedar.gguf", "Maple-3B/oakworks/NVFP4"
OLD = ["Cedar-8B/oakworks/Q4/cedar-1.gguf", "Cedar-8B/oakworks/Q4/cedar-2.gguf"]
SENT, SAID, ASKS = "v.caravan.asked.map(([, body]) => body.files)", "seen(v.at('system-free-picked'))", "[seen(v.window.hit('h2')), seen(v.window.hit('[data-win-body]')).split(' Вернуть')[0]]"
CHANGED = "Список изменился после того, как страница его прочла. Ничего не удалено."
#: No answer to a deletion: the connection ended first. `reads()`: how many times the page has asked for the list of the files.
CUT_OFF = "it.answers['POST /api/models/gc'] = () => { throw new TypeError('Failed to fetch'); };"
READS = " const reads = () => v.caravan.calls.filter(([, path]) => path === '/api/models/unused').length;"
UNANSWERED = f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); const before = reads(); await v.hook('system-free-do'); const stands = reads() - before; v.caravan.gone({OLD});"
PINS = [
    ("room", OPEN % "", "[v.says('disk'), v.body('disk'), v.doc.querySelectorAll('[data-t=\"system-disk-bar\"] i').map((one) => one.getAttribute('title').replace(/\\s/g, ' '))]",
     said([["good", "свободно 1 500 из 7 000 ГБ", "Освободить место…"],
           "Файлы, которые нужны сборкам 340 ГБ Файлы, которые не нужны ни одной сборке 60 ГБ Другое на этом диске 5 100 ГБ не модели, Караван их не трогает Свободно 1 500 ГБ Папка /data/models",
           ["Файлы, которые нужны сборкам: 340 ГБ", "Файлы, которые не нужны ни одной сборке: 60 ГБ", "Другое на этом диске: 5 100 ГБ", "Свободно: 1 500 ГБ"]]), "полоса из четырёх частей и её слова"),
    ("low", OPEN % f"Object.assign(it.answers['{FREE}'].disk, {{ freeGb: 38, usedGb: 6962 }});", "[v.says('disk'), seen(v.row('disk').hit('b.is-bad'))]",
     said([["bad", "свободно 38 ГБ из 7 000 ГБ", "Освободить место…"], "свободно 38 ГБ"]), "меньше 50 ГБ: точка красная"),
    ("edge", "const at = async (freeGb) => (await Visit.open({ before: (it) => { it.answers['/api/controller-info'].disk.freeGb = freeGb; } })).says('disk')[0];", "[await at(49.9), await at(50)]", said(["bad", "good"]),
     "порог — 50 ГБ, как был"),
    ("unmeasured", OPEN % f"it.answers['{FREE}'].disk = {{ path: '/data/models', error: 'the disk of this folder cannot be read' }};", "[v.says('disk'), v.body('disk')]",
     said([["none", "Диск не измерен"], "Контроллер не смог прочитать диск этой папки. Папка /data/models"]), "диск не измерен: точка серая, числа не придуманы"),
    ("list-refused", OPEN % "it.refuses['/api/models/unused'] = refused(500, 'away');", "[v.says('disk'), v.body('disk')]",
     said([["good", "свободно 1 500 из 7 000 ГБ"], "Занято 5 500 ГБ Свободно 1 500 ГБ Какие файлы нужны сборкам, неизвестно. Не прочитано: away Папка /data/models"]),
     "список не прочитан: место сказано, освобождать не предлагают"),
    ("settings-unread", OPEN % "Object.assign(it.answers['/api/models/unused'], { ownersUnknown: UNREAD, unusedCount: null, unusedGb: null }); it.answers['/api/models/unused'].files.forEach((one) => Object.assign(one, { referenced: null, referencedBy: null }));",
     "[v.says('disk'), seen(v.at('system-disk-unknown'))]", said([["good", "свободно 1 500 из 7 000 ГБ"], "Какие файлы нужны сборкам, неизвестно. Не прочитано: " + UNREAD]),
     "настройки не прочитаны: ни один файл лишним не назван, причина сказана"),
    ("no-folder", OPEN % "it.answers['/api/models/unused'] = { ok: false, path: '/data/models', error: 'models dir not found', files: [] };", "v.body('disk').includes('Какие файлы нужны сборкам, неизвестно. Папки моделей нет.')", "true",
     "папки моделей нет: сказано словами"),
    ("viewer", "const v = await Visit.open({ role: 'viewer' }); await v.unfold('disk');", "[v.says('disk'), v.body('disk').endsWith('Папка /data/models Удалять файлы может только администратор.')]", said([["good", "свободно 1 500 из 7 000 ГБ"], True]),
     "зритель видит место, а кнопки у него нет, и сказано почему"),
    ("window", WINDOW % "", f"[seen(v.window.hit('h2')), seen(v.at('system-free-now')), {LIST}, seen(v.at('system-free-picked')), v.at('system-free-delete').disabled]",
     said(["Освободить место", "Свободно 1 500 ГБ",
           ["Сборок нет 2 модели 12 ГБ", "Cedar-8B oakworks · Q4 · 2 файла · лежит 9 дней 10 ГБ", "Fern-2B pinelab · Q8 · скачан сегодня 2 ГБ",
            "Сборка есть, но на другом варианте 1 модель 48 ГБ", "Birch-70B oakworks · Q2 · лежит 40 дней 48 ГБ", "Нужны сборкам, удалить нельзя 2 модели 340 ГБ"],
           "Ничего не отмечено", True]), "окно: модели в трёх группах, третья закрыта, удалять пока нечего"),
    ("needed", WINDOW % "" + " await v.hook('system-free-needed');", f"[{LIST}.slice(-3), v.at('system-free-needed').getAttribute('aria-expanded'), v.window.querySelectorAll('[data-t=\"system-free-pick\"]').length]",
     said([["Нужны сборкам, удалить нельзя 2 модели 340 ГБ", "Birch-70B oakworks · Q4 · 1 сборка на dune 338 ГБ", "Sprout-1B oakworks · Q4 · нужна модели Birch-70B 2 ГБ"], "true", 3]),
     "третья группа открывается: кому нужна модель сказано, галочек в ней нет"),
    ("tick", WINDOW % "" + f" await v.tick('system-free-pick', '{CEDAR}');",
     "[seen(v.at('system-free-now')), seen(v.at('system-free-picked')), v.at('system-free-pick-all', 'free').indeterminate, v.window.querySelectorAll('[data-t=\"system-disk-bar\"] i').map((one) => one.getAttribute('title')).slice(1, 3), v.at('system-free-delete').disabled]",
     said(["Свободно 1 500 ГБ, станет 1 510 ГБ", "Отмечено: 1 модель, 10 ГБ", True, ["Отмечено: 10\u00a0ГБ", "Файлы, которые не нужны ни одной сборке: 50\u00a0ГБ"], False]), "отметили модель: видно, сколько станет свободно"),
    ("tick-group", WINDOW % "" + " await v.tick('system-free-pick-all', 'free'); const all = [seen(v.at('system-free-picked')), v.at('system-free-pick', 'Fern-2B/pinelab').checked]; await v.tick('system-free-pick-all', 'free', false);",
     "[all, seen(v.at('system-free-picked'))]", said([["Отмечено: 2 модели, 12 ГБ", True], "Ничего не отмечено"]), "галочка группы отмечает и снимает всю группу"),
    ("find", WINDOW % "" + " await v.type('system-free-find', 'birch');", f"[{LIST}, v.doc.activeElement.getAttribute('data-t'), v.at('system-free-needed') === null]",
     said([["Сборка есть, но на другом варианте 1 модель 48 ГБ", "Birch-70B oakworks · Q2 · лежит 40 дней 48 ГБ", "Нужны сборкам, удалить нельзя 1 модель 338 ГБ", "Birch-70B oakworks · Q4 · 1 сборка на dune 338 ГБ"],
           "system-free-find", True]), "поиск открывает и третью группу, а поле держит клавиатуру"),
    ("find-group", WINDOW % "" + " await v.type('system-free-find', 'cedar'); await v.tick('system-free-pick-all', 'free'); await v.type('system-free-find', '');", "seen(v.at('system-free-picked'))",
     said("Отмечено: 1 модель, 10 ГБ"), "галочка группы при поиске берёт только найденное"),
    ("find-nothing", WINDOW % "" + " await v.type('system-free-find', 'zzz');", f"[seen(v.at('system-free-nothing')), {LIST}]", said(["Ничего не нашлось", []]), "ничего не нашлось: сказано"),
    ("sort", WINDOW % "" + " await v.hook('system-free-sort', 'old');", f"[{LIST}.slice(1, 3).map((one) => one.split(' ')[0]), v.at('system-free-sort', 'old').getAttribute('aria-pressed')]", said([["Cedar-8B", "Fern-2B"], "true"]),
     "сначала старые"),
    ("files", WINDOW % "" + f" await v.hook('system-free-model-files', '{CEDAR}'); const open = seen(v.at('system-free-files')); await v.hook('system-free-model-files', '{CEDAR}');", "[open, v.at('system-free-files') === null]",
     said(["Q4/cedar-1.gguf 6 ГБ Q4/cedar-2.gguf 4 ГБ", True]), "имя модели раскрывает её файлы и прячет их"),
    ("delete", WINDOW % "" + f" await v.tick('system-free-pick', '{CEDAR}'); await v.tick('system-free-pick', '{BIRCH}'); await v.hook('system-free-delete'); const asked = [seen(v.window.hit('h2')), seen(v.window.hit('[data-win-body]')), seen(v.window.hit('[data-win-foot]')), v.doc.activeElement.getAttribute('data-t')];"
     " await v.hook('system-free-do');", "[asked, v.window === null, v.said, v.caravan.asked, v.body('disk').includes('не нужны ни одной сборке 2 ГБ'), v.doc.activeElement.getAttribute('data-t')]",
     said([["Удалить 2 модели, 58 ГБ?", "Birch-70B 48 ГБ Cedar-8B 10 ГБ Вернуть можно только новой загрузкой. Сборки не пострадают: ни одна эти файлы не читает.", "Назад Удалить 2 модели", "system-free-back"],
           True, "Освобождено 41.5\u00a0ГБ", [["models/gc", {"files": ["Birch-70B/oakworks/Q2/birch.gguf", "Cedar-8B/oakworks/Q4/cedar-1.gguf", "Cedar-8B/oakworks/Q4/cedar-2.gguf"], "withCells": []}]], False, "system-free-space-open"]),
     "удаление спрашивает, говорит последствия и уходит одним запросом; нужный вариант остаётся"),
    ("double-click", WINDOW % "" + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); const twice = async (detail) => {{ v.doc.fire('click', {{ target: v.at('system-free-do'), detail }}); await settle(); return [v.window !== null, v.caravan.asked.length]; }};",
     "[await twice(2), await twice(1)]", "[[true, 0], [false, 1]]", "второй щелчок двойного попал на «Удалить» вопроса, которого никто не прочёл: он не ответ"),
    ("back", WINDOW % "" + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-back');", "[seen(v.window.hit('h2')), seen(v.at('system-free-picked')), v.caravan.asked]",
     said(["Освободить место", "Отмечено: 1 модель, 10 ГБ", []]), "«Назад»: отметка на месте, ничего не удалено"),
    ("closed", WINDOW % "" + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-space-close'); await v.hook('system-free-space-open');", "[seen(v.window.hit('h2')), seen(v.at('system-free-picked')), v.caravan.asked]",
     said(["Освободить место", "Ничего не отмечено", []]), "окно закрыли на вопросе: ничего не удалено, новое окно чистое"),
    ("reopened-amid", WINDOW % "" + HELD + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-do'); await v.hook('system-free-space-close'); await v.hook('system-free-space-open');"
     " const amid = [seen(v.window.hit('h2')), seen(v.window.hit('[data-win-foot]')), v.at('system-free-do').disabled]; held.go(); await settle();", "[amid, v.window === null, v.said, v.caravan.asked.length]",
     said([["Удалить 1 модель, 10 ГБ?", "Назад Удаляю…", True], True, "Освобождено 41.5\u00a0ГБ", 1]), "окно закрыли и открыли, пока удаление идёт: оно говорит об удалении, а не предлагает отмечать заново"),
    ("stale-closed", WINDOW % "it.answers['POST /api/models/gc'] = () => { throw Object.assign(new Error('x'), { status: 409, data: { ok: false, stale: true, error: 'x' } }); };" + HELD
     + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-do'); await v.hook('system-free-space-close'); held.go(); await settle();",
     "[v.window && seen(v.window.hit('h2')), v.at('system-free-again') && seen(v.at('system-free-again'))]", said(["Удалить 1 модель, 10 ГБ?", "Список изменился после того, как страница его прочла. Ничего не удалено."]),
     "окно закрыли, а Караван ничего не удалил: окно встаёт снова и говорит об этом"),
    ("stale", WINDOW % "it.answers['POST /api/models/gc'] = () => { throw Object.assign(new Error('x'), { status: 409, data: { ok: false, stale: true, error: 'x' } }); };"
     + f" await v.tick('system-free-pick', '{CEDAR}'); await v.tick('system-free-pick', '{FERN}'); await v.hook('system-free-delete');"
     " Object.assign(v.caravan.answers['/api/models/unused'].files.find((one) => one.path.startsWith('Fern')), { referenced: true, referencedBy: ['dune:c1'] }); await v.hook('system-free-do');",
     "[seen(v.window.hit('h2')), seen(v.at('system-free-again')), v.caravan.asked.length]", said(["Удалить 1 модель, 10 ГБ?", "Список изменился после того, как страница его прочла. Ничего не удалено.", 1]),
     "пока спрашивали, файл понадобился сборке: спрошено заново и уже без него"),
    ("kept", WINDOW % "it.answers['POST /api/models/gc'] = ({ files }) => ({ deleted: files.slice(1), freedGb: 4, cells: [], kept: [{ path: files[0], error: 'the disk is read-only' }], stopped: [], strata: [] });"
     + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-do');",
     "[seen(v.window.hit('h2')), seen(v.window.hit('[data-win-body]')), seen(v.window.hit('[data-win-foot]'))]",
     said(["Удалено не всё", "Освобождено 4 ГБ Cedar-8B/oakworks/Q4/cedar-1.gguf the disk is read-only", "OK"]), "файл не удалился: окно ждёт читателя и говорит причину"),
    ("stopped-by-name", WINDOW % "it.answers['/api/models/unused'].assemblies = { 'dune:c1': 'day (Dune)' }; it.answers['POST /api/models/gc'] = ({ files }) => ({ deleted: files, freedGb: 4, cells: [], kept: [], stopped: [{ hostId: 'dune', cellId: 'c1' }], strata: [] });"
     + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-do');",
     "[seen(v.window.hit('h2')), seen(v.window.hit('[data-win-body]'))]", said(["Освобождено 4 ГБ", "Остановлены, но не удалены, потому что их файл остался: day (Dune)"]),
     "сборку остановили, и она осталась: окно называет её именем и машиной, а не отметкой «dune:c1» (#772)"),
    ("kept-closed", WINDOW % "it.answers['POST /api/models/gc'] = ({ files }) => ({ deleted: files.slice(1), freedGb: 4, cells: [], kept: [{ path: files[0], error: 'the disk is read-only' }], stopped: [], strata: [] });" + HELD
     + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-do'); await v.hook('system-free-space-close'); held.go(); await settle();",
     "v.window && [seen(v.window.hit('h2')), seen(v.window.hit('[data-win-body]')).includes('the disk is read-only')]", said(["Удалено не всё", True]), "окно закрыли, а файл не удалился: окно встаёт снова и говорит причину"),
    ("kept-last-copy", WINDOW % "it.answers['POST /api/models/gc'] = ({ files }) => ({ deleted: files.slice(1), freedGb: 4, cells: [], stopped: [], strata: [], kept: [{ path: files[0], error: 'a last copy', key: 'modelFolderKeepsCopies', params: { none: 'Cedar-8B', written: 'Fern-2B +3' } }] });"
     + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-do');", "[seen(v.window.hit('h2')), seen(v.window.hit('[data-win-body]')), v.window.open]",
     said(["Удалено не всё", "Освобождено 4 ГБ Cedar-8B/oakworks/Q4/cedar-1.gguf Папка осталась, ничего не удалено. В библиотеке нет файла: Cedar-8B. Файл в библиотеке записан меньше 10 минут назад: Fern-2B +3. Перенесите папку вместе с файлами.", True]),
     "отказ «последняя копия»: файл не спрятан, причина и модели названы словами"),
    ("failed", WINDOW % "it.refuses['POST /api/models/gc'] = refused(500, 'the disk is away');" + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-do'); const words = [seen(v.window.hit('h2')), seen(v.window.hit('[data-win-body]'))]; await v.hook('system-free-read');",
     "[words, seen(v.window.hit('h2')), seen(v.at('system-free-picked'))]", said([["Удалить не удалось", "the disk is away"], "Освободить место", "Отмечено: 1 модель, 10 ГБ"]), "запрос не прошёл: причина в самом окне, отметка цела"),
    # No answer came, and the deletion may go on: the window says it, and the list is read once more when that is read (#768).
    ("no-answer", WINDOW % CUT_OFF + READS + UNANSWERED + f" const told = [seen(v.window.hit('h2')), seen(v.window.hit('[data-win-body]'))]; await v.hook('system-free-read');",
     f"[told, stands, reads() - before - stands, seen(v.window.hit('h2')), !!v.at('system-free-model', '{CEDAR}'), {SAID}]",
     said([["Караван не ответил на удаление", "Большую папку Караван удаляет дольше, чем ждёт связь. Удаление могло закончиться, а могло ещё идти: отсюда этого не видно. Подождите минуту и закройте окно: страница прочтёт список заново."],
           1, 1, "Освободить место", False, "Ничего не отмечено"]), "ответа нет: сказано словами, а после «OK» список прочитан заново, и удалённой модели в нём нет"),
    ("no-answer-closed", WINDOW % CUT_OFF + READS + UNANSWERED + " await v.hook('system-free-space-close'); const after = reads() - before - stands; await v.unfold('disk');", "[stands, after, v.window === null, v.body('disk').split(' Другое')[0]]",
     said([1, 1, True, "Файлы, которые нужны сборкам 340 ГБ Файлы, которые не нужны ни одной сборке 50 ГБ"]), "то же, а окно закрыли крестиком: список прочитан заново, и строка говорит новое"),
    ("in-part", WINDOW % "it.answers['POST /api/models/gc'] = ({ files }) => ({ ok: false, deleted: [], freedGb: 4, cells: [], stopped: [], strata: [], kept: [{ path: files[0], error: 'x', key: 'gcKeptInPart', params: { why: 'Permission denied' } }] });"
     + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-do');", "[seen(v.window.hit('h2')), seen(v.window.hit('[data-win-body]'))]",
     said(["Удалено не всё", "Освобождено 4 ГБ Cedar-8B/oakworks/Q4/cedar-1.gguf удалена не вся: остальное диск не отдал — Permission denied. Модель уже не целая. Удалите остаток или скачайте модель заново."]),
     "папка ушла не целиком: сколько освободилось и что с моделью, сказано в окне"),
    ("nothing-spare", WINDOW % "const it2 = it.answers['/api/models/unused']; it2.files = it2.files.filter((one) => one.referenced);", "[seen(v.at('system-free-nothing')), v.at('system-free-delete').disabled]",
     said(["Лишнего нет: каждый файл нужен сборкам.", True]), "лишнего нет: сказано"),
    ("no-models", WINDOW % "it.answers['/api/models/unused'].files = [];", "seen(v.at('system-free-nothing'))", said("На этом диске моделей нет."), "моделей нет: сказано"),
    # What goes is what was ticked, as it was when it was ticked.
    ("came-later", WINDOW % "" + MOVES + f" const boxes = {BOXES}; await v.tick('system-free-pick', '{CEDAR}'); come('{NEW}', 9); await beat(); const stands = [{SAID}, seen(v.at('system-free-now')), boxes('{CEDAR}', 'free'), seen(v.at('system-free-model', '{CEDAR}'))];"
     f" await v.hook('system-free-delete'); const asked = {ASKS}; await v.hook('system-free-do');", f"[stands, asked, {SENT}]",
     said([["Отмечено: 1 модель, 10 ГБ", "Свободно 1 500 ГБ, станет 1 510 ГБ", ["some", "some"], "Cedar-8B oakworks · Q4, Q8 · 3 файла · скачан сегодня 19 ГБ"], ["Удалить 1 модель, 10 ГБ?", "Cedar-8B 10 ГБ"], [OLD]]),
     "к отмеченной модели докачали вариант: он не отмечен, квадрат «частично», числа и запрос — только прежние файлы"),
    ("came-ticked", WINDOW % "" + MOVES + f" const boxes = {BOXES}; await v.tick('system-free-pick', '{CEDAR}'); come('{NEW}', 9); await beat(); await v.tick('system-free-pick', '{CEDAR}'); const stands = [{SAID}, boxes('{CEDAR}')]; await v.hook('system-free-delete'); await v.hook('system-free-do');",
     f"[stands, {SENT}]", said([["Отмечено: 1 модель, 19 ГБ", ["all"]], [[*OLD, NEW]]]), "нажали на квадрат «частично»: отмечены все файлы, что есть сейчас"),
    ("came-group", WINDOW % "" + MOVES + f" const boxes = {BOXES}; await v.tick('system-free-pick-all', 'free'); come('{NEW}', 9); come('Maple-3B/oakworks/Q4/maple.gguf', 4); await beat(); const stands = [{SAID}, boxes('free', '{CEDAR}', '{FERN}', 'Maple-3B/oakworks')];"
     " await v.hook('system-free-delete'); await v.hook('system-free-do');", f"[stands, {SENT}]", said([["Отмечено: 2 модели, 12 ГБ", ["some", "some", "all", "none"]], [[*OLD, "Fern-2B/pinelab/Q8/fern.gguf"]]]),
     "отметили всю группу, пришли новая модель и новый вариант: в запросе только то, что было"),
    ("came-refused", WINDOW % "" + MOVES + REFUSES_ONCE % f"come('{NEW}', 9);" + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); await v.hook('system-free-do'); const again = {ASKS}; await v.hook('system-free-do');",
     f"[again, {SENT}]", said([["Удалить 1 модель, 10 ГБ?", CHANGED + " Cedar-8B 10 ГБ"], [OLD, OLD]]), "Караван отказал «список изменился», а вариант уже лежит: второй вопрос его не прибавляет"),
    ("came-amid", WINDOW % "" + MOVES + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); come('{NEW}', 9); await beat(); const asked = {ASKS}; await v.hook('system-free-do');",
     f"[asked, {SENT}]", said([["Удалить 1 модель, 10 ГБ?", "Cedar-8B 10 ГБ"], [OLD]]), "файл пришёл, пока открыт вопрос: вопрос и запрос прежние"),
    ("folder-grew", WINDOW % f"it.answers['/api/models/unused'].files.push({{ path: '{GROWN}', kind: 'safetensors', sizeBytes: 3 * 2 ** 30, ageDays: 0, referenced: false, referencedBy: [], readBy: [], group: '{GROWN}' }});" + MOVES
     + f" const boxes = {BOXES}; await v.tick('system-free-pick', 'Maple-3B/oakworks'); await v.tick('system-free-pick', '{CEDAR}'); const before = {SAID}; grow('{GROWN}', 7); await beat(); const after = [{SAID}, boxes('Maple-3B/oakworks', '{CEDAR}')];"
     f" grow('{GROWN}', 3); await beat(); const back = {SAID}; await v.hook('system-free-delete'); await v.hook('system-free-do');", f"[before, after, back, {SENT}]",
     said(["Отмечено: 2 модели, 13 ГБ", ["Отмечено: 1 модель, 10 ГБ", ["none", "all"]], "Отмечено: 1 модель, 10 ГБ", [OLD]]), "папка модели выросла: галочка с неё снята и сама не вернётся, в запросе её нет"),
    ("file-rewritten", WINDOW % "" + MOVES + f" const boxes = {BOXES}; await v.tick('system-free-pick', '{CEDAR}'); grow('{OLD[0]}', 7); await beat(); const stands = [{SAID}, boxes('{CEDAR}')]; await v.hook('system-free-delete'); await v.hook('system-free-do');",
     f"[stands, {SENT}]", said([["Отмечено: 1 модель, 4 ГБ", ["some"]], [OLD[1:]]]), "файл стал другого размера: это уже не то, что отметили"),
    ("went-and-came", WINDOW % "" + MOVES + f" const boxes = {BOXES}; await v.tick('system-free-pick', '{FERN}'); const [fern] = rows.filter((one) => one.path.startsWith('Fern')); v.caravan.gone([fern.path]); await beat(); v.caravan.answers['/api/models/unused'].files.push(fern); await beat();",
     f"[{SAID}, boxes('{FERN}')]", said(["Ничего не отмечено", ["none"]]), "файл удалили и скачали снова: галочка сама не возвращается"),
    ("needed-meanwhile", WINDOW % "" + MOVES + f" const [fern] = rows.filter((one) => one.path.startsWith('Fern')), need = (on) => Object.assign(fern, {{ referenced: on, referencedBy: on ? ['dune:c1'] : [] }}); await v.tick('system-free-pick', '{FERN}'); need(true); await beat(); const now = {SAID}; need(false); await beat();",
     f"[now, {SAID}]", said(["Ничего не отмечено", "Ничего не отмечено"]), "файл понадобился сборке: из отмеченных он ушёл, и сам обратно не придёт"),
    ("grew-amid", WINDOW % f"it.answers['/api/models/unused'].files.push({{ path: '{GROWN}', kind: 'safetensors', sizeBytes: 3 * 2 ** 30, ageDays: 0, referenced: false, referencedBy: [], readBy: [], group: '{GROWN}' }});" + MOVES
     + f" await v.tick('system-free-pick', 'Maple-3B/oakworks'); await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); grow('{GROWN}', 7); await beat(); await v.hook('system-free-do'); const again = [{ASKS}, v.caravan.asked.length, v.doc.activeElement.getAttribute('data-t')]; await v.hook('system-free-do');",
     f"[again, {SENT}]", said([[["Удалить 1 модель, 10 ГБ?", CHANGED + " Cedar-8B 10 ГБ"], 0, "system-free-back"], [OLD]]),
     "папка выросла, пока открыт вопрос: ничего не ушло, спрошено заново и уже без неё, клавиатура на «Назад»"),
    ("grew-amid-alone", WINDOW % f"it.answers['/api/models/unused'].files.push({{ path: '{GROWN}', kind: 'safetensors', sizeBytes: 3 * 2 ** 30, ageDays: 0, referenced: false, referencedBy: [], readBy: [], group: '{GROWN}' }});" + MOVES
     + f" await v.tick('system-free-pick', 'Maple-3B/oakworks'); await v.hook('system-free-delete'); grow('{GROWN}', 7); await beat(); await v.hook('system-free-do'); const told = [seen(v.window.hit('h2')), v.caravan.asked.length]; await v.hook('system-free-read');",
     f"[told, {SAID}]", said([[CHANGED, 0], "Ничего не отмечено"]), "выросла единственная отмеченная папка: удалять нечего, и это сказано"),
    ("list-lost-amid", WINDOW % "" + MOVES + f" await v.tick('system-free-pick', '{CEDAR}'); await v.hook('system-free-delete'); v.caravan.refuses['/api/models/unused'] = refused(500, 'away'); await beat(); delete v.caravan.refuses['/api/models/unused']; await v.hook('system-free-do');",
     SENT, said([OLD]), "список на минуту не прочитан, пока открыт вопрос: ответ «да» остаётся ответом на него"),
    ("find-cut", WINDOW % "" + MOVES + f" await v.tick('system-free-pick', '{CEDAR}'); await v.type('system-free-find', 'cedar'); v.cut(); await v.beat(); const told = [v.at('system-free-find').value, ({BOXES})('{CEDAR}')[0], {SAID}, seen(v.at('system-free-unread')), v.says('disk')]; await v.hook('system-free-delete'); const asked = {ASKS}[0]; await v.hook('system-free-back'); v.mend(); await v.beat();",
     f"[told, asked, v.at('system-free-find').value, ({BOXES})('{CEDAR}')[0], v.at('system-free-unread')]", said([["cedar", "all", "Отмечено: 1 модель, 10 ГБ", "Не прочитано: away", ["none", "Не прочитано: away"]], "Удалить 1 модель, 10 ГБ?", "cedar", "all", None]),
     "связь пропала, пока открыто окно: слова поиска, отметки и список на месте, причина рядом"),
    ("bar-cut", WINDOW % "" + " const bar = (el) => el.querySelectorAll('[data-t=\"system-disk-bar\"] i').map((one) => one.getAttribute('title').replace(/\\s/g, ' ')); const were = bar(v.window); v.cut('/api/models/unused'); await v.beat(); await v.unfold('disk');",
     "[JSON.stringify(were) === JSON.stringify(bar(v.window)), were.length, bar(v.row('disk')).length, v.says('disk'), v.body('disk').includes('Не прочитано: away')]", said([True, 4, 2, ["good", "свободно 1 500 из 7 000 ГБ"], True]),
     "файлы не прочли в этот раз: окно делит диск по прежнему списку, а строка говорит, чего не знает, и окна больше не предлагает"),
    ("owners-lost", WINDOW % "" + MOVES + f" await v.tick('system-free-pick', '{CEDAR}'); v.caravan.answers['/api/models/unused'].ownersUnknown = UNREAD; await v.beat(); const told = [seen(v.window.hit('[data-win-body]')), v.at('system-free-list') === null, v.at('system-free-delete').disabled]; delete v.caravan.answers['/api/models/unused'].ownersUnknown; await v.beat();",
     f"[told, {SAID}]", said([["Какие файлы нужны сборкам, неизвестно. Не прочитано: " + UNREAD, True, True], "Отмечено: 1 модель, 10 ГБ"]), "пока открыто окно, Караван перестал знать, чьи файлы: списка нет, удалить нечего, причина словами; узнал снова — отметка на месте"),
    ("needs-cut", WINDOW % "" + " await v.hook('system-free-needed'); const of = () => seen(v.at('system-free-list')).split('Нужны сборкам')[1], were = of(); v.cut(); await v.beat();", "[were === of(), were.includes('dune')]", "[true, true]", "связь пропала: чьим сборкам нужна модель, сказано по-прежнему"),
    ("beat", WINDOW % "" + f" await v.tick('system-free-pick', '{CEDAR}'); v.caravan.gone(['Fern-2B/pinelab/Q8/fern.gguf']); await v.beats[0][0](); await settle();", f"[{LIST}[0], seen(v.at('system-free-picked')), v.window.open]",
     said(["Сборок нет 1 модель 10 ГБ", "Отмечено: 1 модель, 10 ГБ", True]), "страница перечитала диск: открытое окно говорит новое, отметка цела"),
]

if __name__ == "__main__":
    sys.exit(run("system disk", "._system_disk_probe.mjs", PREAMBLE, PINS, stubs="dialogs"))
