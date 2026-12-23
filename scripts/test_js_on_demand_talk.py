#!/usr/bin/env python3
"""What the page says to a person who writes to an assembly of an on-demand group (static/js/on-demand-talk.js, issue #746).

The table of section 4 of the plan (note 21768 in #746) is the requirement: for each thing the controller says of the assembly, the words
over the message box, and what stands under a message that waits. Every row of it is a pin here, by the text a person sees, in Russian (the
owner's accepted mock-up) and in English. The rows where the page draws nothing, or keeps what it drew before, are pinned too: a row with no
words is a decision, not a hole.

The modules are the real ones in Node; the markup is read by the small page of scripts/_js_dom.mjs.

Run: python3 scripts/test_js_on_demand_talk.py
"""
import json
import sys

from _js_pins import run as js_run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
import { parse, seenIn } from "./_js_dom.mjs";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const I = await j("i18n.js");
const D = await j("i18n-data.js");
const { OnDemand, OnDemandGroup } = await j("on-demand.js");
const { OnDemandTalk } = await j("on-demand-talk.js");

// The controller's moment of every reading, seconds. A Qwen4 stands on GPU 1 since 800, a Qwen3.8 is written to, a gemma is the third.
const NOW = 1000;
const RUN = { state: "measured", at: 700, healthSeconds: 24.6, vramMiB: [{ card: 1, mib: 20480 }], ramMiB: 4096 };
const QUEUE = { waiting: 0, waitingSince: null, running: 0, lastDoneAt: null };
const quiet = (lastDoneAt) => ({ queue: { ...QUEUE, lastDoneAt } });
/** The assembly written to has waited for room since `since`: the rule has had that long to weigh who is on the card. */
const waitsSince = (since) => ({ waits: { reason: "no-room", card: 1, expectSeconds: 24.6 }, queue: { ...QUEUE, waiting: 1, waitingSince: since } });
const NO_ROOM = waitsSince(900);
const cell = (cellId, name, over = {}) => ({ cellId, output: "mm:" + cellId, name, mark: "held", lastRun: RUN, queue: QUEUE, waits: null,
  goes: { card: 1, reason: "busy" }, cardFit: { by: "lastRun", takes: [1], refused: [], needMiB: 20480, words: "" }, ...over });
const holder = (cellId, since = 800) => ({ cellId, since });
const lane = (over = {}) => ({ card: 1, state: "steady", holders: [holder("c1")], next: null, since: null, ...over });
/** The group, its assembly written to (`mine`), the one on the card (`other`), the third (`third`) and the card's lane. */
const groupOf = ({ mine = {}, other = {}, third = {}, lanes = [lane()], state = "steady", ...over } = {}) => new OnDemandGroup({
  id: "g1a2b3c4d", hostId: "hotel", on: true, cards: [1], sliceMinutes: 2, waitSeconds: 10, createdAt: 1, heldBy: [],
  cells: [cell("c1", "Qwen4-35B-A3B-Basalt", { mark: "open", goes: { card: 1, reason: "on" }, queue: { ...QUEUE, running: 1, lastDoneAt: 990 }, ...other }),
          cell("c2", "Qwen3.8-Flash-Next-Basalt", mine), cell("c3", "gemma-5-31B", third)],
  switch: { state, holders: lanes[0]?.holders || [], next: lanes[0]?.next ?? null, since: null, lanes, history: [] }, ...over }, NOW);
const talkOf = (shown = {}, page = {}) => { const g = groupOf(shown); return OnDemandTalk.of(g, g.member("c2"), page); };
/** What a person sees: the box over the field and, once the message waits, what stands under its line — the strip with its parts, or the words. */
const both = (talk) => talk && { state: talk.state, over: seenIn(talk.html()), wait: seenIn(talk.waitHtml()) };
/** The same in Russian and in English, off one reading each. */
const said = async (shown, page) => {
  const words = {};
  for (const code of ["ru", "en"]) { await I.setLang(code); words[code] = both(talkOf(shown, page)); }
  await I.setLang("en");
  return words;
};
/** The words over the field in Russian, one for each of `shown`. */
const both2 = async (...shown) => { await I.setLang("ru"); try { return shown.map((one) => seenIn(talkOf(one).html())); } finally { await I.setLang("en"); } };
const reset = () => {};
"""

#: The three words a stopped assembly is met with, and what its last start took.
STANDS_RU = "Модель стоит. Напишите ей, и Караван сам поставит её на GPU 1."
STANDS_EN = "The model is stopped. Write to it, and the caravan puts it on GPU 1 itself."
#: Who is on the card. It gives the card up for certain once the controller says that it goes already. Before that the page does not know whether its
#: room is enough for the one that waits, and before the controller says «no-room» — whether it has to go at all.
ON_RU, ON_EN = "Сейчас на карте Qwen4-35B-A3B-Basalt.", "Qwen4-35B-A3B-Basalt is on the card now."
GIVES_RU = f"{ON_RU} Она закончит свои ответы и уступит карту."
GIVES_EN = f"{ON_EN} It finishes its answers and gives the card up."
ENOUGH_RU, ENOUGH_EN = "Но только если её места хватит этой модели.", "But only if its room is enough for this model."
IF_RU = f"{ON_RU} Если рядом не хватит места, она закончит свои ответы и уступит карту. {ENOUGH_RU}"
IF_EN = f"{ON_EN} If there is no room beside it, it finishes its answers and gives the card up. {ENOUGH_EN}"
#: The rule weighed who is on the card, and moves nobody (Important 5).
KEEPS_RU = "Караван её не снимет: даже без неё этой модели не хватит памяти карты или ОЗУ машины."
KEEPS_EN = "The caravan does not take it off: even without it, the memory of the card or the RAM of the machine is not enough for this model."
KEEPS_ALL_RU = "Караван никого не снимет: места, которое он может освободить, этой модели не хватит."
KEEPS_ALL_EN = "The caravan takes none of them off: the room it can make is not enough for this model."
ANOTHER_RU, ANOTHER_EN = "Остановите другую модель на этой машине.", "Stop another model on this machine."
CANCEL_RU, CANCEL_EN = "Отмените сообщение или остановите другую модель на этой машине.", "Cancel the message, or stop another model on this machine."
#: The one the rule never takes off, and what a person does about it.
CHANGED_RU = "Qwen4-35B-A3B-Basalt останется на карте: её настройки изменили после запуска, и Караван сам её не снимет."
CHANGED_EN = "Qwen4-35B-A3B-Basalt stays on the card: its settings were changed after its start, and the caravan does not take it off itself."
UNKNOWN_RU = "Qwen4-35B-A3B-Basalt останется на карте: Караван не знает, сколько памяти она держит, и сам её не снимет."
UNKNOWN_EN = "Qwen4-35B-A3B-Basalt stays on the card: the caravan does not know how much memory it holds, and does not take it off itself."
STOP_RU, STOP_EN = "Остановите её.", "Stop it."
STOP_IF_RU, STOP_IF_EN = "Если места не хватит, остановите её.", "If there is not enough room, stop it."
#: The one written to has no figures of its own: it is started beside whoever is there.
BESIDE_RU = "Сколько памяти нужно этой модели, не измеряли: {why}. Караван запустит её рядом с {names}, и места может не хватить. Не хватит — она не запустится, и текст вернётся в поле."
BESIDE_EN = "How much memory this model needs was not measured: {why}. The caravan starts it beside {names}, and there may not be enough room. If there is not, it does not start, and the text goes back into the field."
QWEN = "Qwen4-35B-A3B-Basalt"
#: The last start failed: said beside what goes on now, for the controller keeps it until the assembly runs.
FAILED_RU, FAILED_EN = "Прошлый старт не вышел: no room on the card.", "The last start failed: no room on the card."


def row(pid, shown, ru, en, message, page="{}"):
    """One row of the plan's table: `ru` and `en` are (state, the words over the field, what stands under a message that waits)."""
    want = {code: dict(zip(("state", "over", "wait"), said)) for code, said in (("ru", ru), ("en", en))}
    return (pid, "", f"await said({shown}, {page})", json.dumps(want, ensure_ascii=False), message)


PINS = [
    row("on_answers", "{ mine: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c2')] })] }",
        ("on", "", ""), ("on", "", ""),
        "«on», модель отвечает: слов над полем нет, полосы нет — как у работающей", "{ running: true }"),

    row("on_starting", "{ mine: { goes: { card: 1, reason: 'on' }, waits: { reason: 'starting', card: 1, since: 988, expectSeconds: 24.6 } },"
        " lanes: [lane({ state: 'starting', holders: [], next: 'c2', since: 988 })] }",
        ("starting", "Модель встаёт на GPU 1. Старт ≈25 с.", "Загрузка на GPU 1 · 0:12 из ≈25 с загрузка ≈25 с"),
        ("starting", "The model is coming onto GPU 1. A start takes ≈25 s.", "Loading on GPU 1 · 0:12 of ≈25 s loading ≈25 s"),
        "«on» + «starting»: модель ставит чужой запрос. Полоса — одна загрузка, та же, что на «Маршрутизации»"),

    row("on_loading_by_hand", "{ mine: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c2')] })] }",
        ("loading", "Модель загружается на GPU 1.", ""), ("loading", "The model is loading on GPU 1.", ""),
        "«on», запустили руками, грузится: полосы нет, строка ожидания сама говорит, что модель встаёт на карту", "{ loading: true }"),

    row("on_let_go", "{ mine: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c2')] })] }",
        ("unsaid", "", ""), ("unsaid", "", ""),
        "«on» у группы, а машина уже говорит «не работает»: её остановили руками, и чтение группы отстало на несколько секунд. Слов нет: «загружается» было бы неправдой"),

    row("on_leaving", "{ mine: { goes: { card: 1, reason: 'on' }, waits: { reason: 'leaving', card: 1, next: 'c3' } },"
        " lanes: [lane({ state: 'leaving', holders: [holder('c2')], next: 'c3' })] }",
        ("leaving", "Модель уступает GPU 1. Следующая — gemma-5-31B.", "Модель уступает GPU 1. Следующая — gemma-5-31B."),
        ("leaving", "The model is giving GPU 1 up. Next — gemma-5-31B.", "The model is giving GPU 1 up. Next — gemma-5-31B."),
        "«on» + «leaving»: модель уходит с карты в эту минуту, и страница называет следующую", "{ running: true }"),

    row("free", "{ mine: { goes: { card: 1, reason: 'free' } }, lanes: [lane({ holders: [] })] }",
        ("free", f"{STANDS_RU} Карта свободна. Старт ≈25 с.", "Карта свободна. Старт ≈25 с."),
        ("free", f"{STANDS_EN} The card is free. A start takes ≈25 s.", "The card is free. A start takes ≈25 s."),
        "«free»: карта свободна, назван прошлый старт. Слова «напишите ей» под отправленным сообщением не стоят"),

    row("free_waits", "{ mine: { goes: { card: 1, reason: 'free' }, waits: { reason: 'free', card: 1, expectSeconds: 24.6 } }, lanes: [lane({ holders: [] })] }",
        ("free", f"{STANDS_RU} Карта свободна. Старт ≈25 с.", "на карте есть место: старт займёт ≈25 с"),
        ("free", f"{STANDS_EN} The card is free. A start takes ≈25 s.", "there is room on the card: a start takes ≈25 s"),
        "«free», сообщение ждёт старта ближайшей секунды: слова очереди «Маршрутизации»"),

    row("busy", "{ }",
        ("busy", f"{STANDS_RU} {IF_RU} Старт ≈25 с.", f"{IF_RU} Старт ≈25 с."), ("busy", f"{STANDS_EN} {IF_EN} A start takes ≈25 s.", f"{IF_EN} A start takes ≈25 s."),
        "«busy»: обе модели измерены, но хватит ли места рядом, контроллер ещё не сказал — страница не обещает, что прежняя уйдёт (Important 1, пункт 8)."
        " Чтение групп ещё не знает о сообщении — под строкой ожидания те же слова о карте"),

    row("busy_fits_beside", "{ mine: { waits: { reason: 'free', card: 1, expectSeconds: 24.6 } } }",
        ("busy", f"{STANDS_RU} {IF_RU} Старт ≈25 с.", "на карте есть место: старт займёт ≈25 с"),
        ("busy", f"{STANDS_EN} {IF_EN} A start takes ≈25 s.", "there is room on the card: a start takes ≈25 s"),
        "модель помещается рядом по замеру (`Join`): прежняя остаётся, и страница не говорит, что она уйдёт (пункт 8)"),

    row("busy_no_room", "{ mine: { waits: { reason: 'no-room', card: 1, expectSeconds: 24.6 } } }",
        ("busy", f"{STANDS_RU} {GIVES_RU} {ENOUGH_RU} Старт ≈25 с.",
         "Перестановка на GPU 1 · после ответа Qwen4-35B-A3B-Basalt и 10 с тишины отрезок 2:00 прошёл ответ Qwen4-35B-A3B-Basalt загрузка ≈25 с"),
        ("busy", f"{STANDS_EN} {GIVES_EN} {ENOUGH_EN} A start takes ≈25 s.",
         "Swap on GPU 1 · after Qwen4-35B-A3B-Basalt answers and 10 s of quiet slice of 2:00 over Qwen4-35B-A3B-Basalt answers loading ≈25 s"),
        "«busy» + «no-room»: полоса макета, состояние 2, той же функцией, что на «Маршрутизации». Места рядом нет, а хватит ли её собственного, контроллер ещё не взвесил:"
        " условие стоит (Important 5)"),

    row("busy_draining", "{ mine: { goes: { card: 1, reason: 'on' }, waits: { reason: 'draining', card: 1, holder: 'c1', since: 990, why: 'no-room', expectSeconds: 24.6 } },"
        " lanes: [lane({ state: 'draining', next: 'c2', since: 990 })] }",
        ("busy", f"{STANDS_RU} {GIVES_RU} Старт ≈25 с.",
         "Перестановка на GPU 1 · после ответа Qwen4-35B-A3B-Basalt отрезок 2:00 прошёл ответ Qwen4-35B-A3B-Basalt загрузка ≈25 с"),
        ("busy", f"{STANDS_EN} {GIVES_EN} A start takes ≈25 s.",
         "Swap on GPU 1 · after Qwen4-35B-A3B-Basalt answers slice of 2:00 over Qwen4-35B-A3B-Basalt answers loading ≈25 s"),
        "«draining»: карта уже обещана этой модели, а прежняя ещё отвечает — модель стоит, слово «встаёт» было бы неправдой"),

    row("busy_behind", "{ mine: { waits: { reason: 'behind', first: 'c3' } }, third: { waits: { reason: 'no-room', card: 1 } } }",
        ("busy", f"{STANDS_RU} {IF_RU} Старт ≈25 с.", "уступает очередь: gemma-5-31B ждёт дольше"),
        ("busy", f"{STANDS_EN} {IF_EN} A start takes ≈25 s.", "waits its turn behind gemma-5-31B"),
        "«behind»: полосы нет, строка называет, кто ждёт дольше"),

    row("busy_many", "{ third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} Сейчас на GPU 1: Qwen4-35B-A3B-Basalt, gemma-5-31B. Караван снимет не больше одной из них, и только если её места хватит этой модели. Старт ≈25 с.",
         "Сейчас на GPU 1: Qwen4-35B-A3B-Basalt, gemma-5-31B. Караван снимет не больше одной из них, и только если её места хватит этой модели. Старт ≈25 с."),
        ("busy", f"{STANDS_EN} On GPU 1 now: Qwen4-35B-A3B-Basalt, gemma-5-31B. The caravan takes off one of them at most, and only if its room is enough for this model. A start takes ≈25 s.",
         "On GPU 1 now: Qwen4-35B-A3B-Basalt, gemma-5-31B. The caravan takes off one of them at most, and only if its room is enough for this model. A start takes ≈25 s."),
        "на карте две модели группы: названы обе. Правило снимает одну и только если её места хватит (`CardShare::step`) — «они освободят место» было бы неправдой"),

    # ─────────────────────────────── Important 5: the rule weighed who is on the card, and moves nobody
    row("stuck", "{ other: quiet(974), mine: NO_ROOM }",
        ("stuck", f"Модель стоит. {ON_RU} {KEEPS_RU} {ANOTHER_RU} Старт ≈25 с.", f"{ON_RU} {KEEPS_RU} {CANCEL_RU} Старт ≈25 с."),
        ("stuck", f"The model is stopped. {ON_EN} {KEEPS_EN} {ANOTHER_EN} A start takes ≈25 s.", f"{ON_EN} {KEEPS_EN} {CANCEL_EN} A start takes ≈25 s."),
        "срок ухода прошёл больше 15 с назад, а контроллер всё пишет «нет места»: её места не хватает, и ждать нечего. Над полем и под сообщением — правда, а не «уступит карту»"
        " и не «на GPU 1 не осталось места»: не хватать может и ОЗУ. Над полем нет «напишите ей, и Караван сам поставит» и «отмените сообщение»: человек его ещё не отправил"),

    row("stuck_many", "{ other: quiet(974), third: { goes: { card: 1, reason: 'on' } }, mine: NO_ROOM, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("stuck", f"Модель стоит. Сейчас на GPU 1: {QWEN}, gemma-5-31B. {KEEPS_ALL_RU} {ANOTHER_RU} Старт ≈25 с.",
         f"Сейчас на GPU 1: {QWEN}, gemma-5-31B. {KEEPS_ALL_RU} {CANCEL_RU} Старт ≈25 с."),
        ("stuck", f"The model is stopped. On GPU 1 now: {QWEN}, gemma-5-31B. {KEEPS_ALL_EN} {ANOTHER_EN} A start takes ≈25 s.",
         f"On GPU 1 now: {QWEN}, gemma-5-31B. {KEEPS_ALL_EN} {CANCEL_EN} A start takes ≈25 s."),
        "то же, когда на карте несколько моделей: правило взвешивает одну, ту, что молчит дольше всех, и её места мало"),

    row("stuck_beside_one_that_stays", "{ other: quiet(974), third: { goes: { card: 1, reason: 'on' }, lastRun: { ...RUN, state: 'stale' } }, mine: NO_ROOM, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} Сейчас на GPU 1: {QWEN}, gemma-5-31B. {CHANGED_RU.replace(QWEN, 'gemma-5-31B')} {STOP_RU} Старт ≈25 с.",
         f"Сейчас на GPU 1: {QWEN}, gemma-5-31B. {CHANGED_RU.replace(QWEN, 'gemma-5-31B')} {STOP_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} On GPU 1 now: {QWEN}, gemma-5-31B. {CHANGED_EN.replace(QWEN, 'gemma-5-31B')} {STOP_EN} A start takes ≈25 s.",
         f"On GPU 1 now: {QWEN}, gemma-5-31B. {CHANGED_EN.replace(QWEN, 'gemma-5-31B')} {STOP_EN} A start takes ≈25 s."),
        "рядом стоит та, чьё место правило не знает: слова прежние, они называют, кого остановить"),

    ("the_strip_and_the_words_change_places", "",
     """await (async () => { await I.setLang("ru"); try { return [991, 976, 975, 974, 300].map((last) => { const talk = talkOf({ other: quiet(last), mine: NO_ROOM });
        const [over, wait] = [seenIn(talk.html()), seenIn(talk.waitHtml())];
        return [NOW - Math.max(920, last + 10), wait.startsWith("Перестановка на GPU 1"), wait.includes("её не снимет"), over.includes("уступит карту"), over.includes("её не снимет")]; }); }
        finally { await I.setLang("en"); } })()""",
     "[[-1, true, false, true, false], [14, true, false, true, false], [15, true, false, true, false], [16, false, true, false, true], [80, false, true, false, true]]",
     "пункт 3: полоса и новые слова меняются местами в одной перерисовке, над полем и под сообщением сразу — через 15 с после срока ухода, ни раньше, ни порознь"),

    ("a_message_that_has_just_come_is_not_weighed_yet", "",
     """[999, 985, 984, null].map((since) => { const talk = talkOf({ other: quiet(300), mine: waitsSince(since) }); return [talk.state, talk.waitHtml().includes("pb-swap")]; })""",
     '[["busy", true], ["busy", true], ["stuck", false], ["busy", true]]',
     "модель на карте давно молчит, а сообщение пришло только что: правило ещё не взвесило их, и через пару секунд её снимут. «Не снимет» — через 15 с ожидания, до того стоит полоса;"
     " с какой минуты ждут, контроллер не сказал — «не снимет» не написано"),

    ("no_new_words_where_the_strip_is_gone_for_another_reason", "",
     """await (async () => { await I.setLang("ru"); try {
        const late = { other: quiet(300), mine: NO_ROOM }, said = (talk) => [talk.state, talk.waitHtml().includes("pb-swap"), /не снимет: (даже|места)/.test(seenIn(talk.html()) + seenIn(talk.waitHtml()))];
        const g = groupOf(late), noClock = new OnDemandGroup(g.raw);
        return { control: said(talkOf(late)), noClock: said(OnDemandTalk.of(noClock, noClock.member("c2"))), noSlice: said(talkOf({ ...late, sliceMinutes: null })),
          noPause: said(talkOf({ ...late, waitSeconds: null })), noAnswers: said(talkOf({ ...late, other: { queue: null } })), noArrival: said(talkOf({ ...late, lanes: [lane({ holders: [holder("c1", null)] })] })),
          noFigures: said(talkOf({ ...late, other: { ...quiet(300), lastRun: { ...RUN, vramMiB: null, ramMiB: null } } })), unmeasured: said(talkOf({ ...late, other: { ...quiet(300), lastRun: { state: "unmeasured" } } })),
          behind: said(talkOf({ ...late, mine: { waits: { reason: "behind", first: "c3" } } })), fits: said(talkOf({ ...late, mine: { waits: { reason: "free", card: 1 } } })),
          nobodyWaits: said(talkOf({ ...late, mine: {} })), failed: said(talkOf({ ...late, mine: { waits: { reason: "failed", error: "E" } } })),
          off: OnDemandTalk.of(groupOf({ ...late, on: false }), g.member("c2")), silent: said(talkOf(late, { silent: true })), noProxy: said(talkOf({ ...late, state: "no-proxy" })) }; }
        finally { await I.setLang("en"); } })()""",
     '''{"control": ["stuck", false, true], "noClock": ["busy", false, false], "noSlice": ["busy", false, false], "noPause": ["busy", false, false], "noAnswers": ["busy", false, false],
        "noArrival": ["busy", false, false], "noFigures": ["busy", false, false], "unmeasured": ["busy", false, false], "behind": ["busy", false, false], "fits": ["busy", false, false],
        "nobodyWaits": ["busy", false, false], "failed": ["busy", false, false], "off": null, "silent": ["silent", false, false], "noProxy": ["quiet", false, false]}''',
     "пункт 3: полосы нет по другой причине — нет часов, отрезка, паузы, ответов или прихода модели на карту, нет замера, очередь за другим, место есть, никто не ждёт, прошлый старт"
     " не вышел, группа выключена, машина или прокси молчит — новых слов нет: правило никого не взвешивало"),

    ("the_rule_decides_nothing_while_a_start_is_under_way", "",
     """(() => { const late = { other: quiet(300), mine: NO_ROOM }, coming = { state: "starting", holders: [], next: "c3", since: 940 };
        const said = (group) => { const talk = OnDemandTalk.of(group, group.member("c2")); return [talk.state, talk.waitHtml().includes("pb-swap")]; };
        const elsewhere = (hostId, over = {}) => ({ ...groupOf().raw, id: "g2", hostId, cards: [0], switch: { ...groupOf({ lanes: [lane({ card: 0, ...coming })] }).raw.switch, ...over } });
        const pair = (other) => OnDemand.of({ groups: [groupOf(late).raw, other] }, NOW).groups[0];
        const ended = (note) => { const g = groupOf(late); g.raw.switch.history = [{ card: 0, readyAt: 700 }, note]; return said(g); };
        return { onItsOtherCard: said(groupOf({ ...late, cards: [0, 1], lanes: [lane({ card: 0, ...coming }), lane()] })), inAnotherGroup: said(pair(elsewhere("hotel"))), onAnotherMachine: said(pair(elsewhere("india"))),
          movingIn: said(groupOf({ ...late, lanes: [lane({ card: 0, state: "leaving", holders: [holder("c3")] }), lane()] })), leavingItsCard: said(groupOf({ ...late, cards: [0, 1], lanes: [lane({ card: 0, state: "leaving", holders: [holder("c3")] }), lane()] })),
          came: [985, 984].map((readyAt) => ended({ readyAt })), failed: [985, 984].map((failedAt) => ended({ failedAt })), stopped: [985, 984].map((stoppedAt) => ended({ stoppedAt })),
          cameElsewhere: said(pair(elsewhere("hotel", { lanes: [], history: [{ readyAt: 990 }] }))) }; })()""",
     '''{"onItsOtherCard": ["busy", true], "inAnotherGroup": ["busy", true], "onAnotherMachine": ["stuck", false], "movingIn": ["busy", true], "leavingItsCard": ["stuck", false],
        "came": [["busy", true], ["stuck", false]], "failed": [["busy", true], ["stuck", false]], "stopped": [["busy", true], ["stuck", false]], "cameElsewhere": ["busy", true]}''',
     "правило решает по одному старту на машину: пока другая модель стартует на соседней карте, в другой группе этой машины или едет на карту группы, оно никого не взвешивает — полоса"
     " стоит, «не снимет» не написано. Старт или остановка кончились — 15 с идут от этой минуты. negative: старт на другой машине не мешает"),

    ("one_quiet_longer_has_its_slice_yet", "",
     """(() => { const said = (last, since) => { const talk = talkOf({ other: quiet(900), third: { goes: { card: 1, reason: "on" }, ...quiet(last) }, mine: NO_ROOM, lanes: [lane({ holders: [holder("c1"), holder("c3", since)] })] });
        return [talk.state, seenIn(talk.waitHtml()).split(" · ").slice(0, 2).join(" · ").split(" slice")[0]]; };
        return [said(850, 940), said(950, 940)]; })()""",
     json.dumps([["busy", "Swap on GPU 1 · not sooner than in 1:00 gemma-5-31B on the card 1:00 of 2:00 gemma-5-31B answers loading ≈25 s"],
                 ["stuck", "On GPU 1 now: Qwen4-35B-A3B-Basalt, gemma-5-31B. The caravan takes none of them off: the room it can make is not enough for this model. Cancel the message, or stop another model on this machine. A start takes ≈25 s."]], ensure_ascii=False),
     "на карте две: места первой мало, а вторая молчит дольше, но её отрезок ещё идёт. Кончится — правило взвесит её: полоса называет её, и «никого не снимет» было бы неправдой."
     " negative: вторая молчит меньше — до неё правило не дойдёт"),

    # ─────────────────────────────── Important 1, case А: the one on the card is never taken off
    row("stays_changed", "{ other: { lastRun: { ...RUN, state: 'stale' } } }",
        ("busy", f"{STANDS_RU} {CHANGED_RU} {STOP_IF_RU} Старт ≈25 с.", f"{CHANGED_RU} {STOP_IF_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {CHANGED_EN} {STOP_IF_EN} A start takes ≈25 s.", f"{CHANGED_EN} {STOP_IF_EN} A start takes ≈25 s."),
        "случай А, пункт 1: настройки модели на карте изменили после запуска, и правило её не снимет никогда. Хватит ли места рядом, ещё не сказано"),

    row("stays_changed_and_no_room", "{ other: { lastRun: { ...RUN, state: 'stale' } }, mine: { waits: { reason: 'no-room', card: 1 } } }",
        ("busy", f"{STANDS_RU} {CHANGED_RU} {STOP_RU} Старт ≈25 с.", f"{CHANGED_RU} {STOP_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {CHANGED_EN} {STOP_EN} A start takes ≈25 s.", f"{CHANGED_EN} {STOP_EN} A start takes ≈25 s."),
        "пункт 6: места нет, и под ожидающим сообщением стоят те же слова, а не только «на GPU 1 не осталось места». Условия «если» больше нет"),

    row("stays_unmeasured", "{ other: { lastRun: { state: 'unmeasured' } }, mine: { waits: { reason: 'no-room', card: 1 } } }",
        ("busy", f"{STANDS_RU} {UNKNOWN_RU} {STOP_RU} Старт ≈25 с.", f"{UNKNOWN_RU} {STOP_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {UNKNOWN_EN} {STOP_EN} A start takes ≈25 s.", f"{UNKNOWN_EN} {STOP_EN} A start takes ≈25 s."),
        "случай А, пункт 2: замера нет совсем — причина другая, настройки никто не менял"),

    row("stays_without_figures", "{ other: { lastRun: { ...RUN, vramMiB: null, ramMiB: null } }, mine: { waits: { reason: 'no-room', card: 1 } } }",
        ("busy", f"{STANDS_RU} {UNKNOWN_RU} {STOP_RU} Старт ≈25 с.", f"{UNKNOWN_RU} {STOP_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {UNKNOWN_EN} {STOP_EN} A start takes ≈25 s.", f"{UNKNOWN_EN} {STOP_EN} A start takes ≈25 s."),
        "«измерена», а чисел нет ни карты, ни ОЗУ: для правила (`ShareFacts::measured`) это то же, что без замера"),

    row("measured_by_ram_alone", "{ other: { lastRun: { ...RUN, vramMiB: null } }, mine: { lastRun: { ...RUN, vramMiB: null } } }",
        ("busy", f"{STANDS_RU} {IF_RU} Старт ≈25 с.", f"{IF_RU} Старт ≈25 с."), ("busy", f"{STANDS_EN} {IF_EN} A start takes ≈25 s.", f"{IF_EN} A start takes ≈25 s."),
        "известно одно ОЗУ — правилу хватает, и обе модели для него измерены"),

    row("one_of_many_stays", "{ third: { goes: { card: 1, reason: 'on' }, lastRun: { ...RUN, state: 'stale' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} Сейчас на GPU 1: Qwen4-35B-A3B-Basalt, gemma-5-31B. {CHANGED_RU.replace(QWEN, 'gemma-5-31B')} {STOP_IF_RU} Старт ≈25 с.",
         f"Сейчас на GPU 1: Qwen4-35B-A3B-Basalt, gemma-5-31B. {CHANGED_RU.replace(QWEN, 'gemma-5-31B')} {STOP_IF_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} On GPU 1 now: Qwen4-35B-A3B-Basalt, gemma-5-31B. {CHANGED_EN.replace(QWEN, 'gemma-5-31B')} {STOP_IF_EN} A start takes ≈25 s.",
         f"On GPU 1 now: Qwen4-35B-A3B-Basalt, gemma-5-31B. {CHANGED_EN.replace(QWEN, 'gemma-5-31B')} {STOP_IF_EN} A start takes ≈25 s."),
        "пункт 5: на карте несколько моделей — названа та, которую Караван не снимет"),

    row("one_stays_and_another_goes", "{ third: { goes: { card: 1, reason: 'on' }, lastRun: { ...RUN, state: 'stale' } }, mine: { waits: { reason: 'no-room', card: 1 } },"
        " lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} Сейчас на GPU 1: Qwen4-35B-A3B-Basalt, gemma-5-31B. {CHANGED_RU.replace(QWEN, 'gemma-5-31B')} {STOP_IF_RU} Старт ≈25 с.",
         "Перестановка на GPU 1 · после ответа Qwen4-35B-A3B-Basalt и 10 с тишины отрезок 2:00 прошёл ответ Qwen4-35B-A3B-Basalt загрузка ≈25 с"),
        ("busy", f"{STANDS_EN} On GPU 1 now: Qwen4-35B-A3B-Basalt, gemma-5-31B. {CHANGED_EN.replace(QWEN, 'gemma-5-31B')} {STOP_IF_EN} A start takes ≈25 s.",
         "Swap on GPU 1 · after Qwen4-35B-A3B-Basalt answers and 10 s of quiet slice of 2:00 over Qwen4-35B-A3B-Basalt answers loading ≈25 s"),
        "места нет, но первая модель его освободит: полоса называет её, а «остановите» второй стоит с условием — этого может и не понадобиться"),

    row("stays_and_behind", "{ other: { lastRun: { ...RUN, state: 'stale' } }, mine: { waits: { reason: 'behind', first: 'c3' } }, third: { waits: { reason: 'no-room', card: 1 } } }",
        ("busy", f"{STANDS_RU} {CHANGED_RU} {STOP_IF_RU} Старт ≈25 с.", f"уступает очередь: gemma-5-31B ждёт дольше. {CHANGED_RU} {STOP_IF_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {CHANGED_EN} {STOP_IF_EN} A start takes ≈25 s.", f"waits its turn behind gemma-5-31B. {CHANGED_EN} {STOP_IF_EN} A start takes ≈25 s."),
        "сообщение ждёт за другим: названы и очередь, и та, что не уйдёт с карты"),

    row("not_yet_on_the_card", "{ third: { lastRun: { state: 'unmeasured' } }, lanes: [lane({ state: 'starting', holders: [], next: 'c3', since: 990 })] }",
        ("busy", f"{STANDS_RU} {IF_RU.replace(QWEN, 'gemma-5-31B')} Старт ≈25 с.", f"{IF_RU.replace(QWEN, 'gemma-5-31B')} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {IF_EN.replace(QWEN, 'gemma-5-31B')} A start takes ≈25 s.", f"{IF_EN.replace(QWEN, 'gemma-5-31B')} A start takes ≈25 s."),
        "первый старт другой модели ещё идёт: её измерят, когда она встанет. «Караван сам её не снимет» было бы неправдой"),

    row("gives_it_to_another", "{ other: { lastRun: { ...RUN, state: 'stale' }, waits: { reason: 'leaving', card: 1, next: 'c3' } }, lanes: [lane({ state: 'draining', next: 'c3', since: 990 })] }",
        ("busy", f"{STANDS_RU} {IF_RU} Старт ≈25 с.", f"{IF_RU} Старт ≈25 с."), ("busy", f"{STANDS_EN} {IF_EN} A start takes ≈25 s.", f"{IF_EN} A start takes ≈25 s."),
        "модель на карте уже уступает её третьей, а её настройки сохранили в эту минуту: она уходит, и «останется на карте» было бы неправдой"),

    row("goes_already", "{ other: { lastRun: { ...RUN, state: 'stale' } }, mine: { goes: { card: 1, reason: 'on' }, lastRun: { ...RUN, state: 'stale' },"
        " waits: { reason: 'draining', card: 1, holder: 'c1', since: 990, why: 'no-room' } }, lanes: [lane({ state: 'draining', next: 'c2', since: 990 })] }",
        ("busy", f"{STANDS_RU} {GIVES_RU} До изменений старт занимал ≈25 с.",
         "Перестановка на GPU 1 · после ответа Qwen4-35B-A3B-Basalt отрезок 2:00 прошёл ответ Qwen4-35B-A3B-Basalt загрузка: не измеряли"),
        ("busy", f"{STANDS_EN} {GIVES_EN} Before its changes a start took ≈25 s.",
         "Swap on GPU 1 · after Qwen4-35B-A3B-Basalt answers slice of 2:00 over Qwen4-35B-A3B-Basalt answers loading: not measured"),
        "перестановка уже решена, а настройки обеих сохранили во время неё: прежняя всё равно уходит, и обещание остаётся"),

    # ─────────────────────────────── Important 1, case Б: the one written to is started beside whoever is there
    row("beside_changed", "{ mine: { lastRun: { ...RUN, state: 'stale', healthSeconds: 42.6 } } }",
        ("busy", f"{STANDS_RU} {BESIDE_RU.format(why='её настройки изменили', names=QWEN)} До изменений старт занимал ≈43 с.",
         f"{BESIDE_RU.format(why='её настройки изменили', names=QWEN)} До изменений старт занимал ≈43 с."),
        ("busy", f"{STANDS_EN} {BESIDE_EN.format(why='its settings were changed', names=QWEN)} Before its changes a start took ≈43 s.",
         f"{BESIDE_EN.format(why='its settings were changed', names=QWEN)} Before its changes a start took ≈43 s."),
        "случай Б, пункт 3: настройки этой модели изменили — правило не знает, сколько ей нужно, и запускает её рядом. Замер старых настроек назван прошлым"),

    row("beside_never_started", "{ mine: { lastRun: { state: 'unmeasured' }, waits: { reason: 'free', card: 1 } } }",
        ("busy", f"{STANDS_RU} {BESIDE_RU.format(why='удачного старта у неё ещё не было', names=QWEN)} Сколько займёт старт, не измеряли.",
         f"{BESIDE_RU.format(why='удачного старта у неё ещё не было', names=QWEN)} Сколько займёт старт, не измеряли."),
        ("busy", f"{STANDS_EN} {BESIDE_EN.format(why='it has had no successful start yet', names=QWEN)} How long a start takes was not measured.",
         f"{BESIDE_EN.format(why='it has had no successful start yet', names=QWEN)} How long a start takes was not measured."),
        "случай Б, пункт 3: модель ещё не запускали. Под сообщением те же слова, а не «на карте есть место»: этого никто не измерял (пункт 6)"),

    row("beside_after_a_failure", "{ mine: { goes: { card: 1, reason: 'busy' }, lastRun: { state: 'unmeasured' }, waits: { reason: 'failed', error: 'out of memory' } } }",
        ("busy", f"{STANDS_RU} Прошлый старт не вышел: out of memory. {BESIDE_RU.format(why='удачного старта у неё ещё не было', names=QWEN)} Сколько займёт старт, не измеряли.",
         f"Прошлый старт не вышел: out of memory. {BESIDE_RU.format(why='удачного старта у неё ещё не было', names=QWEN)} Сколько займёт старт, не измеряли."),
        ("busy", f"{STANDS_EN} The last start failed: out of memory. {BESIDE_EN.format(why='it has had no successful start yet', names=QWEN)} How long a start takes was not measured.",
         f"The last start failed: out of memory. {BESIDE_EN.format(why='it has had no successful start yet', names=QWEN)} How long a start takes was not measured."),
        "модель уже падала рядом с другой: слово «её ещё не запускали» спорило бы с прошлым сбоем в той же строке"),

    row("beside_without_figures", "{ mine: { lastRun: { ...RUN, vramMiB: [], ramMiB: null } } }",
        ("busy", f"{STANDS_RU} {BESIDE_RU.format(why='причину никто не назвал', names=QWEN)} Старт ≈25 с.",
         f"{BESIDE_RU.format(why='причину никто не назвал', names=QWEN)} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {BESIDE_EN.format(why='nobody said why', names=QWEN)} A start takes ≈25 s.",
         f"{BESIDE_EN.format(why='nobody said why', names=QWEN)} A start takes ≈25 s."),
        "старт измерили, а памяти он не назвал: ни «изменили», ни «не было удачного старта» не подходит, и страница так и говорит"),

    row("beside_comes_first", "{ mine: { lastRun: { ...RUN, state: 'stale' } }, other: { lastRun: { ...RUN, state: 'stale' } }, third: { goes: { card: 1, reason: 'on' } },"
        " lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} {BESIDE_RU.format(why='её настройки изменили', names=QWEN + ', gemma-5-31B')} До изменений старт занимал ≈25 с.",
         f"{BESIDE_RU.format(why='её настройки изменили', names=QWEN + ', gemma-5-31B')} До изменений старт занимал ≈25 с."),
        ("busy", f"{STANDS_EN} {BESIDE_EN.format(why='its settings were changed', names=QWEN + ', gemma-5-31B')} Before its changes a start took ≈25 s.",
         f"{BESIDE_EN.format(why='its settings were changed', names=QWEN + ', gemma-5-31B')} Before its changes a start took ≈25 s."),
        "пункт 4: оба случая сразу — действуют слова случая Б, правило сначала смотрит на ждущую. Названы все, кто на карте"),

    row("free_card_not_measured", "{ mine: { goes: { card: 1, reason: 'free' }, lastRun: { ...RUN, state: 'stale' } }, lanes: [lane({ holders: [] })] }",
        ("free", f"{STANDS_RU} Карта свободна. До изменений старт занимал ≈25 с.", "Карта свободна. До изменений старт занимал ≈25 с."),
        ("free", f"{STANDS_EN} The card is free. Before its changes a start took ≈25 s.", "The card is free. Before its changes a start took ≈25 s."),
        "пункт 7: карта свободна — слова прежние, старту ничто не мешает"),

    row("busy_nobody_named", "{ other: { goes: { card: null, reason: 'busy' } }, lanes: [lane({ holders: [] })] }",
        ("busy", f"{STANDS_RU} Карта занята. Старт ≈25 с.", "Карта занята. Старт ≈25 с."),
        ("busy", f"{STANDS_EN} The card is taken. A start takes ≈25 s.", "The card is taken. A start takes ≈25 s."),
        "кто на карте, контроллер не назвал: страница говорит «занята» без пустого имени"),

    row("busy_with_its_own_turn", "{ mine: { goes: { card: 1, reason: 'on' }, waits: { reason: 'draining', card: 1, holder: 'c1', expectSeconds: 24.6 } }, lanes: [lane({ state: 'draining', holders: [], next: 'c2' })] }",
        ("busy", f"{STANDS_RU} Карта занята. Старт ≈25 с.", "Перестановка на GPU 1 · после ответа Qwen4-35B-A3B-Basalt отрезок 2:00 прошёл ответ Qwen4-35B-A3B-Basalt загрузка ≈25 с"),
        ("busy", f"{STANDS_EN} The card is taken. A start takes ≈25 s.", "Swap on GPU 1 · after Qwen4-35B-A3B-Basalt answers slice of 2:00 over Qwen4-35B-A3B-Basalt answers loading ≈25 s"),
        "на карте уже никого, а следующая — она сама: «сейчас на карте» её саму не называет"),

    row("held", "{ mine: { goes: { card: null, reason: 'held' }, waits: { reason: 'held', heldBy: [{ cellId: 'c7', name: 'Llama-6-70B', cards: [1] }] } },"
        " heldBy: [{ cellId: 'c7', name: 'Llama-6-70B', cards: [1] }], lanes: [lane({ holders: [] })] }",
        ("held", "GPU 1 держит Llama-6-70B, сборка вне группы. Караван её не снимет: остановите её сами.",
         "GPU 1 держит Llama-6-70B, сборка вне группы. Караван её не снимет: остановите её сами."),
        ("held", "GPU 1 is held by Llama-6-70B, an assembly outside the group. The caravan does not take it off: stop it yourself.",
         "GPU 1 is held by Llama-6-70B, an assembly outside the group. The caravan does not take it off: stop it yourself."),
        "«held»: карту держит сборка вне группы. Сообщение ждёт, и причина стоит под его строкой"),

    row("held_many", "{ mine: { goes: { card: null, reason: 'held' } }, cards: [0, 1], heldBy: [{ cellId: 'c7', name: 'Llama-6-70B', cards: [1] }, { cellId: 'c8', name: '', cards: null }] }",
        ("held", "Карты держат сборки вне группы: GPU 1 — Llama-6-70B; GPU ? — c8. Караван их не снимет: остановите их сами.",
         "Карты держат сборки вне группы: GPU 1 — Llama-6-70B; GPU ? — c8. Караван их не снимет: остановите их сами."),
        ("held", "Assemblies outside the group hold the cards: GPU 1 — Llama-6-70B; GPU ? — c8. The caravan does not take them off: stop them yourself.",
         "Assemblies outside the group hold the cards: GPU 1 — Llama-6-70B; GPU ? — c8. The caravan does not take them off: stop them yourself."),
        "карты держат две сборки вне группы: каждая со своей картой, карта без номера — «?»"),

    row("none", "{ mine: { goes: { card: null, reason: 'none' }, cardFit: { by: 'lastRun', takes: [], needMiB: 30310.4, words: 'needs 29.6 GiB', refused: [{ card: 1, reason: 'small', totalMiB: 24576 }] } } }",
        ("none", "Модель не помещается на карту: на GPU 1 24 ГиБ, а ей нужно 29.6 ГиБ.", "Модель не помещается на карту: на GPU 1 24 ГиБ, а ей нужно 29.6 ГиБ."),
        ("none", "The model does not fit on the card: GPU 1 has 24 GiB, and it needs 29.6 GiB.", "The model does not fit on the card: GPU 1 has 24 GiB, and it needs 29.6 GiB."),
        "«none»: модель не помещается, и названы оба числа"),

    row("none_other_reasons", "{ mine: { goes: { card: null, reason: 'none' }, cardFit: { by: 'settings', takes: [], needMiB: null, words: 'no card', refused: ["
        "{ card: 0, reason: 'settings', setCard: 2 }, { card: 1, reason: 'settings', setCard: null }, { card: 3, reason: 'unsized' }, { card: 4, reason: 'unreported' },"
        " { card: 5, reason: 'fp4', name: 'RTX 4090' }] } } }",
        ("none", "Ни одна карта группы не берёт эту модель: её настройки ставят её на GPU 2, а не на GPU 0; её настройки не называют одну карту;"
                 " машина не сказала, сколько памяти у GPU 3; машина не называет GPU 4; веса NVFP4 считает только RTX 50, а GPU 5 — RTX 4090.",
         "Ни одна карта группы не берёт эту модель: её настройки ставят её на GPU 2, а не на GPU 0; её настройки не называют одну карту;"
         " машина не сказала, сколько памяти у GPU 3; машина не называет GPU 4; веса NVFP4 считает только RTX 50, а GPU 5 — RTX 4090."),
        ("none", "No card of the group takes this model: its settings put it on GPU 2, not on GPU 0; its settings do not name one card;"
                 " the machine did not say how much memory GPU 3 has; the machine does not name GPU 4; NVFP4 weights run only on an RTX 50, and GPU 5 is RTX 4090.",
         "No card of the group takes this model: its settings put it on GPU 2, not on GPU 0; its settings do not name one card;"
         " the machine did not say how much memory GPU 3 has; the machine does not name GPU 4; NVFP4 weights run only on an RTX 50, and GPU 5 is RTX 4090."),
        "«none» не из-за размера: слово «не помещается» было бы неправдой, и каждая карта названа со своей причиной"),

    row("failed", "{ mine: { mark: 'failed', goes: { card: null, reason: 'failed' }, waits: { reason: 'failed', error: 'llama-server exited with code 1.' } } }",
        ("failed", "Прошлый старт не вышел: llama-server exited with code 1.", "Прошлый старт не вышел: llama-server exited with code 1."),
        ("failed", "The last start failed: llama-server exited with code 1.", "The last start failed: llama-server exited with code 1."),
        "«failed»: слова движка стоят как пришли, вторая точка не ставится"),

    row("failed_unsaid", "{ mine: { mark: 'failed', goes: { card: null, reason: 'failed' }, waits: null } }",
        ("failed", "Прошлый старт не вышел: причину никто не назвал.", "Прошлый старт не вышел: причину никто не назвал."),
        ("failed", "The last start failed: nobody said why.", "The last start failed: nobody said why."),
        "«failed» без слов движка: страница так и говорит, пустого места после двоеточия нет"),

    row("failed_then_free", "{ mine: { mark: 'held', goes: { card: 1, reason: 'free' }, waits: { reason: 'failed', error: 'no room on the card' } }, lanes: [lane({ holders: [] })] }",
        ("free", f"{STANDS_RU} Прошлый старт не вышел: no room on the card. Карта свободна. Старт ≈25 с.",
         "Прошлый старт не вышел: no room on the card. Карта свободна. Старт ≈25 с."),
        ("free", f"{STANDS_EN} The last start failed: no room on the card. The card is free. A start takes ≈25 s.",
         "The last start failed: no room on the card. The card is free. A start takes ≈25 s."),
        "после 30 с запрета модель снова запускают, а слова прошлого сбоя ещё держатся: названо и то и другое"),

    row("failed_then_busy", "{ mine: { goes: { card: 1, reason: 'busy' }, waits: { reason: 'failed', error: 'no room on the card' } } }",
        ("busy", f"{STANDS_RU} Прошлый старт не вышел: no room on the card. {IF_RU} Старт ≈25 с.", f"Прошлый старт не вышел: no room on the card. {IF_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} The last start failed: no room on the card. {IF_EN} A start takes ≈25 s.", f"The last start failed: no room on the card. {IF_EN} A start takes ≈25 s."),
        "то же, пока карту занимает другая: прошлый сбой назван и здесь"),

    row("failed_then_draining", "{ mine: { goes: { card: 1, reason: 'on' }, waits: { reason: 'failed', error: 'no room on the card' } },"
        " other: { waits: { reason: 'leaving', card: 1, next: 'c2', since: 990 } }, lanes: [lane({ state: 'draining', next: 'c2', since: 990 })] }",
        ("busy", f"{STANDS_RU} {FAILED_RU} {GIVES_RU} Старт ≈25 с.",
         f"Перестановка на GPU 1 · после ответа Qwen4-35B-A3B-Basalt отрезок 2:00 прошёл ответ Qwen4-35B-A3B-Basalt загрузка ≈25 с {FAILED_RU}"),
        ("busy", f"{STANDS_EN} {FAILED_EN} {GIVES_EN} A start takes ≈25 s.",
         f"Swap on GPU 1 · after Qwen4-35B-A3B-Basalt answers slice of 2:00 over Qwen4-35B-A3B-Basalt answers loading ≈25 s {FAILED_EN}"),
        "контроллер называет прошлый сбой раньше хода карты, а карту уже отдают этой модели: слова и полоса — как без сбоя (`busy_draining`), причина сбоя видна и над полем,"
        " и под сообщением (Important 4)"),

    row("failed_then_starting", "{ mine: { goes: { card: 1, reason: 'on' }, waits: { reason: 'failed', error: 'no room on the card' } },"
        " lanes: [lane({ state: 'starting', holders: [], next: 'c2', since: 988 })] }",
        ("starting", f"Модель встаёт на GPU 1. {FAILED_RU} Старт ≈25 с.", f"Загрузка на GPU 1 · 0:12 из ≈25 с загрузка ≈25 с {FAILED_RU}"),
        ("starting", f"The model is coming onto GPU 1. {FAILED_EN} A start takes ≈25 s.", f"Loading on GPU 1 · 0:12 of ≈25 s loading ≈25 s {FAILED_EN}"),
        "то же, когда модель уже стартует: полоса загрузки та же, что без сбоя (`on_starting`), и причина сбоя видна (Important 4)"),

    row("failed_then_loading_by_hand", "{ mine: { goes: { card: 1, reason: 'on' }, waits: { reason: 'failed', error: 'no room on the card' } }, lanes: [lane({ holders: [holder('c2')] })] }",
        ("loading", f"Модель загружается на GPU 1. {FAILED_RU}", FAILED_RU), ("loading", f"The model is loading on GPU 1. {FAILED_EN}", FAILED_EN),
        "после сбоя модель запустили руками: она грузится, и причина прошлого сбоя видна", "{ loading: true }"),

    row("failed_then_the_card_goes_to_another", "{ mine: { waits: { reason: 'failed', error: 'no room on the card' } }, other: { waits: { reason: 'leaving', card: 1, next: 'c3', since: 990 } },"
        " lanes: [lane({ state: 'draining', next: 'c3', since: 990 })] }",
        ("busy", f"{STANDS_RU} {FAILED_RU} {IF_RU} Старт ≈25 с.", f"{FAILED_RU} {IF_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {FAILED_EN} {IF_EN} A start takes ≈25 s.", f"{FAILED_EN} {IF_EN} A start takes ≈25 s."),
        "карту отдают третьей модели, а не этой: полосы нет, слова прежние"),

    row("failed_and_nothing_else_said", "{ mine: { goes: { card: 1, reason: 'on' }, waits: { reason: 'failed', error: 'no room on the card' } }, lanes: [lane({ holders: [holder('c2')] })] }",
        ("unsaid", FAILED_RU, FAILED_RU), ("unsaid", FAILED_EN, FAILED_EN),
        "группа говорит «на карте», машина — «не работает», прошлый сбой держится: страница называет причину, а не молчит"),

    ("it_comes_whatever_becomes_of_the_message", "",
     """[false, true].map((loading) => [["draining", "draining"], ["starting", "starting"], ["failed", "draining"], ["failed", "starting"], ["failed", "steady"]].map(([reason, state]) =>
        talkOf({ mine: { goes: { card: 1, reason: "on" }, waits: { reason, card: 1, error: "E" } }, lanes: [lane({ state, next: state === "steady" ? null : "c2", since: 990 })] }, { loading }).comes))""",
     "[[false, false, false, false, false], [false, true, false, true, true]]",
     "«Отменить» обещает, что модель всё равно встанет, только когда её процесс уже загружается: пока карта освобождается или старт ждёт памяти, Караван снимает старт вместе"
     " с сообщением. После прошлого сбоя — то же самое"),

    row("no_proxy", "{ state: 'no-proxy', mine: { queue: null, waits: null }, lanes: [lane({ state: 'no-proxy' })] }",
        ("quiet", "Общий вход Каравана молчит, модели сейчас не меняются.", "Общий вход Каравана молчит, модели сейчас не меняются."),
        ("quiet", "The caravan's common entry is silent: no model changes now.", "The caravan's common entry is silent: no model changes now."),
        "прокси молчит: сообщение ждёт, полосы нет, причина названа"),

    row("silent_machine", "{ mine: { waits: { reason: 'no-room', card: 1 } } }",
        ("silent", "Машина не на связи, модели на ней сейчас не меняются.", "Машина не на связи, модели на ней сейчас не меняются."),
        ("silent", "The machine does not answer: no model on it changes now.", "The machine does not answer: no model on it changes now."),
        "машина не на связи (правка 4): правило ничего не решает, и полоса старого отчёта не рисуется", "{ silent: true }"),

    row("unknown_reason", "{ mine: { goes: { card: 1, reason: 'teleport' } } }",
        ("unsaid", "", ""), ("unsaid", "", ""),
        "незнакомое слово контроллера: поле открыто, а придуманных слов нет"),

    ("no_talk_of_its_own", "",
     '''(() => { const of = (over, id = "c2") => { const g = groupOf(over); return OnDemandTalk.of(g, g.member(id)); };
        return [of({ on: false }), of({ on: null }), of({ mine: { gone: "no such assembly" } }), of({}, "c9"), OnDemandTalk.of(null, null),
                of({ unreadable: "does not read" })]; })()''',
     "[null, null, null, null, null, null]",
     "группа выключена, контроллер до выключателя, исчезнувшая сборка, сборка вне группы, группа не читается: разговор остаётся прежним (Т10)"),

    ("pair_of_cards", "",
     '''await (async () => { await I.setLang("ru"); try {
        const shown = { cards: [0, 1], mine: { goes: { card: 1, reason: "busy" }, cardFit: { takes: [1], pair: [1, 0], refused: [] } },
          third: { goes: { card: 0, reason: "on" } }, lanes: [lane({ card: 0, holders: [holder("c3")] }), lane()] };
        return seenIn(talkOf(shown).html()); } finally { await I.setLang("en"); } })()''',
     json.dumps("Модель стоит. Напишите ей, и Караван сам поставит её на GPU 1, 0. Сейчас на GPU 1, 0: gemma-5-31B, Qwen4-35B-A3B-Basalt."
                " Они закончат свои ответы и освободят место. Старт ≈25 с.", ensure_ascii=False),
     "модель на двух картах: названы обе карты в порядке модели и обе сборки, которые их держат"),

    ("pairs_are_cleared_without_figures", "",
     '''await (async () => { await I.setLang("ru"); const old = { lastRun: { ...RUN, state: "stale" } }; try {
        const two = talkOf({ cards: [0, 1], mine: { goes: { card: 1, reason: "busy" }, cardFit: { takes: [1], pair: [1, 0], refused: [] }, ...old }, other: old,
          third: { goes: { card: 0, reason: "on" }, ...old }, lanes: [lane({ card: 0, holders: [holder("c3")] }), lane()] });
        const beside = talkOf({ cards: [0, 1], other: { cardFit: { takes: [1], pair: [1, 0], refused: [] }, ...old }, mine: old });
        return [two, beside].map((talk) => seenIn(talk.html()).split(". ").slice(2).join(". ")); } finally { await I.setLang("en"); } })()''',
     json.dumps(["Сейчас на GPU 1, 0: gemma-5-31B, Qwen4-35B-A3B-Basalt. Они закончат свои ответы и освободят место. До изменений старт занимал ≈25 с.",
                 f"{GIVES_RU} До изменений старт занимал ≈25 с."], ensure_ascii=False),
     "модели двух карт правило освобождает место и без замеров (`release_for_pair`): ждёт она сама или стоит на картах — обещание верно, слов «останется» и «рядом» нет"),

    ("a_group_of_two_cards", "",
     '''await both2({ cards: [0, 1], mine: { cardFit: { takes: [1, 0], refused: [] }, goes: { card: 0, reason: "busy" } }, other: { lastRun: { ...RUN, state: "stale" }, goes: { card: 0, reason: "on" } },
        third: { goes: { card: 1, reason: "on" } }, lanes: [lane({ card: 0 }), lane({ card: 1, holders: [holder("c3")] })] },
      { cards: [0, 1], mine: { cardFit: { takes: [1, 0], refused: [] }, goes: { card: 1, reason: "busy" } }, third: { goes: { card: 1, reason: "on" } },
        lanes: [lane({ card: 0, holders: [] }), lane({ card: 1, holders: [holder("c3")] })], heldBy: [{ cellId: "c7", name: "L", cards: [0] }] },
      { cards: [0, 1], third: { goes: { card: 1, reason: "on" } }, lanes: [lane({ card: 0 }), lane({ card: 1, holders: [holder("c3")] })] })''',
     json.dumps(["Модель стоит. Напишите ей, и Караван сам поставит её на карту. Сейчас на GPU 0, 1: Qwen4-35B-A3B-Basalt, gemma-5-31B."
                 f" {CHANGED_RU} {STOP_IF_RU} Старт ≈25 с.", *[f"{STANDS_RU} {IF_RU.replace(QWEN, 'gemma-5-31B')} Старт ≈25 с."] * 2], ensure_ascii=False),
     "группа из двух карт, модель берут обе: правило освободит любую, и страница не называет одну. Карта, которую держит сборка вне группы или которая модель не берёт, не в счёт"),

    ("figures_for_the_chat", "",
     '''(() => { const of = (waits, reason = "busy", page = {}, more = {}) => { const one = talkOf({ mine: { goes: { card: 1, reason }, waits, ...more } }, page); return [one.state, one.loads, one.comes]; };
        return { busy: of({ reason: "no-room", card: 1 }), draining: of({ reason: "draining", card: 1, holder: "c1" }, "on"), starting: of({ reason: "starting", card: 1, since: 990 }, "on"),
          itsProcess: of({ reason: "starting", card: 1, since: 990 }, "on", { loading: true }), silent: of({ reason: "starting", card: 1, since: 990 }, "on", { loading: true, silent: true }),
          twoCards: of({ reason: "starting", card: 1, since: 990 }, "on", { loading: true }, { cardFit: { takes: [1], pair: [1, 0], refused: [] } }),
          byHand: of(null, "on", { loading: true }), letGo: of(null, "on"), answers: of(null, "on", { running: true }), leaving: of({ reason: "leaving", card: 1, next: "c3" }, "on"), free: of({ reason: "free", card: 1 }, "free") }; })()''',
     '''{"busy": ["busy", false, false], "draining": ["busy", false, false], "starting": ["starting", true, false], "itsProcess": ["starting", true, true], "silent": ["silent", false, false],
        "twoCards": ["starting", true, false], "byHand": ["loading", true, true], "letGo": ["unsaid", false, false],
        "answers": ["on", false, false], "leaving": ["leaving", false, false], "free": ["free", false, false]}''',
     "«встаёт на карту» — пока карта за ней; «после «Отменить» она всё равно встанет» — когда загружается её процесс, кто бы его ни запустил. Модель двух карт Караван снимает и тогда,"
     " а молчащая машина говорит старое"),

    ("box_and_its_hooks", "",
     '''(() => { const one = (talk) => { const [box] = parse(talk.html()); return [box.tag, box.getAttribute("data-t"), box.getAttribute("data-t-state"), box.children.map((x) => x.tag), box.getAttribute("role")]; };
        const strip = parse(talkOf({ mine: { waits: { reason: "no-room", card: 1 } } }).waitHtml())[0]; const line = parse(talkOf().waitHtml())[0];
        return { busy: one(talkOf()), held: one(talkOf({ mine: { goes: { card: null, reason: "held" } }, heldBy: [{ cellId: "c7", name: "L", cards: [1] }] })),
          strip: [strip.getAttribute("data-t"), strip.getAttribute("data-t-state"), strip.getAttribute("aria-label")],
          line: [line.tag, line.getAttribute("data-t")], nobodys: talkOf({ mine: { goes: { card: 1, reason: "on" } } }, { running: true }).html() }; })()''',
     '''{"busy": ["div", "cell-chat-over", "busy", ["strong", "span"], null], "held": ["div", "cell-chat-over", "held", ["strong", "span"], null],
        "strip": ["pb-swap", "answer", "Swap on GPU 1 \\u00b7 after Qwen4-35B-A3B-Basalt answers and 10 s of quiet"], "line": ["p", "cell-chat-why"], "nobodys": ""}''',
     "слова над полем — один блок с состоянием в `data-t-state`, без `role`: он меняется сам, и диктор его не перебивает. Полоса — `pb-swap` «Маршрутизации»"),

    ("names_are_written_as_text", "",
     '''(() => { const talk = talkOf({ other: { name: "<b>x</b>" }, mine: { waits: { reason: "failed", error: "<i>y</i>" } } }); return [talk.html().includes("<b>"), talk.html().includes("<i>"), seenIn(talk.html()).includes("<b>x</b>")]; })()''',
     "[false, false, true]", "имя модели и слова движка пишутся текстом, а не разметкой"),

    ("six_languages", "",
     '''await (async () => { const states = [{}, { mine: { goes: { card: 1, reason: "free" } } }, { mine: { goes: { card: 1, reason: "on" } } },
          { mine: { goes: { card: 1, reason: "on" }, waits: { reason: "starting", card: 1, since: 990 } } }, { mine: { goes: { card: 1, reason: "on" }, waits: { reason: "leaving", card: 1, next: "c3" } } },
          { mine: { goes: { card: null, reason: "held" } }, heldBy: [{ cellId: "c7", name: "L", cards: [1] }] },
          { mine: { goes: { card: null, reason: "none" }, cardFit: { takes: [], needMiB: 30720, refused: [{ card: 1, reason: "small", totalMiB: 24576 }] } } },
          { mine: { goes: { card: null, reason: "failed" }, waits: { reason: "failed", error: "E" } } }, { state: "no-proxy" },
          { mine: { waits: { reason: "no-room", card: 1 } } }, { other: { lastRun: { ...RUN, state: "stale" } } }, { other: { lastRun: { state: "unmeasured" } } },
          { mine: { lastRun: { ...RUN, state: "stale" } } }, { mine: { lastRun: { state: "unmeasured" } } }, { mine: { lastRun: { ...RUN, vramMiB: [], ramMiB: null } } },
          { lanes: [lane({ holders: [holder("c1"), holder("c3")] })] }];
        const words = {};
        for (const { code } of D.LANGS) { await I.setLang(code); words[code] = states.map((shown) => seenIn(talkOf(shown, { loading: true }).html())); }
        await I.setLang("en");
        const same = Object.entries(words).flatMap(([code, list]) => code === "en" ? [] : list.filter((said, at) => !said || said === words.en[at]).map(() => code));
        return [Object.keys(words).length, same]; })()''',
     "[6, []]", "в каждом из 6 языков у каждого состояния свои слова: пустых и английских нет"),
]

if __name__ == "__main__":
    sys.exit(js_run("test_js_on_demand_talk", "_probe_on_demand_talk.mjs", PREAMBLE, PINS))
