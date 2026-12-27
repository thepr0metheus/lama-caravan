#!/usr/bin/env python3
"""The panel under Routing: what a model does and what a pool's rows do, each in one phrase (issue #754).

The real page (static/js/pool-board.js) is drawn in Node with the real modules, over what the controller answers (_js_routing_page.py). The pins point at a
card or click it, and read what a person sees in the panel: the model's phrase with its facts and the reason under it, the phrase of each row of a pool,
and, while nothing is pointed at, the hint with the key to the marks. Which row takes the next request is the controller's answer: the panel says it in
words. The widths, the wrapped phrases and the height are the real browser's (scripts/test_js_routing_chrome.py).

Run: python3 scripts/test_js_pool_panel.py
"""
import json
import sys

from _js_pins import run as js_run
from _js_routing_page import PREAMBLE

# How a pin points at a card and reads the panel.
READERS = r"""
const dock = (w) => w.root.hit('[data-t="pb-dock"]');
const at = (w, key) => w.root.hit('[data-pb-node="' + key + '"]');
const pick = async (w, key) => { await w.board.click({ target: at(w, key), preventDefault() {}, stopPropagation() {} }); await settle(); return w; };
const point = (w, el) => { w.board.hover({ target: el, clientX: 5, clientY: 5 }); return w; };
const one = (w, hook) => all(dock(w), hook)[0];
const state = (w) => dock(w).getAttribute("data-t-state");
// Whether what the panel says of a card is out of reach of the pointer and the keyboard.
const shut = (w) => one(w, "pb-dock-in").hasAttribute("inert");
// The model's part: its mark, the phrase, the lines under it, the facts by name, the button, the queue under them.
const told = (w) => { const el = one(w, "pb-dock-cell"); return el ? [el.getAttribute("data-t-state"), text(all(el, "pb-dock-say")[0]), ...all(el, "pb-dock-why").map(text)] : null; };
const facts = (w) => Object.fromEntries(all(dock(w), "pb-dock-fact").map((el) => [text(el.children[0]), text(el.children[1]).replaceAll(" ,", ",")]));
const queue = (w) => text(dock(w).hit(".pb-queue-live"));
const model = async (w, id = "a") => { await pick(w, "model:out:mm:" + id); return [...told(w), facts(w)]; };
// One model of a group on GPU 1 and what is changed about it: `models` — what the scout says of it, `said` — its row in the group's answer; null — it is of no group.
const alone = (models, said, over = {}, more = {}) => ONE({ a: models, ...more.models }, said ? [cell("a", { lastRun: RUN(1, 31666, 24.8), ...said }), ...(more.cells || [])] : [cell("z")], over, more);
const tell = (...how) => model(alone(...how));
// A pool in the panel: each row's number, the mark's look, the name, the place, the phrase; the row that takes the next request is marked by its class.
const row = (el) => [(el.classes.includes("next") ? "▶" : "") + text(el.hit(".pb-rank")), el.getAttribute("data-t-state"), text(el.hit(".pb-target")), text(all(el, "pb-dock-say")[0])];
const rows = async (w, id = "p0") => { await pick(w, "pool:" + id); return all(dock(w), "pb-dock-step").map(row); };
const phrases = async (w, id) => (await rows(w, id)).map((r) => r[3]);
// What a row says of its model, as the row that takes the next request and as one that does not: beside it stands a live model.
const says = async (models, said, over = {}, more = {}) => { const b = { word: "running", mem: { 0: 4096 } }, out = [];
  for (const next of more.next || [TAKES(1), TAKES(2)]) out.push((await phrases(alone(models, said, over, { ...more, models: { b, ...more.models }, next: [next] })))[0]);
  return out; };
// An account's row in the first place of a pool of two, the same way; `reason` — the proxy's word on it.
const plan = async (reason, over = {}, answers = [TAKES(1, { r1: reason }), TAKES(2, { r1: reason })], more = {}) => { const out = [];
  for (const next of answers) { const w = page({ accounts: [ACCOUNT("plan", "Plan", over), ACCOUNT("key", "Key")], pools: [["pool", "@plan/sol", "@key/luna"]], next: [next], ...more });
    w.top.modelLevels = more.levels || null; out.push((await phrases(w))[0]); }
  return out; };
const OUTSIDER = (stopping) => ({ heldBy: [{ cellId: "c-b", name: "b", cards: [1], barred: "stands on a card of the group", stopping }] });
const clock = (w) => { const timers = new Map(); let n = 0; w.board.win = { setTimeout: (f, ms) => { timers.set(n += 1, { f, ms }); return n; }, clearTimeout: (id) => timers.delete(id) };
  return { waits: () => [...timers.values()].map((one) => one.ms), pass: (ms) => { for (const [id, one] of [...timers]) if (one.ms <= ms) { timers.delete(id); one.f(); } } }; };
"""

FREED = "Караван сначала освободит карту"

PINS = [
    # ── a pool: one phrase a row
    ("the_owner_s_pools", "", '''(async () => { const w = OWNER(); return [await rows(w, "p3"), await rows(w, "p2")]; })()''', json.dumps([
        [["▶1", "held", "south GPU 1", "заглушена: следующий запрос разбудит её, загрузка ≈25 с"], ["2", "live", "north GPU 1", "живая: запрос дойдёт сюда, если строка 1 не ответит"],
         ["3", "off", "old-01 sabre", "выключена: пул её пропускает"]],
        [["▶1", "live", "north GPU 1", "живая: возьмёт следующий запрос сразу"], ["2", "held", "south GPU 1", "заглушена: запрос дойдёт сюда, если строка 1 не ответит"],
         ["3", "off", "old-01 sabre", "выключена: пул её пропускает"], ["4", "ready", "sol Plan", "возьмёт запрос, если строка 1 не ответит"]],
    ], ensure_ascii=False), "Расклад 22.12.2026: у каждой строки пула одна фраза, как на картинке «выбран пул»"),

    ("rows_with_no_rope", "", '''(async () => { const w = OWNER(); return [await rows(w, "p0"), await phrases(w, "p1"), all(dock(w), "pb-dock-step").map((el) => el.children.length)]; })()''', json.dumps([
        [["1", "open", "без каната", "без каната: пул её пропускает"], ["2", "open", "без каната", "без каната: пул её пропускает"], ["▶3", "ready", "sol Plan", "возьмёт следующий запрос"]],
        ["без каната: пул её пропускает", "без каната: пул её пропускает"], [4, 4]], ensure_ascii=False), "Строка без каната: сказано вместо имени и во фразе; место значка остаётся, имена стоят в столбик"),

    ("a_live_row", "", '''says({ word: "running", mem: { 1: 9 } }, { mark: "open", card: 1 })''',
     json.dumps(["живая: возьмёт следующий запрос сразу", "живая: запрос дойдёт сюда, если строка 2 не ответит"], ensure_ascii=False), "Живая: возьмёт сразу — или запрос дойдёт сюда"),
    ("a_parked_row", "", '''says({}, {})''', json.dumps(["заглушена: следующий запрос разбудит её, загрузка ≈25 с", "заглушена: запрос дойдёт сюда, если строка 2 не ответит"], ensure_ascii=False),
     "Заглушённая: следующий запрос разбудит её, и сколько она грузится"),
    ("a_parked_row_nobody_measured", "", '''says({}, { lastRun: { state: "unmeasured" } })''',
     json.dumps(["заглушена: следующий запрос разбудит её, загрузка: не измеряли", "заглушена: запрос дойдёт сюда, если строка 2 не ответит"], ensure_ascii=False), "Загрузку не измеряли — так и сказано"),
    ("a_row_whose_request_waits", "", '''says({}, { queue: { waiting: 1, waitingSince: NOW - 9, running: 0 } })''',
     json.dumps(["заглушена: следующий запрос разбудит её, загрузка ≈25 с", "заглушена: запрос дойдёт сюда, если строка 2 не ответит"], ensure_ascii=False), "Заглушённая, запрос уже ждёт: то же"),
    ("a_row_on_its_way_up", "", '''(async () => [await says({ word: "starting" }, { mark: "open", card: 1 }), await says({ word: "starting" }, null)])()''',
     json.dumps([["встаёт на карту: следующий запрос дождётся её", "встаёт: запрос дойдёт сюда, если строка 2 не ответит"],
                 ["встаёт на карту: следующий запрос пойдёт к ней", "встаёт: запрос дойдёт сюда, если строка 2 не ответит"]], ensure_ascii=False),
     "Встаёт: модель группы запрос дождётся; модели вне групп этого не обещано — её движок может отказать, пока она грузится"),
    ("a_row_that_gives_its_card_up", "", '''says({ word: "running", mem: { 1: 9 } }, { waits: { reason: "leaving", card: 1, next: "c-b" } })''',
     json.dumps(["уступает карту: следующий запрос вернёт её обратно", "заглушена: запрос дойдёт сюда, если строка 2 не ответит"], ensure_ascii=False), "Уступает карту: запрос вернёт её; не следующая — как заглушённая"),
    ("a_row_whose_card_is_held", "", '''says({}, { goes: { card: null, reason: "held" }, waits: { reason: "held", heldBy: OUTSIDER(false).heldBy } }, OUTSIDER(false))''',
     json.dumps(["следующий запрос будет ждать: карту держит чужая сборка", "заглушена: запрос дойдёт сюда, если строка 2 не ответит"], ensure_ascii=False), "Карту держит чужая сборка: запрос будет ждать"),
    ("a_row_that_does_not_start", "",
     '''(async () => { const failed = (over) => ({ mark: "failed", waits: { reason: "failed", error: "out of memory", ...over } }), no = { next: [TAKES(2, { r1: "turned_away" })] };
        return [await says({}, failed({}), {}, no), await says({}, failed({ retryAt: NOW + 24 }), {}, no), await says({}, failed({ retryAt: NOW + 600 }), {}, no), await says({}, failed({ retryAt: null }), {}, no),
          await says({}, { ...failed({ retryAt: NOW - 1 }), mark: "held" })]; })()''',
     json.dumps([["не встаёт: пул её пропускает, потом попробует снова"], ["не встаёт: ещё 24 с пул её пропускает, потом попробует снова"], ["не встаёт: ещё 10:00 пул её пропускает, потом попробует снова"],
                 ["не встаёт: пул её пропускает"], ["не встаёт: следующий запрос попробует запустить её снова", "не встаёт: запрос дойдёт сюда, если строка 2 не ответит"]], ensure_ascii=False),
     "Не встаёт: сколько ещё пул её пропускает — по часам сервера; навсегда — без «потом»; срок вышел — следующий запрос попробует снова"),
    ("a_model_no_card_takes", "",
     '''says({}, { cardFit: { by: "lastRun", takes: [], refused: [1], words: "no card of the group takes it" } }, {}, { next: [TAKES(2, { r1: "no_card" })] })''',
     json.dumps(["не встаёт: пул её пропускает"], ensure_ascii=False), "Ни одна карта группы её не вмещает: пул пропускает её всегда"),
    ("a_row_the_pool_passes_over", "",
     '''(async () => { const no = (reason, more = {}) => ({ next: [TAKES(2, { r1: reason })], ...more }), up = { word: "running", mem: { 1: 9 } };
        return [await says({}, { mark: "off" }, { on: false }, no("stopped")), await says(up, { mark: "off", card: 1 }, { on: false }, no("stopped")), await says({}, null, {}, no("stopped")),
          await says(up, null, {}, no("unavailable")), await says({ word: "failed", crash: { count: 3, gaveUp: true } }, null, {}, no("stopped")),
          await says({}, {}, {}, no("machine_silent", { node: { online: false } })), await says(up, null, {}, no("machine_silent", { node: { online: false } }))].flat(); })()''',
     json.dumps(["группа выключена: пул её пропускает", "группа выключена: пул её пропускает", "выключена: пул её пропускает", "сейчас не берёт запросы: пул её пропускает", "не встаёт: пул её пропускает",
                 "машина молчит: пул её пропускает", "машина молчит: пул её пропускает"], ensure_ascii=False),
     "Отказ модели: группа выключена (и пока она доводит ответы), выключена, не встаёт после падений, машина молчит — и слова «пул её пропускает»"),
    ("a_foreign_assembly_on_the_group_s_card", "",
     '''(async () => { const w = ONE({ b: { word: "running", mem: { 1: 9 } }, c: { word: "running", mem: { 0: 9 } } }, [cell("a")], OUTSIDER(true), { next: [TAKES(2, { r1: "unavailable" })] });
        return phrases(w); })()''',
     json.dumps(["не принимает запросы, пока стоит на карте группы: пул её пропускает", "живая: возьмёт следующий запрос сразу"], ensure_ascii=False), "Чужая на карте включённой группы: запросов не принимает"),
    ("the_server_and_the_scout_differ", "",
     '''(async () => { const live = [{ word: "running", mem: { 1: 9 } }, { mark: "open", card: 1 }], next = (...list) => ({ next: list });
        return [await says(...live, {}, next(TAKES(2, { r1: "unavailable" }))), await says({}, {}, {}, next(TAKES(2, { r1: "turned_away" }))), await says({}, null, {}, next(TAKES(1)))].flat(); })()''',
     json.dumps(["сейчас не берёт запросы: пул её пропускает", "сейчас не берёт запросы: пул её пропускает", "возьмёт следующий запрос"], ensure_ascii=False),
     "Сервер и скаут на миг расходятся: кто следующий, говорит сервер; значок остаётся за скаутом, фраза ему не противоречит"),
    ("a_live_row_the_proxy_knows_more_of", "",
     '''(async () => { const live = [{ word: "running", mem: { 1: 9 } }, { mark: "open", card: 1 }], next = (...list) => ({ next: list });
        return [await says(...live, {}, next(TAKES(1, { r1: "busy" }), TAKES(2, { r1: "busy" }))), await says(...live, {}, next(TAKES(1, { r1: "probe" }), TAKES(2, { r1: "probe" })))].flat(); })()''',
     json.dumps(["живая, но занята: следующий запрос встанет в её очередь", "занята: запрос дойдёт сюда, если строка 2 не ответит", "живая: следующий запрос проверит, отвечает ли она",
                 "живая: запрос дойдёт сюда, если строка 2 не ответит"], ensure_ascii=False),
     "Живая, но занята: запрос встанет в её очередь; прокси только что не дозвонился — запрос проверит"),
    ("a_parked_row_the_proxy_calls_busy", "",
     '''says({}, { queue: { waiting: 1, waitingSince: NOW - 9, running: 0 } }, {}, { next: [TAKES(2, { r1: "busy" })] })''',
     json.dumps(["заглушена: запрос дойдёт сюда, если строка 2 не ответит"], ensure_ascii=False), "«Занята» — слово о живой: заглушённая, у которой уже ждут, так и остаётся заглушённой"),
    ("a_failed_row_the_server_names", "",
     '''(async () => { const failed = { mark: "failed", waits: { reason: "failed", error: "x", retryAt: NOW + 24 } }, full = { cardFit: { by: "lastRun", takes: [], refused: [1], words: "no card takes it" } }, next = { next: [TAKES(1)] };
        return [await says({}, failed, {}, next), await says({}, full, {}, next), await says({}, { ...failed, mark: "held", waits: { ...failed.waits, retryAt: NOW - 1 } }, {}, { next: [TAKES(2, { r1: "turned_away" })] })].flat(); })()''',
     json.dumps(["не встаёт: следующий запрос попробует запустить её снова"] * 2 + ["не встаёт: пул её пропускает"], ensure_ascii=False),
     "Не встаёт, а сервер уже назвал её следующей: запрос попробует снова; срок отказа вышел, а сервер ещё пропускает — так и сказано"),
    ("a_model_its_machine_says_nothing_of", "", '''says({ word: "unknown" }, null)''', json.dumps(["возьмёт следующий запрос", "возьмёт запрос, если строка 2 не ответит"], ensure_ascii=False),
     "Машина не говорит, что с моделью: сказано только, когда дойдёт запрос"),
    ("a_silent_machine_whose_group_waits", "", '''says({}, {}, {}, { node: { online: false } })''',
     json.dumps(["следующий запрос будет ждать: машина молчит", "машина молчит: запрос дойдёт сюда, если строка 2 не ответит"], ensure_ascii=False),
     "Машина молчит, а модель в группе: запрос ждёт в её очереди; числа секунд нет"),
    ("groups_nobody_read", "", '''(async () => [await says({}, null, {}, { said: { answer: null, error: "HTTP 502" } }), await says({}, null, {}, { said: null })])()''',
     json.dumps([["остановлена, но следующий запрос возьмёт она", "остановлена: встанет ли сама, не известно"]] * 2, ensure_ascii=False), "Группы не прочитаны: встанет ли остановленная — не известно, но следующего назвал сервер"),
    ("groups_nobody_read_and_the_pool_passes", "", '''says({}, null, {}, { said: null, next: [TAKES(2, { r1: "stopped" })] })''', json.dumps(["остановлена: пул её пропускает"], ensure_ascii=False),
     "Группы не прочитаны, а сервер строку пропускает: причина — остановлена"),
    ("rows_that_are_gone_or_switched_off", "",
     '''(async () => { const w = page({ machines: [machine({ a: { word: "running", mem: { 1: 9 } } })], groups: [], accounts: [ACCOUNT("key", "Key")],
          pools: [["pool", "ghost", "@nobody/sol", OFF("a"), OFF("@key/luna"), "a", "@key/luna"]], next: [NOBODY({ r1: "output_missing", r2: "credential_missing", r3: "disabled", r4: "disabled", r5: "closed", r6: "closed" })] });
        return (await rows(w)).map((r) => [r[1], r[2], r[3]]); })()''',
     json.dumps([["gone", "— такой модели нет", "такой модели нет: пул её пропускает"], ["gone", "sol аккаунта больше нет", "аккаунт удалили: пул её пропускает"],
                 ["disabled", "a GPU 1", "исключена: пул её пропускает"], ["disabled", "luna Key", "исключена: пул её пропускает"],
                 ["live", "a GPU 1", "сейчас не берёт запросы: пул её пропускает"], ["closed", "luna Key", "сейчас не берёт запросы: пул её пропускает"]], ensure_ascii=False),
     "Удалённая и исключённая строка: причина и «пул её пропускает»; незнакомое слово — так прокси прежней версии зовёт модель, закрытую по расписанию (#766), — «сейчас не берёт запросы»"),

    # ── a pool: the rows of an account
    ("an_account_s_row", "", '''plan("ready")''', json.dumps(["возьмёт следующий запрос", "возьмёт запрос, если строка 2 не ответит"], ensure_ascii=False), "Строка аккаунта: возьмёт — или возьмёт, если другая не ответит"),
    ("an_account_s_levels", "",
     '''(async () => { const levels = { max: 90, default: { stopAt: { 604800: 5 }, switchAt: { 604800: 10, 18000: 30 } } }, w = page({ accounts: [ACCOUNT("plan", "Plan")], pools: [["pool", "", "@plan/sol"]], next: [TAKES(2)] });
        w.top.modelLevels = levels; return [await plan("ready", {}, undefined, { levels }), await plan("ready", {}, [TAKES(1)], { levels: { max: 90, default: { stopAt: {}, switchAt: {} } } }), await phrases(w)]; })()''',
     json.dumps([["возьмёт следующий запрос · дальше, когда останется 30% (5 ч) · 10% (7 д.)", "возьмёт запрос, если строка 2 не ответит"], ["возьмёт следующий запрос"], ["без каната: пул её пропускает", "возьмёт следующий запрос"]], ensure_ascii=False),
     "«Дальше, когда останется …» — у строки, что возьмёт запрос; нет уровней или нет следующей строки — слов нет"),
    ("a_key_has_no_levels", "", '''plan("ready", { subscription: false, accountType: "openrouter" }, [TAKES(1)], { levels: { max: 90, default: { stopAt: { 604800: 5 }, switchAt: { 604800: 10 } } } })''',
     json.dumps(["возьмёт следующий запрос"], ensure_ascii=False), "Аккаунт с ключом: уровней переключения у него нет, и слов о них тоже"),
    ("an_account_at_its_switch_level", "", '''plan("switch")''', json.dumps(["лимита осталось мало, но другие строки не могут: возьмёт запрос", "лимита осталось мало: возьмёт запрос, если другие строки не могут"], ensure_ascii=False),
     "Подписка на уровне переключения"),
    # Issue #772: nobody could connect to its provider a moment ago; #787: its provider failed a moment ago. The pool asks the row last, and does not pass it over for good.
    *(("an_account_whose_provider_" + name, "", '''(async () => [(await plan("%s", {}, [TAKES(2, { r1: "%s" })]))[0], (await plan("%s", { subscription: false, accountType: "openrouter" }, [TAKES(1, { r1: "%s" })]))[0]])()''' % ((word,) * 4),
       json.dumps(["возьмёт запрос, если строка 2 не ответит", "возьмёт следующий запрос"], ensure_ascii=False),
       said + ": запрос дойдёт до его строки, если другие не ответят; другой строки нет — она и возьмёт")
      for name, word, said in (("took_no_connection", "unreached", "Провайдер не принял соединение"), ("failed", "failing", "Провайдер только что ответил ошибкой"))),
    ("an_account_the_pool_passes_over", "",
     '''(async () => { const out = {}; for (const reason of ["reserve", "quota", "payment", "auth_rejected", "model_unavailable", "format_unsupported", "usage_unknown", "something_new"]) out[reason] = (await plan(reason, {}, [TAKES(2, { r1: reason })]))[0];
        out.login = (await plan("credential_missing", { hasCredential: false }, [TAKES(2, { r1: "credential_missing" })]))[0];
        out.key = (await plan("credential_missing", { hasCredential: false, subscription: false, accountType: "openrouter" }, [TAKES(2, { r1: "credential_missing" })]))[0];
        out.unread = (await plan("credential_missing", { hasCredential: false, credentialUnread: true }, [TAKES(2, { r1: "credential_missing" })]))[0]; return out; })()''',
     json.dumps({"reserve": "порог остановки достигнут: пул её пропускает", "quota": "лимит исчерпан: пул её пропускает", "payment": "провайдер ждёт оплату: пул её пропускает", "auth_rejected": "вход отклонён: пул её пропускает",
                 "model_unavailable": "модели нет в списке провайдера: пул её пропускает", "format_unsupported": "принимает только чат: пул её пропускает", "usage_unknown": "лимиты не прочитаны: пул её пропускает",
                 "something_new": "сейчас не берёт запросы: пул её пропускает", "login": "в подписку не вошли: пул её пропускает", "key": "ключа пока нет: пул её пропускает", "unread": "Караван не прочёл ключи: пул её пропускает"}, ensure_ascii=False),
     "Отказ подписки: причина словами и «пул её пропускает»; о слове, которого страница не знает, — «сейчас не берёт запросы»; файл ключей не прочитан (#769) — о нём и сказано, а не «не вошли»"),
    ("an_account_whose_limits_nobody_read", "", '''(async () => (await rows(page({ accounts: [ACCOUNT("plan", "Plan"), ACCOUNT("key", "Key")], pools: [["pool", "@key/luna", "@plan/sol", "@key/luna"]],
          next: [UNKNOWN("limit_unread", { stepId: "r2", reasons: { r1: "quota", r2: "unread", r3: "ready" } })] }))).map((r) => [r[0], r[3]]))()''',
     json.dumps([["1", "лимит исчерпан: пул её пропускает"], ["2", "лимиты не прочитаны: возьмёт ли запрос, не известно"], ["3", "возьмёт запрос, если строка 2 не ответит"]], ensure_ascii=False),
     "Лимиты следующей строки не прочитаны: не известно, возьмёт ли она запрос; остальные ждут её"),

    # ── a pool: nobody can say who is next
    ("the_proxy_is_silent", "", '''(async () => { const w = OWNER({ next: POOLS.map(() => UNKNOWN("proxy_silent")) }); return [await phrases(w, "p2"), await phrases(w, "p0")]; })()''',
     json.dumps([["прокси молчит: ответит ли, не известно"] * 4, ["без каната: пул её пропускает", "без каната: пул её пропускает", "прокси молчит: ответит ли, не известно"]], ensure_ascii=False),
     "Прокси молчит: ответит ли строка — не известно; о строке без каната известно и без него"),
    ("the_answer_has_not_come", "", '''(async () => { const w = OWNER({ next: [] }); return [await rows(w, "p3"), (await phrases(w, "p2"))[3]]; })()''',
     json.dumps([[["1", "held", "south GPU 1", "заглушена: возьмёт ли запрос, пока не известно"], ["2", "live", "north GPU 1", "живая: возьмёт ли запрос, пока не известно"], ["3", "off", "old-01 sabre", "выключена: пул её пропускает"]],
                 "возьмёт ли запрос, пока не известно"], ensure_ascii=False),
     "Сервер ещё не сказал, кто следующий: так и сказано; о выключенной известно и без него"),
    ("nobody_answers", "", '''(async () => { const w = OWNER({ machines: [machine({ ...MODELS(), north: {} })], groups: [SMALL(), BIG({ on: false }, { south: { mark: "off" }, north: { mark: "off", card: null }, east: { mark: "off" } })],
          next: [TAKES(3), NOBODY(), TAKES(4), NOBODY({ r1: "stopped", r2: "stopped", r3: "stopped" }), TAKES(1), NOBODY()] }); return [await phrases(w, "p3"), all(dock(w), "pb-dock-step").some((el) => el.classes.includes("next"))]; })()''',
     json.dumps([["группа выключена: пул её пропускает", "группа выключена: пул её пропускает", "выключена: пул её пропускает"], False], ensure_ascii=False), "Отвечать некому: у каждой строки причина, выделенной нет"),
    ("the_answer_moves_on", "", '''(async () => { const w = await pick(OWNER(), "pool:p3"), first = all(dock(w), "pb-dock-step")[0];
        w.beat([TAKES(3), NOBODY(), TAKES(1), TAKES(2, { r1: "turned_away" }), TAKES(1), TAKES(2)]); return [all(dock(w), "pb-dock-step").map(row).map((r) => [r[0], r[3]]), all(dock(w), "pb-dock-step")[0] === first]; })()''',
     json.dumps([[["1", "сейчас не берёт запросы: пул её пропускает"], ["▶2", "живая: возьмёт следующий запрос сразу"], ["3", "выключена: пул её пропускает"]], True], ensure_ascii=False),
     "Сервер назвал другую строку: фразы сменились на месте, с тактом страницы"),

    # ── a pool: what stands beside the rows
    ("beside_the_rows", "",
     '''(async () => { const w = OWNER(); w.top.poolsRuntime.events = [{ poolId: "p3", from: "r1", to: "r2", at: NOW - 60 }]; w.draw(); const side = async (id) => { await pick(w, "pool:" + id); return all(one(w, "pb-dock-side"), "pb-add-row").length + " " + ["pb-settings", "pb-history-toggle"].map((hook) => text(all(dock(w), hook)[0])).join(" · "); };
        const p3 = await side("p3"), p2 = await side("p2"), said = text(dock(w)); w.board.history.add("p3"); w.board.settings.add("p3"); await pick(w, "pool:p3");
        return [p3, p2, /дальше|когда откажет|занята или молчит/.test(said), all(dock(w), "pb-history").map(text), all(dock(w), "pb-settings-panel").length, text(all(one(w, "pb-dock-side"), "pb-add-row")[0])]; })()''',
     json.dumps(["1 Настройки пула · История переключений", "1 Настройки пула · ", False, ["10:03:00 south → north"], 1, "строка — потяните к модели"], ensure_ascii=False),
     "Справа от строк — новая строка, настройки и история, как прежде; «дальше, когда сборка занята или молчит» нет"),
    ("a_pool_with_no_rows", "", '''(async () => { const w = page({ pools: [["empty"]], next: [NOBODY()] }); await pick(w, "pool:p0"); return [all(dock(w), "pb-dock-step").length, all(dock(w), "pb-add-row").length, all(dock(w), "pb-settings").length]; })()''',
     "[0, 0, 1]", "У пула без строк «＋ строка» стоит на его карточке, в панели — настройки"),
    ("a_row_s_name_moves_and_its_mark_is_silent", "",
     '''(async () => { const w = await pick(OWNER(), "pool:p3"), el = all(dock(w), "pb-dock-step")[0], name = el.hit(PathLine.LINE), say = all(el, "pb-dock-say")[0];
        return [text(name), name.closest(PathLine.NODE) === el, el.hit(".pb-mark").getAttribute("aria-hidden"), say.getAttribute("dir"), el.hit(".pb-gpu").getAttribute("data-gpu"), all(dock(w), "pb-dock-pool")[0].getAttribute("data-pb-pool")]; })()''',
     '["south", true, "true", "auto", "1", "p3"]', "Имя строки — одна строка, которая едет под мышью; значок при фразе молчит для чтеца"),

    # ── a model: the phrase and the facts
    ("a_live_model", "", '''(async () => { const w = await pick(OWNER(), "model:out:mm:north"); return [...told(w), facts(w)]; })()''',
     json.dumps(["live", "Живая: отвечает сразу", {"Карта": "GPU 1 · RTX 5090", "Занимает": "22,4 из 31,8 ГиБ", "Уступит карту": "после 10 с тишины, не раньше 1 мин на карте"}], ensure_ascii=False),
     "Живая модель группы: сколько держит и когда уступит карту"),
    ("a_parked_model", "", '''(async () => { const w = await pick(OWNER(), "model:out:mm:south"); return [...told(w), facts(w)]; })()''',
     json.dumps(["held", "Заглушена: встанет сама, когда придёт запрос", {"Карта": "GPU 1 · RTX 5090", "Займёт": "30,9 из 31,8 ГиБ", "Загрузка": "≈25 с", "Сейчас на карте": "north"}], ensure_ascii=False),
     "Заглушённая: сколько займёт, сколько грузится и кто на карте сейчас"),
    ("nobody_waits_for_the_card", "",
     '''(async () => { const up = [{ word: "running", mem: { 1: 22976 } }, { mark: "open", card: 1 }], yields = async (...how) => (await tell(...up, ...how)).at(-1)["Уступит карту"];
        const other = (over) => ({ models: { b: {} }, cells: [cell("b", over)] });
        return [await yields(), await yields({}, other({})), await yields({}, other({ cardFit: FIT(0) })), await yields({}, { models: { b: { word: "running", mem: { 1: 5000 } } }, cells: [cell("b", { mark: "open", card: 1 })] }),
          await yields({}, other({ cardFit: null })), await yields({}, other({ cardFit: { ...FIT(), pair: [0, 1] } })), await yields({ waitSeconds: 0, sliceMinutes: 5 }, other({})), await yields({ waitSeconds: 120 }, other({})), await yields({ on: false }, other({}))]; })()''',
     json.dumps(["никто не ждёт места", "после 10 с тишины, не раньше 1 мин на карте", "никто не ждёт места", "никто не ждёт места"] + ["после 10 с тишины, не раньше 1 мин на карте"] * 2 + ["как только замолчит, не раньше 5 мин на карте", "после 2 мин тишины, не раньше 1 мин на карте", None], ensure_ascii=False),
     "Уступит карту: числа — из настроек группы; ждать некому, другая сама живая или ей эта карта не подходит — «никто не ждёт места»; какие карты ей подходят, не сказано — может ждать и эту"),
    ("a_live_model_of_no_group", "", '''(async () => [await tell({ word: "running", mem: { 0: 2336 } }, null), await tell({ word: "running" }, null)])()''',
     json.dumps([["live", "Живая: запустили вручную, сама не уйдёт", {"Карта": "GPU 0 · RTX 3090", "Занимает": "2,3 из 24,0 ГиБ"}], ["live", "Живая: запустили вручную, сама не уйдёт", {"Группа": "не в группе"}]], ensure_ascii=False),
     "Живая вне группы: запустили вручную; не на видеокарте — карты нет"),
    ("a_card_of_unknown_size", "", '''(async () => (await tell({ word: "running", mem: { 1: 22976 } }, null, {}, { node: { gpus: [{ index: 1, name: "NVIDIA GeForce RTX 5090" }] } })).at(-1)["Занимает"])()''',
     '"22,4 ГиБ"', "Сколько памяти у карты, машина не сказала: стоит одно число, без «из 0»"),
    ("names_are_words_and_not_markup", "",
     '''(async () => { const w = page({ machines: [machine({ a: {}, "b<i>": { word: "running", mem: { 1: 9 } } }, { gpus: [{ ...GPUS[1], name: "NVIDIA RTX <b>5090</b>" }] })], groups: [group("g1", [1], [cell("a", { lastRun: RUN(1, 31666, 24.8) }), cell("b<i>", { mark: "open", card: 1 })])], pools: [["<b>x</b>", "a"]], next: [TAKES(1)] });
        await model(w); const near = one(w, "pb-dock-cell").querySelector("bdi"), said = [facts(w)["Карта"].includes("<b>5090</b>"), text(near), near.getAttribute("dir")]; await pick(w, "pool:p0"); return [...said, text(dock(w).hit(".pb-dock-name"))]; })()''',
     '[true, "b<i>", "ltr", "<b>x</b>"]', "Имена карты, пула и модели — слова, а не разметка; имя модели читается слева направо и в арабской строке"),
    ("a_live_model_when_somebody_is_silent", "",
     '''(async () => { const up = { word: "running", mem: { 1: 22976 } }, open = { mark: "open", card: 1 }, mute = { next: [UNKNOWN("proxy_silent")] }, quiet = group("g1", [1], []).switch;
        const w = alone(up, open, { switch: { ...quiet, state: "no-proxy" } }); await model(w); if (!queue(w).startsWith("Прокси молчит")) return queue(w);
        return [await tell(up, open, {}, mute), await model(w).then(async () => [...told(w), facts(w)]), await tell(up, null, {}, { said: { answer: null, error: "HTTP 502" } }), await tell({ word: "running" }, null, {}, { said: null })].map((said) => said.slice(1, -1)); })()''',
     json.dumps([["Живая: стоит на карте"], ["Живая: стоит на карте"], ["Живая: стоит на карте"], ["Живая"]], ensure_ascii=False), "Прокси молчит (для всей страницы или для ответа групп) или группы не прочитаны: известно одно — модель стоит на карте"),
    ("a_parked_model_nobody_measured", "",
     '''(async () => [await tell({}, { lastRun: { state: "unmeasured" } }), await tell({}, { lastRun: RUN(1, 26966, 16.6, { state: "stale" }) })])()''',
     json.dumps([["held", f"Заглушена: встанет сама, когда придёт запрос. Размер не измеряли: {FREED}", {"Карта": "GPU 1 · RTX 5090", "Займёт": "не измеряли", "Загрузка": "не измеряли", "Сейчас на карте": "никого"}],
                 ["held", f"Заглушена: встанет сама, когда придёт запрос. Размер с новыми настройками не измеряли: {FREED}",
                  {"Карта": "GPU 1 · RTX 5090", "Займёт": "26,3 из 31,8 ГиБ до изменений", "Загрузка": "≈17 с до изменений", "Сейчас на карте": "никого"}]], ensure_ascii=False),
     "Ни разу не запускали или настройки поменяли: Караван сначала освободит карту; «до изменений» — у памяти и у загрузки"),
    ("a_model_whose_request_waits", "",
     '''(async () => { const w = alone({}, { queue: { waiting: 1, waitingSince: NOW - 9, running: 0 }, waits: { reason: "no-room", card: 1 } }); return [(await model(w)).slice(0, 2), queue(w)]; })()''',
     json.dumps([["ask", "Заглушена: запрос уже ждёт, встанет сама"], "Никто не ждёт ждёт: на GPU 1 не осталось места"], ensure_ascii=False), "Запрос уже ждёт: сказано во фразе, причина — в очереди"),
    ("a_model_too_large_at_work_beside_the_other", "",
     '''(async () => { const waits = { reason: "at-work", card: 1, lacks: [{ of: "card", needMiB: 16882, leftMiB: 16706 }], beside: ["c-b"] };
        const w = ONE({ a: {}, b: { word: "running", mem: { 1: 12686 } } }, [cell("a", { waits, lastRun: RUN(1, 16152, 24.8), queue: { waiting: 1, waitingSince: NOW - 9, running: 0 } }), cell("b", { mark: "open", card: 1 })]); return [(await model(w)).slice(0, 2), queue(w)]; })()''',
     json.dumps([["ask", "Заглушена: запрос уже ждёт, встанет сама"], "Никто не ждёт ждёт своей очереди: в работе ей нужно 16,5 ГиБ на GPU 1, рядом с b останется 16,3"], ensure_ascii=False),
     "#761: рядом с соседкой она поместилась бы только на старте. Причина в очереди — своя: «ждёт своей очереди», числа контроллера и имя соседки"),
    ("a_model_whose_card_is_held", "",
     '''(async () => { const out = [], b = { word: "running", mem: { 1: 9000 } }, held = { goes: { card: null, reason: "held" } };
        for (const [stopping, waits] of [[false, null], [true, null], [false, "held"], [true, "held"]]) { const w = alone({}, { ...held, waits: waits && { reason: "held", heldBy: OUTSIDER(stopping).heldBy } }, OUTSIDER(stopping), { models: { b } });
          await model(w); out.push([told(w)[1], facts(w)["Сейчас на карте"], queue(w)]); } return out; })()''',
     json.dumps([["Заглушена: карту держит сборка вне группы", "b", "Никто не ждёт"], ["Заглушена: карту держит сборка вне группы", "b", "Никто не ждёт"],
                 ["Заглушена: карту держит сборка вне группы", "b", "Никто не ждёт ждёт карты: GPU 1 — b — сборка вне группы, Караван её не трогает"],
                 ["Заглушена: запрос уже ждёт, встанет сама", "b", "Никто не ждёт ждёт карты: GPU 1 — b — сборка вне группы, Караван остановит её сам"]], ensure_ascii=False),
     "Карту держит сборка вне группы; караван останавливает её сам — запрос дождётся, и очередь говорит об этом новыми словами"),
    ("a_card_held_by_nobody_named", "", '''(async () => { const w = alone({}, { waits: { reason: "held", heldBy: [] } }); await model(w); return queue(w).includes("остановит её сам"); })()''', "false",
     "Кто держит карту, сервер не назвал: что Караван его остановит, страница не обещает"),
    ("a_card_held_by_two", "",
     '''(async () => { const two = (first, second) => ({ heldBy: [{ cellId: "c-b", name: "b", cards: [0], barred: "x", stopping: first }, { cellId: "c-d", name: "d", cards: [1], barred: "x", stopping: second }] });
        const w = (over, takes) => ONE({ a: {} }, [cell("a", { lastRun: RUN(1, 31666, 24.8), cardFit: FIT(...takes), goes: { card: null, reason: "held" }, waits: { reason: "held", heldBy: over.heldBy } })], { cards: [0, 1], ...over }); const out = [];
        for (const how of [[two(true, false), [1]], [two(true, false), [0, 1]], [two(true, true), [1]]]) { const page = w(...how); await model(page); out.push([told(page)[1], queue(page).includes("остановит её сам")]); } return out; })()''',
     json.dumps([["Заглушена: карту держит сборка вне группы", False], ["Заглушена: запрос уже ждёт, встанет сама", False], ["Заглушена: запрос уже ждёт, встанет сама", True]], ensure_ascii=False),
     "Чужих две: «встанет сама» — когда караван останавливает ту, что держит подходящую карту; слова «остановит сам» — когда останавливает всех"),
    ("who_has_to_leave_the_card", "",
     '''(async () => { const one = (cards, stopping, i) => ({ cellId: "c-x" + i, name: "x" + i, cards, barred: "x", stopping }), out = [];
        for (const [fit, ...list] of [[FIT(1), [[1], true], [[1], false]], [FIT(1), [[1], true], [null, false]], [{ ...FIT(), pair: [0, 1] }, [[0], false]], [{ ...FIT(), pair: [0, 1] }, [[0], true]]]) { const heldBy = list.map(([cards, stopping], i) => one(cards, stopping, i));
          const w = ONE({ a: {} }, [cell("a", { lastRun: { ...RUN(1, 0, 24.8), vramMiB: [0, 1].map((card) => ({ card, mib: 20000 })) }, cardFit: fit, goes: { card: null, reason: "held" }, waits: { reason: "held", heldBy } })], { cards: [0, 1], heldBy }); await model(w); out.push(told(w)[1]); } return out; })()''',
     json.dumps(["Заглушена: карту держит сборка вне группы"] * 3 + ["Заглушена: запрос уже ждёт, встанет сама"], ensure_ascii=False),
     "Встанет сама — только когда Караван снимет всех, кто на её карте: одну из двух, чужую без названной карты и соседнюю карту модели на две карты он не освобождает"),
    ("a_model_on_its_way", "",
     '''(async () => [await tell({ word: "starting", mem: { 1: 9000 } }, { mark: "open", card: 1, waits: { reason: "starting", card: 1, since: NOW - 5, expectSeconds: 24.8 } }), await tell({ word: "starting", mem: { 1: 9000 } }, null),
          await tell({ word: "running", mem: { 1: 31000 } }, { waits: { reason: "leaving", card: 1, next: "c-b" } }), await tell({ word: "running", mem: { 1: 31000 } }, { mark: "off", card: 1 }, { on: false })])()''',
     json.dumps([["up", "Встаёт на карту: запрос дождётся её", {"Карта": "GPU 1 · RTX 5090", "Займёт": "30,9 из 31,8 ГиБ", "Сейчас на карте": "никого"}],
                 ["up", "Встаёт на карту", {"Карта": "GPU 1 · RTX 5090", "Займёт": "8,8 из 31,8 ГиБ", "Сейчас на карте": "никого"}],
                 ["down", "Уступает карту и станет заглушённой", {"Карта": "GPU 1 · RTX 5090", "Занимает": "30,3 из 31,8 ГиБ"}],
                 ["ending", "Доводит ответы: группа выключена, сама не встанет", {"Карта": "GPU 1 · RTX 5090", "Занимает": "30,3 из 31,8 ГиБ"}]], ensure_ascii=False),
     "Встаёт (вне группы — без обещания дождаться), уступает карту, доводит ответы в выключенной группе"),
    ("a_foreign_model", "",
     '''(async () => { const out = []; for (const stopping of [true, false]) { const w = ONE({ b: { word: "running", mem: { 1: 9000 } }, a: {} }, [cell("a")], OUTSIDER(stopping)); await model(w, "b"); out.push([...told(w), facts(w)]); } return out; })()''',
     json.dumps([["bar", f"Не принимает запросы: стоит на карте включённой группы, в которой её нет. {last}", {"Карта": "GPU 1 · RTX 5090", "Занимает": "8,8 из 31,8 ГиБ"}] for last in ("Караван остановит её сам", "Караван её не трогает")], ensure_ascii=False),
     "Чужая на карте включённой группы: не принимает запросы, и что с ней сделает Караван"),
    ("a_model_that_does_not_start", "",
     '''(async () => { const failed = (over, more = {}) => ({ mark: "failed", waits: { reason: "failed", error: "out of memory", ...over }, ...more }), w = alone({}, failed({ retryAt: NOW + 24 })), said = await model(w);
        return [said, queue(w), (await tell({}, failed({}))).slice(0, 3), (await tell({}, failed({ retryAt: NOW - 1 }, { mark: "held" }))).slice(0, 3), (await tell({}, failed({}, { place: { card: 1, leaves: [], at: null, why: "failed", alone: false } }))).slice(0, 2)]; })()''',
     json.dumps([["bad", "Не встаёт. Ещё 24 с пулы её пропускают, потом новый запрос попробует снова", "не стартует: out of memory", {"Карта": "GPU 1 · RTX 5090", "Займёт": "30,9 из 31,8 ГиБ", "Сейчас на карте": "никого"}], "Никто не ждёт",
                 ["bad", "Не встаёт: пулы её пропускают, потом новый запрос попробует снова", "не стартует: out of memory"], ["again", "Не встаёт: новый запрос попробует запустить её снова", "не стартует: out of memory"],
                 ["dead", "Не встаёт: сама не запустится, пулы её пропускают"]], ensure_ascii=False),
     "Не встаёт: сколько ещё ждать — по часам сервера; причина под фразой, один раз; загрузку не обещаем"),
    ("a_model_that_never_starts", "",
     '''(async () => { const no = (refused) => ({ cardFit: { by: "lastRun", needMiB: 33500, takes: [], refused, words: "a needs 32.7 GiB of a card, and no card of the group takes it" } }), fell = { word: "failed", crash: { count: 3, gaveUp: true, tail: "ggml: cudaErrorOutOfMemory" }, error: "failed to allocate buffer" };
        const why = async (refused) => (await tell({}, no(refused))).slice(0, 3).map((words) => words.replace(/\\d+([.,]\\d+)?/g, "#"));
        return [await why([{ card: 1, reason: "small", totalMiB: 32607 }]), await why([]), (await tell(fell, null)).slice(0, 2), (await tell(fell, null))[2] === I.t("onDemandWhyFailed", { why: I.t("llamaErrOOM") }), (await tell({ word: "failed" }, {}))[2] === I.t("onDemandWhyFailed", { why: I.t("llamaErrUnknown") })]; })()''',
     json.dumps([["dead", "Не встаёт: сама не запустится, пулы её пропускают", "Модель не помещается на карту: на GPU # # ГиБ, а ей нужно # ГиБ."],
                 ["dead", "Не встаёт: сама не запустится, пулы её пропускают", "Ни одна карта группы не берёт эту модель: a needs # GiB of a card, and no card of the group takes it."],
                 ["dead", "Не встаёт: сама не запустится, пулы её пропускают"], True, True], ensure_ascii=False),
     "Сама не запустится: ни одна карта не вмещает — словами страницы машины, карта за картой (слова сервера только там, где он не назвал ни одной); упала вне группы — тоже её словами"),
    ("the_one_that_fell_of_two", "",
     '''(async () => { const fell = { phase: "error", crash: { count: 4, gaveUp: true, reason: "CUDA error: out of memory" }, error: "crashed 4 times in 10 minutes — not restarting it: CUDA error: out of memory" }, off = { phase: "stopped" };
        const why = async (cells) => (await tell({ word: "failed", cells }, null))[2]; return [await why({ "c-1": off, "c-2": fell }), await why({ "c-1": fell, "c-2": off })]; })()''',
     json.dumps(["не стартует: Недостаточно VRAM"] * 2, ensure_ascii=False),
     "У модели две сборки, одна выключена, другая не встаёт (#772): причина — той, что упала, где бы она ни стояла в списке"),
    ("a_live_model_whose_requests_the_group_holds", "",
     '''(async () => { const w = alone({ word: "running", mem: { 0: 9000 } }, { card: 0, goes: { card: 0, reason: "on" }, queue: { waiting: 1, waitingSince: NOW - 3, running: 1, lastDoneAt: null } }); return (await model(w)).slice(0, 2); })()''',
     json.dumps(["down", "Уступает карту и станет заглушённой"], ensure_ascii=False),
     "Модель отвечала на другой карте, и её взяли в группу (#772): новый запрос ждёт, и «отвечает сразу» о ней не пишем"),
    ("a_model_its_machine_leaves_down", "",
     '''(async () => { const refused = { error: "the on-demand group g1 has no place for a now", key: "onDemandStartAfterFall", params: { cell: "a", group: "g1" } }, fell = { word: "failed", crash: { count: 1, gaveUp: true, reason: "exited (code 1)", refused }, error: "exited (code 1) \u2014 not restarting it: the on-demand group g1 has no place for a now" };
        const said = await tell(fell, {}); return [said.slice(0, 2), said[2] === I.t("onDemandWhyFailed", { why: I.t("llamaErrUnknown") }), await says(fell, {})]; })()''',
     json.dumps([["again", "Не встаёт: новый запрос попробует запустить её снова"], True, ["не встаёт: следующий запрос попробует запустить её снова", "не встаёт: запрос дойдёт сюда, если строка 2 не ответит"]], ensure_ascii=False),
     "Упала, и машина её сама не поднимает: в группе для неё нет места (#755). Её поднимет запрос; причина — от чего она упала, без слов машины о группе"),
    ("a_model_whose_fall_and_next_start_have_two_reasons", "",
     '''(async () => { const died = "illegal instruction", why = "no such file or directory", say = (crash, error) => tell({ word: "failed", crash: { count: 1, gaveUp: true, reason: died, ...crash }, error }, {});
        const said = [await say({ startFailed: why }, `${died} \u2014 not restarting it, its last start failed: ${why}`), await say({ refused: { error: why } }, `${died} \u2014 not restarting it: ${why}`), await say({}, why)];
        return said.map((words) => ["llamaErrGeneric", "llamaErrNotFound"].find((key) => words[2] === I.t("onDemandWhyFailed", { why: I.t(key) }))); })()''',
     '["llamaErrGeneric", "llamaErrGeneric", "llamaErrNotFound"]',
     "issue #772: упала от одного, а следующий её пуск не создал процесса из-за другого — причина по-прежнему та, от которой она упала; так же с отказом группы (#755). "
     "negative: машина назвала одну причину — её и говорим"),
    ("a_fallen_model_whose_groups_nobody_read", "",
     '''(async () => { const fell = { word: "failed", crash: { count: 3, gaveUp: true, tail: "ggml: cudaErrorOutOfMemory" }, error: "failed to allocate buffer" }, said = await tell(fell, null, {}, { said: null });
        return [said.slice(0, 2), said[2] === I.t("onDemandWhyFailed", { why: I.t("llamaErrOOM") }), said[3], await says(fell, null, {}, { said: null, next: [TAKES(1), TAKES(2), TAKES(2, { r1: "unavailable" }), UNKNOWN("not_counted")] })]; })()''',
     json.dumps([["unsure", "Не встаёт: встанет ли сама, не известно: группы не прочитаны"], True, {"Группа": "не известно"},
                 ["не встаёт: следующий запрос попробует запустить её снова", "не встаёт: запрос дойдёт сюда, если строка 2 не ответит", "не встаёт: пул её пропускает", "не встаёт: возьмёт ли запрос, пока не известно"]], ensure_ascii=False),
     "Упала, а группы ещё не прочитаны: что она сама не запустится, никто не обещает; кого берёт запрос, говорит контроллер"),
    ("the_reason_s_look", "",
     '''(async () => { const look = async (...how) => { const w = alone(...how); await model(w); const el = one(w, "pb-dock-why"); return [...el.classes.slice(1), el.getAttribute("dir")]; };
        const fell = { word: "failed", crash: { count: 3, gaveUp: true, tail: "error: quantized V cache requires flash_attn" } };
        return [await look({ word: "failed" }, {}), await look({}, null, {}, { said: null }), (await tell(fell, null))[2] === I.t("onDemandWhyFailed", { why: I.t("llamaErrKvCache") })]; })()''',
     '[["bad", "auto"], ["warn", "auto"], true]', "Причина сбоя — красным, «не известно» — жёлтым; причина стоит только в последних строках журнала — прочитана оттуда"),
    ("a_model_that_is_off", "",
     '''(async () => [await tell({}, null), await tell({}, { mark: "off" }, { on: false }), await tell({}, null, {}, { said: null }), await tell({}, null, {}, { said: { answer: { groups: [{ id: "g9", unreadable: "no hostId" }] } } })])()''',
     json.dumps([["off", "Выключена: сама не встанет, пулы её пропускают", {"Группа": "не в группе"}], ["goff", "Группа выключена: сама не встанет, запросы получают отказ", {"Карта": "GPU 1 · RTX 5090", "Займёт": "30,9 из 31,8 ГиБ"}],
                 ["idle", "Остановлена. Встанет ли сама — не известно", "Читаю группы…", {"Группа": "не известно"}], ["idle", "Остановлена. Встанет ли сама — не известно", "Запись группы не читается: no hostId", {"Группа": "не известно"}]], ensure_ascii=False),
     "Выключена, группа выключена, группы не прочитаны: что будет с запросом и почему этого не знаем"),
    ("a_model_of_a_silent_machine", "",
     '''(async () => { const silent = { node: { online: false } }; return [await tell({ word: "running", mem: { 1: 9000 } }, null, {}, silent), await tell({}, {}, {}, silent), await tell({ word: "unknown" }, null)]; })()''',
     json.dumps([["lost", "Не известно: машина не отвечает", {"Карта": "GPU 1 · RTX 5090"}], ["lost", "Не известно: машина не отвечает", {"Карта": "GPU 1 · RTX 5090"}], ["untold", "Не известно: машина не говорит, что с моделью", {"Группа": "не в группе"}]], ensure_ascii=False),
     "Машина молчит: чисел памяти нет; машина не говорит о модели — сказано иначе"),
    ("a_group_s_model_of_a_silent_machine", "",
     '''(async () => { const said = { mark: "silent", goes: { card: null, reason: "silent" }, waits: { reason: "silent", machine: "sabre", since: NOW - 400 } };
        const out = []; for (const w of [alone({}, said, {}, { node: { online: false } }), alone({ word: "running", mem: { 1: 9000 } }, said)]) out.push([...(await model(w)).slice(0, 3), queue(w)]);
        return out; })()''',
     json.dumps([["lost", "Не известно: машина не отвечает", "машина sabre молчит с 09:57: запросы к её моделям сразу получают отказ", "Никто не ждёт"]] * 2, ensure_ascii=False),
     "Модель группы на молчащей машине (#761): названа машина, с какого часа она молчит и что запрос получает отказ, а не ждёт. Сказано один раз: под очередью фразы нет"),
    ("a_model_of_two_cards", "",
     '''(async () => { const w = ONE({ a: {}, b: { word: "running", mem: { 1: 9000 } }, d: { word: "running", mem: { 0: 5000 } } }, [cell("a", { lastRun: { state: "measured", healthSeconds: 40, vramMiB: [{ card: 0, mib: 20000 }, { card: 1, mib: 27000 }] }, cardFit: { ...FIT(0, 1), pair: [0, 1] } }),
          cell("b", { mark: "open", card: 1 }), cell("d", { mark: "open", card: 0 })], { cards: [0, 1] }); return [await model(w), (await model(w, "b")).at(-1)["Уступит карту"]]; })()''',
     json.dumps([["held", "Заглушена: встанет сама, когда придёт запрос", {"Карты": "GPU 0 · RTX 3090, GPU 1 · RTX 5090", "Займёт": "45,9 из 55,8 ГиБ", "Загрузка": "≈40 с", "Сейчас на картах": "b, d"}], "после 10 с тишины, не раньше 1 мин на карте"], ensure_ascii=False),
     "Модель на две карты: карты и память — вместе, соседи — с обеих"),
    ("a_model_of_a_group_whose_card_nobody_knows", "", '''(async () => (await tell({}, { cardFit: null, lastRun: { state: "unmeasured" }, goes: null }, { cards: [0, 1] })).at(-1))()''',
     json.dumps({"Карта": "не известно", "Займёт": "не измеряли", "Загрузка": "не измеряли"}, ensure_ascii=False), "Группа на двух картах, и куда встанет модель, никто не сказал: так и сказано, соседей не называем"),
    ("copies_hold_together", "", '''(async () => (await tell({ word: "running", cells: { "c-1": { mem: { 1: 9000 } }, "c-2": { mem: { 1: 9000 } } } }, null)).at(-1)["Занимает"])()''', '"17,6 из 31,8 ГиБ"', "Память копий — вместе"),
    ("a_straight_row_tells_its_model", "", '''(async () => { const w = await pick(OWNER({ requests: [ask("live:mm:north", "north")], catalog: [{ id: "north", pool: "live:mm:north", output: "mm:north" }] }), "direct:live:mm:north"); return [state(w), told(w)]; })()''',
     json.dumps(["direct", ["live", "Живая: отвечает сразу"]], ensure_ascii=False), "Строка «Напрямую» рассказывает о своей модели теми же словами"),

    # ── a model: the queue below stays; a stopped one has no places to count
    ("no_places_of_a_model_that_does_not_stand", "",
     '''(async () => { const up = { word: "running", mem: { 1: 9 } }; const heads = async (...how) => { const w = alone(...how); await model(w); return queue(w); };
        return [await heads(up, { mark: "open", card: 1 }), await heads({}, {}), await heads({ word: "starting" }, { mark: "open", card: 1 }), await heads({}, null), await heads(up, { mark: "off", card: 1 }, { on: false }), await heads({}, { mark: "off" }, { on: false }), await heads(up, null, HELD("a", { barred: "none of its assemblies" }))]; })()''',
     json.dumps(["Занято 0 из ? Никто не ждёт", "Никто не ждёт", "Никто не ждёт", "Никто не ждёт", "Занято 0 из ? Никто не ждёт", "Никто не ждёт", "Никто не ждёт"], ensure_ascii=False),
     "«Занято 0 из ?» — только у модели, которая отвечает: у чужой сборки на карте группы мест для запросов нет; причина выключенной группы сказана фразой и не повторяется"),
    ("the_queue_of_a_silent_proxy", "", '''(async () => { const w = alone({}, {}, {}, { next: [UNKNOWN("proxy_silent")] }); await model(w); return [queue(w), text(dock(w).hit(".pb-queue-side")).length > 40]; })()''',
     json.dumps(["Прокси молчит: очередь не известна", True], ensure_ascii=False), "Прокси молчит: очередь не известна, а не «никто не ждёт»; настройки очереди остались"),
    ("requests_of_the_queue_stay", "",
     '''(async () => { const w = alone({ word: "running", mem: { 1: 9 } }, { mark: "open", card: 1 }, {}, { requests: [ask("p0/r1", "a"), ask("p0/r1", "a", { ...QUEUED(3000), id: "w" })] }); await model(w); return [all(dock(w), "pb-queue-slot").length, all(dock(w), "pb-queue-wait").length]; })()''',
     "[1, 1]", "Кто работает и кто ждёт — как в 2.2.38"),

    # ── «Switch the group on» from the panel
    ("switch_the_group_on", "",
     '''(async () => { const viewer = await pick(alone({}, { mark: "off" }, { on: false }, { admin: false }), "model:out:mm:a"), w = await pick(alone({}, { mark: "off" }, { on: false }), "model:out:mm:a"), button = one(w, "pb-dock-switch");
        const said = [text(button), button.getAttribute("aria-label"), all(dock(viewer), "pb-dock-switch").length, told(viewer)[1]]; await press(w, '[data-t="pb-dock-switch"]'); return [...said, w.log.calls.filter(([, body]) => body)]; })()''',
     json.dumps(["Включить группу", "Включить группу · GPU 1", 0, "Группа выключена: сама не встанет, запросы получают отказ", [["/api/on-demand/group/switch", {"groupId": "g1", "on": True}]]], ensure_ascii=False),
     "«Включить группу» стоит рядом с фразой и делает то же, что «Включить» на плитке; без прав её нет"),
    ("where_the_button_stands", "",
     '''(async () => { const up = { word: "running", mem: { 1: 9 } }, count = async (...how) => { const w = alone(...how); await model(w); return all(dock(w), "pb-dock-switch").length; };
        return [await count({}, { mark: "off" }, { on: false }), await count(up, { mark: "off", card: 1 }, { on: false }), await count(up, { mark: "open", card: 1 }), await count({}, {}), await count({}, null)]; })()''',
     "[1, 1, 0, 0, 0]", "«Включить группу» — у модели выключенной группы, и пока та доводит ответы; у остальных кнопки нет"),
    ("the_mark_beside_the_phrase", "",
     '''(async () => { const mark = async (said) => { const w = alone({ word: "starting", mem: { 1: 9 } }, said); await model(w); const el = one(w, "pb-dock-cell").hit(".pb-mark"); return [el.getAttribute("aria-hidden"), el.getAttribute("title")]; };
        return [await mark({ mark: "open", card: 1 }), await mark(null)]; })()''',
     json.dumps([["true", "встаёт на карту: запрос дождётся её"], ["true", "встаёт на карту"]], ensure_ascii=False), "Значок рядом с фразой молчит для чтеца; подсказка вне группы не обещает, что запрос дождётся"),
    ("a_refusal_is_said_in_the_panel_too", "",
     '''(async () => { const refuse = { key: "onDemandCardsHeld", params: { group: "g1", held: "GPU 1 — b" }, error: "held" }, admit = { cellId: "c-b", may: true, error: null, key: null, params: null };
        const w = await pick(alone({}, { mark: "off" }, { on: false, admits: [admit], ...OUTSIDER(false) }, { models: { b: { word: "running", mem: { 1: 9 } } }, refuse }), "model:out:mm:a");
        await press(w, '[data-t="pb-dock-switch"]'); return [told(w).slice(2), all(dock(w), "pb-dock-switch").length, dock(w).querySelectorAll("[data-od-list-press]").length, host(w).querySelectorAll('[data-od-list-press="take-and-switch"]').length]; })()''',
     json.dumps([["Карту держит сборка вне группы (GPU 1 — b)."], 0, 0, 1], ensure_ascii=False), "Отказ «Включить группу» сказан и в панели; два выхода — на плитке карты"),

    ("the_controller_does_not_answer", "",
     '''(async () => { const w = alone({}, { queue: { waiting: 1, waitingSince: NOW - 9, running: 0 }, waits: { reason: "no-room", card: 1 } }), old = one(w, "pb-dock-old"), seen = [];
        const at = (ago, since) => { w.now = NOW + ago; w.silentSince = since; w.beat(); }, look = () => seen.push([text(old), all(dock(w), "pb-dock-empty").map((el) => el.children.length)[0] ?? null, all(dock(w), "pb-dock-foot").map(text)[0] ?? null]);
        look(); at(60, NOW * 1000); look(); at(90, null); look(); await model(w); at(150, (NOW + 90) * 1000); look(); const said = told(w), whole = !!old.querySelector("p > bdi"); at(86400, (NOW + 90) * 1000); look(); at(86400, null); look();
        const inside = one(w, "pb-dock-in"); return [seen, said, whole, old.getAttribute("role"), one(w, "pb-dock-old") === old, dock(w).children[0] === old, inside.closest('[role="status"]') === null, dock(w).hasAttribute("inert")]; })()''',
     json.dumps([[["", 2, None], ["Караван не отвечает с 10:04. На странице то, что он сказал последним.", 1, None], ["", 2, None],
                  ["Караван не отвечает с 10:05. На странице то, что он сказал последним.", None, "Закреплено. Щёлкните ещё раз или нажмите Esc, чтобы отпустить."],
                  ["Караван не отвечает с 23.12, 10:05. На странице то, что он сказал последним.", None, "Закреплено. Щёлкните ещё раз или нажмите Esc, чтобы отпустить."],
                  ["", None, "Закреплено. Щёлкните ещё раз или нажмите Esc, чтобы отпустить."]],
                 ["ask", "Заглушена: запрос уже ждёт, встанет сама"], True, "status", True, True, True, False], ensure_ascii=False),
     "Караван не отвечает (#772): строка об этом стоит первой в панели, над подробностями модели, и всё в них на месте; она идёт в сторону своего языка (`bdi`); пока ничего не выбрано, она стоит вместо подсказки, "
     "ключ к значкам — под ней; замолчал не сегодня — названо и число; место строки есть всегда и не inert — экранная читалка её услышит; negative: ответил — строки нет, подсказка вернулась"),

    # ── nothing is chosen
    ("the_hint_and_the_key", "",
     '''(() => { const w = OWNER(), key = one(w, "pb-marks-key"); return [state(w), text(one(w, "pb-dock-empty").children[0]), key.children.map((el) => [el.querySelector(".pb-mark")?.getAttribute("data-look") || el.children[0].classes[0], text(el)]), key.querySelectorAll('[role="img"]').length]; })()''',
     json.dumps(["empty", "Наведите курсор на карточку или щёлкните по ней: её путь подсветится, а подробности появятся здесь.",
                 [["live", "живая"], ["held", "заглушена: встанет сама по запросу"], ["ask", "заглушена, запрос уже ждёт"], ["up", "встаёт на карту"], ["off", "выключена: сама не встанет"], ["bad", "не встаёт"], ["pb-next", "строка возьмёт следующий запрос"]], 0], ensure_ascii=False),
     "Ничего не выбрано: прежняя фраза и под ней ключ к значкам, 7 пунктов"),
    ("an_empty_page", "",
     '''(() => { const w = page({}); return [text(dock(w)), text(one(page({ accounts: [ACCOUNT("plan", "Plan")] }), "pb-marks-key")).length > 0, text(one(page({ machines: [machine({})] }), "pb-marks-key") || null), !!one(page({ machines: [machine({ a: {} })] }), "pb-marks-key")]; })()''',
     json.dumps(["Начните справа: подключите подписку или запустите сборку на машине. Потом соберите из моделей пул.", True, None, True], ensure_ascii=False),
     "Страница пустая: с чего начать, и ключа к значкам нет — значков на ней нет"),
    ("the_pointer_leaves", "",
     '''(() => { const w = OWNER(), time = clock(w), seen = [state(w)], look = () => seen.push(state(w) + (one(w, "pb-marks-key") ? " ключ" : "")); point(w, at(w, "pool:p3")); look();
        point(w, w.root.hit("[data-pb-cols]")); look(); point(w, at(w, "model:out:mm:north")); look(); time.pass(300); look(); point(w, w.root.hit("[data-pb-cols]")); look(); time.pass(299); look(); time.pass(300); look(); return seen; })()''',
     json.dumps(["empty", "pool", "pool", "model", "model", "model", "model", "empty ключ"], ensure_ascii=False),
     "Мышь ушла с карточки — через 0,3 с вернулись фраза и ключ; между двумя соседними карточками подсказка не мелькает"),
    ("one_card_after_another", "",
     '''(() => { const w = OWNER(), time = clock(w), ground = w.root.hit("[data-pb-cols]"); for (const key of ["pool:p3", "model:out:mm:north"]) { point(w, at(w, key)); point(w, ground); } return time.waits(); })()''',
     "[300]", "Мышь прошла две карточки подряд: срок считается заново от последней, прежний не гасит её раньше"),
    ("the_panel_is_let_go", "",
     '''(async () => { const w = OWNER(), time = clock(w), seen = [], look = () => seen.push([state(w), shut(w)]); await pick(w, "pool:p3"); look(); time.pass(300); look(); w.board.escape({ key: "Escape", preventDefault() {} }); look(); time.pass(300); look(); return seen; })()''',
     '''[["pool", false], ["pool", false], ["pool", true], ["empty", true]]''', "Закреплённая карточка остаётся в панели, пока её не отпустят; Esc — и подсказка вернулась"),
    ("the_pinned_card_stays", "",
     '''(async () => { const w = OWNER(), time = clock(w), look = () => [state(w), text(dock(w).hit(".pb-dock-name")), shut(w)], seen = []; await pick(w, "pool:p3");
        point(w, at(w, "model:out:mm:north")); seen.push(look()); point(w, w.root.hit("[data-pb-cols]")); time.pass(300); seen.push(look()); await pick(w, "model:out:mm:north"); seen.push(look()); await pick(w, "model:out:mm:north"); seen.push(look()); return seen; })()''',
     '''[["pool", "coder", false], ["pool", "coder", false], ["model", "north", false], ["model", "north", true]]''',
     "Закреплена карточка: мышь над другой панель не меняет, щелчок по другой закрепляет её, второй щелчок отпускает"),
    ("a_chosen_card_is_gone", "",
     '''(async () => { const w = await pick(OWNER(), "pool:p3"); w.top.pools = w.top.pools.filter((one) => one.id !== "p3"); w.draw(); return [state(w), !!one(w, "pb-marks-key")]; })()''',
     '["empty", true]', "Выбранный пул удалили: панель говорит подсказку, а не прежние слова о нём"),

    # ── the panel is written over in its place
    ("the_panel_lives", "",
     '''(async () => { const w = await pick(OWNER(), "model:out:mm:south"), kept = [dock(w), one(w, "pb-dock-id"), one(w, "pb-dock-cell"), dock(w).hit(".pb-queue-live")], before = told(w); w.requests.push(ask("p3/r1", "south", QUEUED(3000)));
        w.now += 2; const drawn = w.beat(); return [before.slice(0, 1), told(w).slice(0, 2), /Ждут: 1|Ждёт: 1/.test(queue(w)), drawn > 0, [dock(w), one(w, "pb-dock-id"), one(w, "pb-dock-cell"), dock(w).hit(".pb-queue-live")].map((el, i) => el === kept[i])]; })()''',
     json.dumps([["held"], ["ask", "Заглушена: запрос уже ждёт, встанет сама"], True, True, [True, True, True, True]], ensure_ascii=False),
     "Пришёл запрос: слова панели сменились на месте, элементы те же"),
    ("only_the_panel_changed", "",
     '''(async () => { const w = alone({}, { mark: "failed", waits: { reason: "failed", error: "x", retryAt: NOW + 24 } }); await model(w); w.now += 4; const wrote = w.beat(); return [wrote, told(w)[1]]; })()''',
     json.dumps([1, "Не встаёт. Ещё 20 с пулы её пропускают, потом новый запрос попробует снова"], ensure_ascii=False), "Сменился только отсчёт в панели: такт пишет её одну"),
    ("another_card_is_drawn_anew", "",
     '''(async () => { const w = OWNER(); w.board.settings.add("p3"); w.board.settings.add("p2"); await pick(w, "pool:p3"); const field = one(w, "pb-pool-window"); field.value = "4096"; await pick(w, "pool:p2"); return [one(w, "pb-pool-window") === field, one(w, "pb-pool-window").value]; })()''',
     '[false, ""]', "Другая карточка — другие поля: набранное в прежней к ней не переходит"),
    ("quiet_beats_write_nothing", "", '''(async () => { const w = await pick(OWNER(), "pool:p3"); return [w.beat(), w.beat(), w.log.calls.length]; })()''', "[0, 0, 0]", "Ничего не сменилось — страница ничего не пишет и ничего не спрашивает"),
    ("the_scroll_is_kept", "",
     '''(async () => { const w = await pick(OWNER(), "pool:p2"), list = dock(w).hit(".pb-dock-steps"); list.scrollTop = 40; const kept = PoolBoard.columnScrolls(w.root); w.draw(); PoolBoard.scrollColumns(w.root, kept); return [dock(w).hit(".pb-dock-steps").scrollTop, dock(w).hit(".pb-dock-steps") === list]; })()''',
     "[40, false]", "Страница нарисована заново: список панели стоит, где его прокрутили"),
    ("a_phone_s_panel_scrolls_as_one", "",
     '''(async () => { const w = await pick(OWNER(), "model:out:mm:south"), time = clock(w), scroller = () => dock(w).querySelector('[data-pb-scroll="dock-card"]'), first = scroller(); if (!first) return "nothing scrolls the card"; first.scrollTop = 40;
        const kept = PoolBoard.columnScrolls(w.root); w.draw(); PoolBoard.scrollColumns(w.root, kept); const drawn = scroller(), stood = [drawn === one(w, "pb-dock-in"), drawn.scrollTop];
        w.requests.push(ask("p3/r1", "south", QUEUED(3000))); w.now += 2; w.beat(); const same = scroller() === drawn; await pick(w, "pool:p3"); const next = scroller() === drawn;
        await pick(w, "pool:p3"); point(w, w.root.hit("[data-pb-cols]")); time.pass(300); return [...stood, same, next, state(w), !!scroller()]; })()''',
     '''[true, 40, true, false, "empty", false]''', "На телефоне подробности стоят под именем, и панель прокручивается целиком (#772): новый рисунок страницы и такт места не сбивают; negative: другая карточка начинается со своего верха, "
     "а подсказке прокрутка прежней карточки не достаётся"),

    ("the_panel_is_no_column", "",
     '''(async () => { const w = await pick(OWNER(), "pool:p3"), at = { clients: [0, 300], pools: [380, 700], models: [780, 1100], "dock-card": [0, 1100], dock: [300, 800], "dock-side": [820, 1100] }, over = (x) => w.board.columnAt(x)?.dataset.pbScroll ?? null;
        w.root.doc.placed = (el) => { const [left, right] = at[el.dataset.pbScroll] || [0, 0]; return { left, right }; }; return [150, 340, 500, 740, 900].map(over); })()''',
     '["clients", null, "pools", null, "models"]', "Канат тянут в промежутке между колонками: список панели, который стоит под ним, колонкой не считается и не едет"),

    # ── other languages, in what a language changes: the order of the words, the direction of a sentence
    ("in_english_and_in_arabic", "",
     '''(async () => { const out = []; for (const lang of ["en", "ar"]) { await I.setLang(lang); const w = OWNER(); await model(w, "south"); const [, say] = told(w); out.push([say, Object.values(facts(w)), all(dock(w), "pb-dock-say")[0].getAttribute("dir"), (await phrases(w, "p3"))[0]]); } await I.setLang("ru"); return out; })()''',
     json.dumps([["Parked: comes up by itself when a request arrives", ["GPU 1 · RTX 5090", "30.9 of 31.8 GiB", "≈25 s", "north"], "auto", "parked: the next request wakes it, loading ≈25 s"],
                 ["متوقف مؤقتًا: يُقلع تلقائيًا عند وصول طلب", ["GPU 1 · RTX 5090", "30.9 من 31.8 GiB", "≈25 ث", "north"], "auto", "متوقف مؤقتًا: الطلب التالي سيوقظه، تحميل ≈25 ث"]], ensure_ascii=False),
     "По-английски и по-арабски: слова и числа своего языка, направление у фразы своё"),
]


def main():
    return js_run("pool panel", "_js_pool_panel_probe.mjs", PREAMBLE + READERS, [(name, setup, "await " + expr, want, words) for name, setup, expr, want, words in PINS])


if __name__ == "__main__":
    sys.exit(main())
