#!/usr/bin/env python3
"""The page /system itself (#768): its rows, how one opens, what an address opens, who sees what, and what it says when the controller does not answer.

The rows' own words are read by the tests named after them; the table of the dots by test_js_system_dots.py.
"""
import json
import sys

from _js_pins import run
from _js_system_page import PREAMBLE

PINS = [
    ("rows", "const v = await Visit.open();", "[v.rows, v.opened, v.row('caravan').getAttribute('data-sys-row')]",
     json.dumps([["caravan", "scouts", "disk", "driver", "people", "agents", "settings"], [], "caravan"]), "строки стоят по порядку, все закрыты"),
    ("opens", "const v = await Visit.open(); await v.unfold('scouts'); const first = [v.opened, v.address, v.at('system-row-toggle', 'scouts').getAttribute('aria-expanded')];"
     " await v.unfold('caravan'); const both = [v.opened, v.address]; await v.hook('system-row-toggle', 'caravan');",
     "[first, both, v.opened, v.address]",
     json.dumps([[["scouts"], "#scouts", "true"], [["caravan", "scouts"], "#caravan"], ["scouts"], "#scouts"]),
     "нажатие на имя открывает и закрывает строку, адрес называет открытую последней"),
    ("line", "const v = await Visit.open(); await v.press('[data-t=\"system-row\"][data-t-id=\"caravan\"] .sys-state'); const opened = v.opened;"
     " v.doc.getSelection = () => 'версия'; await v.press('[data-t=\"system-row\"][data-t-id=\"caravan\"] .sys-state');", "[opened, v.opened]",
     json.dumps([["caravan"], ["caravan"]]), "вся линия открывает строку, а выделенный текст её не закрывает"),
    ("closed-says-nothing", "const v = await Visit.open(); const shut = [v.body('caravan'), v.row('caravan').hit('.sys-body').hidden]; await v.unfold('caravan');",
     "[shut, v.row('caravan').hit('.sys-body').hidden]", json.dumps([["", True], False]), "закрытая строка ничего не прячет в разметке"),
    ("address", "const at = async (hash) => (await Visit.open({ hash })).opened;",
     "[await at('#scouts'), await at('#security'), await at('#controller'), await at('#diag'), await at('#vllm'), await at('#nonsense'), await at('')]",
     json.dumps([["scouts"], ["people"], ["caravan"], ["caravan"], [], [], []]), "адрес открывает строку, прежние вкладки и «Безопасность» из меню доски ведут туда, куда ушли, «#vllm» ничего не открывает"),
    ("address-later", "const v = await Visit.open(); v.address = '#scouts'; v.heard.hashchange(); await settle();", "[v.opened, v.doc.brought.length]",
     json.dumps([["scouts"], 1]), "адрес сменили на открытой странице: строка открылась, и окно пришло к ней"),
    ("brought", "const v = await Visit.open({ hash: '#scouts' });", "v.doc.brought.map((one) => one.getAttribute('data-sys-row'))",
     json.dumps(["scouts"]), "страница приходит к строке из адреса"),
    ("keyboard", "const v = await Visit.open(); await v.unfold('scouts'); await v.hook('system-scout-token-show');"
     " const shown = v.at('system-scout-token') !== null; await v.hook('system-scout-token-show');", "[shown, v.doc.activeElement.getAttribute('data-t'), v.at('system-scout-token')]",
     json.dumps([True, "system-scout-token-show", None]), "клавиатура остаётся на нажатой кнопке, когда строка нарисована заново"),
    ("keyboard-lost", "const v = await Visit.open(); await v.unfold('scouts'); v.at('system-scout-token-show').focus();"
     " v.page.me.value = { ...v.page.me.value, role: 'viewer' }; v.page.paint();", "[v.doc.activeElement.getAttribute('data-t'), v.doc.activeElement.getAttribute('data-t-id')]",
     json.dumps(["system-row-toggle", "scouts"]), "кнопка под клавиатурой ушла: клавиатура на имени строки"),
    # The made-up document gives the keyboard back to a control that is barred no more; a browser does not, so the pin takes it away as a browser does.
    ("keyboard-barred", "const v = await Visit.open(); await v.unfold('agents'); const real = v.page.get; let barred = null;"
     " v.page.get = async (path, options) => { if (options?.method === 'POST') { barred = v.at('system-right-turn', 'engine_ids.review').disabled; v.doc.holds = null; } return real(path, options); };"
     " await v.hook('system-right-turn', 'engine_ids.review');",
     "[barred, v.at('system-right-turn', 'engine_ids.review').getAttribute('aria-checked'), v.doc.activeElement.getAttribute('data-t'), v.doc.activeElement.getAttribute('data-t-id')]",
     json.dumps([True, "true", "system-right-turn", "engine_ids.review"]), "выключатель ждал ответа сервера и был закрыт, браузер снял с него клавиатуру: она снова на нём"),
    ("keyboard-barred-gone-on", "const v = await Visit.open(); await v.unfold('agents'); const real = v.page.get; let go; const slow = new Promise((done) => { go = done; });"
     " v.page.get = async (path, options) => { if (options?.method === 'POST') await slow; return real(path, options); }; await v.hook('system-right-turn', 'engine_ids.review');"
     " const barred = v.at('system-right-turn', 'engine_ids.review').disabled; v.at('system-row-toggle', 'scouts').focus(); go(); await settle();",
     "[barred, v.at('system-right-turn', 'engine_ids.review').disabled, v.doc.activeElement.getAttribute('data-t-id')]",
     json.dumps([True, False, "scouts"]), "пока выключатель ждал, человек ушёл дальше: клавиатура там, куда он ушёл"),
    ("keyboard-heirs", "const told = []; const go = async (row, ...steps) => { const v = await Visit.open({ before: (it) => { it.events = Array.from({ length: 30 }, (_, at) => ({ ...it.events[4], at: NOW - at * 90, target: { storeId: 'local', repo: `made/up-${at}` } })); } });"
     " await v.unfold(row); for (const step of steps) if (typeof step === 'function') await step(v); else await v.hook(...step); const at = v.doc.activeElement; told.push([at.getAttribute('data-t'), at.getAttribute('data-t-id')]); };"
     " const EDIT = ['system-right-edit', 'models.download'], FILE = (v) => { v.at('system-file-load').focus(); return v.file('kept.json', 'system-file-input', v.caravan.bundle(false)); };"
     " await go('agents', EDIT); await go('agents', EDIT, ['system-right-shut']); await go('agents', EDIT, ['system-right-save']); await go('agents', ['system-agent-add']); await go('agents', ['system-agent-add'], ['system-agent-add-shut']);"
     " await go('agents', ['system-agent-add'], async (v) => { await v.type('system-agent-name', 'scribe'); await v.send('system-agent-form'); });"
     " await go('agents', ['system-token-revoke']); await go('agents', ['system-journal-more'], ['system-journal-more']); await go('people', ['system-person-add'], ['system-person-add-shut']); await go('people', ['system-person-add'], async (v) => { await v.type('system-person-new-name', 'vera'); await v.type('system-person-new-password', 'long-enough-1'); await v.send('system-person-form'); }); await go('people', ['system-person-delete', 'otto']);"
     " await go('people', ['system-entry-close', 's1']); await go('settings', FILE); await go('settings', FILE, ['system-file-shut']);", "told",
     json.dumps([["system-right-turn", "models.download"]] * 3 + [["system-agent-name", None], ["system-agent-add", None], ["system-agent-add", None], ["system-token-issue", None], ["system-journal-seek", None], ["system-person-add", None], ["system-person-add", None], ["system-person-add", None],
                 ["system-people-close-others", None], ["system-file-shut", None], ["system-file-load", None]]), "кнопка ушла после нажатия: клавиатура рядом, на том, что нажатием ничего не меняет"),
    ("keyboard-barred-heirs", "const told = []; for (const steps of [[['system-token-revoke']], [['system-right-edit', 'catalog.read'], ['system-right-chip', 'oasis'], ['system-right-save']]]) { const v = await Visit.open(); await v.unfold('agents'); const real = v.page.get;"
     " v.page.get = async (path, options) => { if (options?.method === 'POST') { told.push(v.at(steps.at(-1)[0]).disabled); v.doc.holds = null; } return real(path, options); }; for (const step of steps) await v.hook(...step); told.push(v.doc.activeElement.getAttribute('data-t')); }", "told",
     json.dumps([True, "system-token-issue", True, "system-right-turn"]), "кнопка ждала ответа закрытой, браузер снял с неё клавиатуру, и с ответом кнопка ушла: клавиатура рядом"),
    # Every field of the page where a person types, and how it is come to.
    ("cut", "const told = [], FORM = [['system-person-add']], MODEL = [['system-right-edit', 'drafts.prepare'], ['system-right-more']], OWN = [['system-token-issue'], ['system-token-term', 'own']];"
     " for (const [row, steps, hook] of [['people', FORM, 'system-person-new-name'], ['people', FORM, 'system-person-new-password'], ['people', [['system-person-password', 'otto']], 'system-password-field'], ['agents', [['system-agent-add']], 'system-agent-name'], ['agents', MODEL, 'system-right-type'],"
     " ['agents', [['system-right-turn', 'assemblies.restart'], ['system-right-more']], 'system-right-type'], ['agents', [], 'system-journal-seek'], ['agents', OWN, 'system-token-date'], ['disk', [['system-free-space-open']], 'system-free-find'], ['settings', [['system-file-secrets']], 'system-file-pass']]) {"
     " const v = await Visit.open(); await v.unfold(row); for (const step of steps) await v.hook(...step); const field = v.at(hook); await v.type(hook, 'ce'); field.focus(); field.setSelectionRange(1, 1);"
     " for (const turn of [() => v.cut(), () => v, () => v.mend()]) { await turn().beat(); if (v.at(hook) !== field || field.value !== 'ce' || v.doc.activeElement !== field || field.selectionStart !== 1) told.push(`${hook}: ${v.at(hook) === field} ${field.value}`); } }", "told",
     "[]", "связь пропала на два такта и вернулась: в любом поле страницы набранное, курсор и клавиатура на месте"),
    ("keyboard-asked", "const told = []; for (const agrees of [false, true]) { ASKED.agrees = agrees; const v = await Visit.open(); await v.unfold('scouts'); await v.hook('system-scout-token-swap');"
     " told.push(v.doc.activeElement.getAttribute('data-t')); }", "[told, ASKED.length]", json.dumps([["system-scout-token-swap"] * 2, 2]), "вопрос берёт клавиатуру себе, а с любым ответом она снова на кнопке, которая спросила"),
    ("same-elements", "const v = await Visit.open(); await v.unfold('scouts'); const before = v.at('system-machine', 'dune'); await v.page.read();", "v.at('system-machine', 'dune') === before",
     "true", "новое чтение пишет строки на их же месте"),
    ("beat", "const v = await Visit.open(); const [[beat, ms]] = v.beats, before = v.caravan.calls.length; beat(); await settle(); const looked = v.caravan.calls.length - before;"
     " v.doc.hidden = true; beat(); await settle(); const hidden = v.caravan.calls.length - before - looked; v.doc.hidden = false; v.doc.fire('visibilitychange'); await settle();",
     "[ms, looked > 0, hidden, v.caravan.calls.length - before - looked > 0]", json.dumps([30000, True, 0, True]),
     "страница читает раз в 30 с, пока на неё смотрят, и сразу, как к ней вернулись"),
    ("slow", "const v = await Visit.open(); const [[beat]] = v.beats, get = v.page.get, held = [], slow = (path) => path === '/api/topology'; v.page.get = async (path, how) => { const said = await get(path, how); if (slow(path)) await new Promise((free) => held.push(free)); return said; };"
     " v.caravan.host('oasis', { online: false }); beat(); await settle(); beat(); await settle(); const asked = held.length, others = v.caravan.calls.filter(([, path]) => path === '/api/controller-info').length; held.shift()(); await settle(); const heard = v.says('scouts')[0];"
     " beat(); await settle(); void v.page.read(); await settle();", "[asked, others, heard, held.length]", json.dumps([1, 3, "bad", 2]),
     "ответ идёт дольше такта: на такте второй раз не спрашивают, и ответ не потерян, остальные строки не ждут; после изменения спрашивают заново"),
    ("slow-row", "const v = await Visit.open(); const [[beat]] = v.beats, get = v.page.get, held = []; v.page.get = async (path, how) => { const said = await get(path, how); if (path === '/api/auth/overview') await new Promise((free) => held.push(free)); return said; };"
     " v.caravan.answers['/api/auth/overview'].users.pop(); for (const _ of [1, 2]) { beat(); await settle(); } const asked = held.length; held.shift()(); await settle();", "[asked, v.says('people')[1]]", json.dumps([1, "1 человек · 5 входов, из них 2 старых"], ensure_ascii=False),
     "то же с тем, что спрашивает сама строка"),
    ("twice", "const v = await Visit.open(); const get = v.page.get, held = []; v.page.get = async (path, how) => { if (how?.method === 'POST') await new Promise((free) => held.push(free)); return get(path, how); };"
     " const ask = (id) => v.page.call('/api/auth/sessions/revoke', { method: 'POST', body: { old: [id] } }).then(({ revoked }) => revoked, (error) => error.message), told = async (...ids) => { const asked = ids.map(ask); await settle(); const n = held.length; held.splice(0).forEach((go) => go()); return [n, await Promise.all(asked)]; };"
     " const first = await told('s4', 's4', 's5'), again = await told('s4'); v.caravan.refuses['POST /api/auth/sessions/revoke'] = refused(500, 'away'); const shut = await told('s5', 's5'); v.caravan.refuses = {};", "[first, again, shut, (await told('s5'))[0]]",
     json.dumps([[2, [1, 1, 1]], [1, [0]], [1, ["away", "away"]], 1]), "то же изменение, пока на него не ответили, — одно изменение, и ответ или отказ слышат оба нажатия; после ответа его просят снова"),
    ("refused", "const v = await Visit.open({ before: (it) => { it.refuses['/api/topology'] = refused(502, 'the store is away'); } }); await v.unfold('scouts');",
     "[v.says('scouts'), v.body('scouts'), v.says('caravan')[0]]",
     json.dumps([["none", "Не прочитано: the store is away"], "Не прочитано: the store is away. Страница спросит ещё раз сама, через полминуты.", "good"], ensure_ascii=False),
     "отказ сказан в своей строке, другие строки читаются"),
    ("refused-stop", "const told = async (why, lang) => { const v = await Visit.open({ before: (it) => { it.refuses['/api/topology'] = refused(502, why); } }); await I.setLang(lang); await v.unfold('scouts'); const said = v.body('scouts'); await I.setLang('ru'); return said; };",
     "[await told('The store is away.', 'ru'), await told('away', 'zh')]", json.dumps(["Не прочитано: The store is away. Страница спросит ещё раз сама, через полминуты.", "未读取：away。 半分钟后页面会自动再次读取。"], ensure_ascii=False),
     "причина со своей точкой второй не получает, а без неё получает точку языка страницы"),
    ("refused-later", "const v = await Visit.open(); const before = v.says('scouts')[0]; v.caravan.refuses['/api/topology'] = refused(502, 'the store is away'); await v.page.read();"
     " const lost = v.says('scouts'); delete v.caravan.refuses['/api/topology']; await v.page.read();", "[before, lost, v.says('scouts')[0]]",
     json.dumps(["good", ["none", "Не прочитано: the store is away"], "good"], ensure_ascii=False), "ответ до отказа не выдают за сегодняшний, после отказа строка возвращается"),
    ("reading", "const v = new Visit(new MadeUpCaravan(), ''); v.page.paint();", "[v.says('caravan'), v.says('scouts')]",
     json.dumps([["none", "Читаю…"], ["none", "Читаю…"]], ensure_ascii=False), "до ответа строка говорит, что читает"),
    ("late-answer", "const v = await Visit.open(); let first; const slow = new Promise((done) => { first = done; }); const reading = v.page.topology, turns = [() => slow, async () => ({ nodes: [], proxies: [] })];"
     " reading.ask = () => turns.shift()(); const old = reading.again(); await reading.again(); first({ nodes: HOSTS, proxies: [] }); await old;", "reading.value.nodes.length",
     "0", "старый вопрос, на который ответили позже нового, ничего не меняет"),
    ("viewer", "const v = await Visit.open({ role: 'viewer' }); await v.unfold('scouts'); await v.unfold('caravan');",
     "[v.buttons('scouts'), v.buttons('caravan'), v.doc.getElementById('userChipName').textContent]", json.dumps([[], [], "mira · наблюдатель"], ensure_ascii=False),
     "кто только смотрит, видит строки и ни одной кнопки, которая меняет"),
    ("role-taken", "const v = await Visit.open(), SHUT = ['system-token-issue', 'system-person-add', 'system-scout-token-swap', 'system-free-space-open'], shown = () => [v.page.role, SHUT.filter((hook) => v.at(hook)).length, v.doc.getElementById('userChipName').textContent];"
     " for (const id of v.rows) await v.unfold(id); const first = shown(); v.caravan.answers['/api/auth/me'].role = 'viewer'; await v.beat(); const taken = shown(); v.cut('/api/auth/me'); await v.beat(); const cut = shown(); v.mend(); v.caravan.answers['/api/auth/me'].role = 'admin'; await v.beat();",
     "[first, taken, cut, shown()]", json.dumps([["admin", 4, "mira"], ["viewer", 0, "mira · наблюдатель"], ["viewer", 0, "mira · наблюдатель"], ["admin", 4, "mira"]], ensure_ascii=False),
     "администратора сделали наблюдателем: на следующем такте кнопок нет; ответ о роли не прочёлся — роль прежняя; вернули — кнопки снова есть"),
    ("role-given", "const v = await Visit.open({ role: 'viewer' }), shown = () => [v.says('agents')[0], !!v.at('system-token-issue')]; await v.unfold('agents'); const first = shown(); v.caravan.answers['/api/auth/me'].role = 'admin'; await v.beat();",
     "[first, shown()]", json.dumps([["none", False], ["good", True]]), "наблюдателя сделали администратором: на том же такте прочитано и то, что видит только администратор"),
    ("version", "const v = await Visit.open(), chip = v.doc.getElementById('projectGitBranch'), at = () => [chip.textContent, chip.title.split('\\n')[0], v.fact('caravan', 'version')]; await v.unfold('caravan'); const first = at();"
     " for (const door of ['/api/state', '/api/controller-info']) v.caravan.answers[door].appVersion = '2.4.0'; v.caravan.answers['/api/state'].projectGit = { baked: true, head: 'fed4321' }; await v.beat(); const next = at(); v.cut('/api/state'); await v.beat();", "[first, next, at()[0]]",
     json.dumps([["v2.3.1", "v2.3.1 · abc1234de", "2.3.1, сборка программы abc1234de"], ["v2.4.0", "v2.4.0 · fed4321", "2.4.0, сборка программы abc1234de"], "v2.4.0"], ensure_ascii=False),
     "вышел новый выпуск: номер в шапке тот же, что в строке «Караван»"),
    ("no-accounts", "const v = await Visit.open({ before: (it) => { it.answers['/api/auth/me'] = { enabled: false }; } });", "[v.page.admin(), v.doc.getElementById('userChip').hidden]",
     "[true, true]", "Караван без учётных записей: у страницы один хозяин"),
    ("signed-out", "const v = await Visit.open({ before: (it) => { it.answers['/api/auth/me'] = { enabled: true, authenticated: false }; } });", "[v.page.admin(), v.says('caravan')[0]]",
     json.dumps([False, "good"]), "вход без прав: строки читаются, менять нельзя"),
    ("standing", "const v = await Visit.open(); const all = v.page.standing; for (const door of ['/api/topology', '/api/state', '/api/controller-info']) v.caravan.refuses[door] = refused(503, 'the store is away');"
     " await v.page.read();", "[all, v.page.standing]", json.dumps([["ready", ""], ["error", "Не прочитано: the store is away"]], ensure_ascii=False),
     "страница готова, когда прочитана хоть одна строка, и говорит об отказе, когда ни одной"),
    ("language", "const v = await Visit.open({ lang: 'en' });", "[seen(v.at('system-row-toggle', 'caravan')), v.says('scouts')[1]]",
     json.dumps(["Caravan", "2 of 2 connected · version 2.24.0"]), "строки говорят на языке страницы"),
    ("logout", "const v = await Visit.open(); await v.press('#userChipBtn'); const open = [v.doc.getElementById('userMenu').hidden, v.doc.getElementById('userChipBtn').getAttribute('aria-expanded')];"
     " await v.press('#userMenuLogout');", "[open, v.caravan.asked, v.doc.defaultView.location.href]", json.dumps([[False, "true"], [["auth/logout", {}]], "/login"]),
     "выход — в меню с именем, как на всех страницах"),
]

if __name__ == "__main__":
    sys.exit(run("system page", "._system_page_probe.mjs", PREAMBLE, PINS, stubs="dialogs"))
