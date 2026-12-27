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
/** The assembly written to waits, and there is no room beside whoever is on the card. */
const NO_ROOM = { waits: { reason: "no-room", card: 1, expectSeconds: 24.6 }, queue: { ...QUEUE, waiting: 1, waitingSince: 900 } };
/** The assembly written to waits its turn: there is room for its start, and too little for both of them at work (issue #761). */
const AT_WORK = { waits: { reason: "at-work", card: 1, expectSeconds: 24.6, lacks: [{ of: "card", needMiB: 16882, leftMiB: 16706 }], beside: ["c1"] }, queue: NO_ROOM.queue };
/** What the controller says of the busy card for the one written to (`place`, issue #751: `Place::json`, rust/crates/admin/src/fleet/on_demand/place.rs): who
 *  leaves it, `ids`, or why nobody does. */
const leaves = (...ids) => ({ place: { card: 1, leaves: ids.map((cellId) => ({ cellId, at: 1010 })), at: ids.length ? 1010 : null, why: null, alone: false } });
const alone = (...ids) => ({ place: { ...leaves(...ids).place, alone: true } });
const nobody = (why, cells) => ({ place: { card: 1, leaves: [], at: null, why, alone: false, ...(cells ? { cells } : {}) } });
/** Nobody leaves, and the controller says of what memory there stays too little (#755), without `ids`. */
const RAM = { of: "ram", needMiB: 36864, leftMiB: 34816 }, CARD = { of: "card", needMiB: 31232, leftMiB: 24576 };
const lacking = (lacks, ...ids) => ({ place: { ...nobody("no-room").place, lacks, without: ids }, waits: { ...NO_ROOM.waits, lacks, without: ids }, queue: NO_ROOM.queue });
const cell = (cellId, name, over = {}) => ({ cellId, output: "mm:" + cellId, name, mark: "held", lastRun: RUN, queue: QUEUE, waits: null,
  goes: { card: 1, reason: "busy" }, cardFit: { by: "lastRun", takes: [1], refused: [], needMiB: 20480, words: "" }, ...over });
const holder = (cellId, since = 800) => ({ cellId, since });
const lane = (over = {}) => ({ card: 1, state: "steady", holders: [holder("c1")], next: null, since: null, ...over });
/** The group, its assembly written to (`mine`), the one on the card (`other`), the third (`third`) and the card's lane. The one on the card leaves it for the
 *  one written to, unless `mine` says otherwise; of a card that is not busy the controller says no `place`. */
const groupOf = ({ mine = {}, other = {}, third = {}, lanes = [lane()], state = "steady", ...over } = {}) => new OnDemandGroup({
  id: "g1a2b3c4d", hostId: "hotel", on: true, cards: [1], sliceMinutes: 2, waitSeconds: 10, createdAt: 1, heldBy: [],
  cells: [cell("c1", "Qwen4-35B-A3B-Basalt", { mark: "open", goes: { card: 1, reason: "on" }, queue: { ...QUEUE, running: 1, lastDoneAt: 990 }, ...other }),
          cell("c2", "Qwen3.8-Flash-Next-Basalt", { ...((mine.goes?.reason ?? "busy") === "busy" ? leaves("c1") : {}), ...mine }), cell("c3", "gemma-5-31B", third)],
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
#: A check of the nominations has its card, with passes that are not its own (#778).
CHECK_RU = "Сейчас на карте идёт проверка этой модели. Проверка уступит место вашему сообщению и продолжится потом."
CHECK_EN = "A check of this model is on the card now. The check gives way to your message and goes on later."
#: Who is on the card, and what becomes of it: the controller has weighed them, and says who leaves (issue #751).
ON_RU, ON_EN = "Сейчас на карте Qwen4-35B-A3B-Basalt.", "Qwen4-35B-A3B-Basalt is on the card now."
GIVES_RU = f"{ON_RU} Она закончит свои ответы и уступит карту."
GIVES_EN = f"{ON_EN} It finishes its answers and gives the card up."
FITS_RU, FITS_EN = "Места хватит и для этой модели.", "There is room for this model too."
#: Two are there.
QWEN = "Qwen4-35B-A3B-Basalt"
MANY_RU, MANY_EN = f"Сейчас на GPU 1: {QWEN}, gemma-5-31B.", f"On GPU 1 now: {QWEN}, gemma-5-31B."
ALL_RU, ALL_EN = "Они закончат свои ответы и освободят место.", "They finish their answers and make room."
OFF_RU, OFF_EN = "Караван снимет {names}, когда закончатся ответы.", "The caravan takes {names} off once the answers end."
#: The room is not enough with all of them gone, and the rule moves nobody.
KEEPS_RU = "Караван её не снимет: даже без неё этой модели не хватит памяти карты или ОЗУ машины."
KEEPS_EN = "The caravan does not take it off: even without it, the memory of the card or the RAM of the machine is not enough for this model."
KEEPS_ALL_RU = "Караван никого не снимет: места, которое он может освободить, этой модели не хватит."
KEEPS_ALL_EN = "The caravan takes none of them off: the room it can make is not enough for this model."
#: The same where the controller says which memory it is (#755): what this model needs of it, and what there would be without those there.
LACK_RAM_RU, LACK_RAM_EN = "нужно 36 ГиБ ОЗУ, без {names} будет 34", "needs 36 GiB of RAM, without {names} there would be 34"
LACK_CARD_RU, LACK_CARD_EN = "нужно 30,5 ГиБ на GPU 1, без {names} будет 24", "needs 30.5 GiB on GPU 1, without {names} there would be 24"
KEEPS_LACK_RU, KEEPS_LACK_EN = "Караван её не снимет: этой модели {lacks}.", "The caravan does not take it off: this model {lacks}."
KEEPS_ALL_LACK_RU, KEEPS_ALL_LACK_EN = "Караван никого не снимет: этой модели {lacks}.", "The caravan takes none of them off: this model {lacks}."
ANOTHER_RU, ANOTHER_EN = "Остановите другую модель на этой машине.", "Stop another model on this machine."
CANCEL_RU, CANCEL_EN = "Отмените сообщение или остановите другую модель на этой машине.", "Cancel the message, or stop another model on this machine."
#: The one the rule never takes off, and what a person does about it.
UNKNOWN_RU = "{name} останется на карте: Караван не знает, сколько памяти она держит, и сам её не снимет. Остановите её."
UNKNOWN_EN = "{name} stays on the card: the caravan does not know how much memory it holds, and does not take it off itself. Stop it."
#: Nobody knows what the one written to needs: everybody leaves the card first.
ALONE_RU = "Сколько памяти нужно этой модели, не измеряли: {why}. Поэтому Караван сначала снимет {names}, а потом запустит эту модель."
ALONE_EN = "How much memory this model needs was not measured: {why}. So the caravan first takes {names} off, and then starts this model."
#: It did not start on a card given to it alone: nobody leaves for it again with these settings.
BARRED_RU = "Караван больше не снимает ради неё другие модели. Поменяйте её настройки или выключите и включите группу."
BARRED_EN = "The caravan takes no other model off for it any more. Change its settings, or switch the group off and on."
#: The strip of one that leaves once its answers end, and of two.
STRIP_RU = f"Перестановка на GPU 1 · после ответа {QWEN} и 10 с тишины отрезок 2:00 прошёл ответ {QWEN} загрузка ≈25 с"
STRIP_EN = f"Swap on GPU 1 · after {QWEN} answers and 10 s of quiet slice of 2:00 over {QWEN} answers loading ≈25 s"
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

    row("unreported", "{ mine: { goes: { card: 1, reason: 'unreported' }, waits: { card: 1, reason: 'unreported' } } }",
        ("unreported", "машина не называет GPU 1", "машина не называет GPU 1"),
        ("unreported", "the machine does not name GPU 1", "the machine does not name GPU 1"),
        "«unreported»: причина и номер карты видны над полем и под сообщением"),

    row("free", "{ mine: { goes: { card: 1, reason: 'free' } }, lanes: [lane({ holders: [] })] }",
        ("free", f"{STANDS_RU} Карта свободна. Старт ≈25 с.", "Карта свободна. Старт ≈25 с."),
        ("free", f"{STANDS_EN} The card is free. A start takes ≈25 s.", "The card is free. A start takes ≈25 s."),
        "«free»: карта свободна, назван прошлый старт. Слова «напишите ей» под отправленным сообщением не стоят"),

    row("free_waits", "{ mine: { goes: { card: 1, reason: 'free' }, waits: { reason: 'free', card: 1, expectSeconds: 24.6 } }, lanes: [lane({ holders: [] })] }",
        ("free", f"{STANDS_RU} Карта свободна. Старт ≈25 с.", "на карте есть место: старт займёт ≈25 с"),
        ("free", f"{STANDS_EN} The card is free. A start takes ≈25 s.", "there is room on the card: a start takes ≈25 s"),
        "«free», сообщение ждёт старта ближайшей секунды: слова очереди «Маршрутизации»"),

    row("checked", "{ mine: { check: { passes: 3 }, goes: { card: 1, reason: 'free' } }, lanes: [lane({ holders: [holder('c2')] })] }",
        ("checked", f"{CHECK_RU} Старт ≈25 с.", f"{CHECK_RU} Старт ≈25 с."), ("checked", f"{CHECK_EN} A start takes ≈25 s.", f"{CHECK_EN} A start takes ≈25 s."),
        "на карте идёт проверка номинаций со своим числом повторов (#778): машина говорит «работает», но писать надо сохранённой сборке, и её старт ещё впереди", "{ running: true }"),

    row("checked_with_no_loop", "{ mine: { check: { passes: 0 }, goes: { card: 1, reason: 'free' } }, lanes: [lane({ holders: [holder('c2')] })] }",
        ("checked", f"{CHECK_RU} Старт ≈25 с.", f"{CHECK_RU} Старт ≈25 с."), ("checked", f"{CHECK_EN} A start takes ≈25 s.", f"{CHECK_EN} A start takes ≈25 s."),
        "проверка без повторов сборки, у которой они сохранены: 0 — тоже чужое число", "{ running: true }"),

    row("checked_by_nobody_knows_how_many", "{ mine: { check: { passes: null, unsure: true }, goes: { card: 1, reason: 'free' } }, lanes: [lane({ holders: [holder('c2')] })] }",
        ("checked", f"{CHECK_RU} Старт ≈25 с.", f"{CHECK_RU} Старт ≈25 с."), ("checked", f"{CHECK_EN} A start takes ≈25 s.", f"{CHECK_EN} A start takes ≈25 s."),
        "машина перезагрузилась под проверкой, и числа повторов никто не знает: модель отвечает только проверке, а не всем (#787)", "{ running: true }"),

    row("checked_as_it_is_saved", "{ mine: { mark: 'open', check: { passes: null }, goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c2')] })] }",
        ("on", "", ""), ("on", "", ""),
        "проверка спрашивает модель, какой она сохранена: модель отвечает всем, и говорить над полем нечего", "{ running: true }"),

    row("busy", "{ }",
        ("busy", f"{STANDS_RU} {GIVES_RU} Старт ≈25 с.", f"{GIVES_RU} Старт ≈25 с."), ("busy", f"{STANDS_EN} {GIVES_EN} A start takes ≈25 s.", f"{GIVES_EN} A start takes ≈25 s."),
        "«busy»: места рядом нет, и контроллер говорит, что прежняя уйдёт (`place.leaves`, #751) — до сообщения тоже. До правки страница этого не знала и писала «если рядом не хватит"
        " места»"),

    row("busy_nothing_promised_yet", "{ mine: { place: null } }",
        ("busy", f"{STANDS_RU} {ON_RU} Старт ≈25 с.", f"{ON_RU} Старт ≈25 с."), ("busy", f"{STANDS_EN} {ON_EN} A start takes ≈25 s.", f"{ON_EN} A start takes ≈25 s."),
        "модель на карте только что загрузилась, и цифры машины ещё старые (`place: null`): страница называет её и ничего не обещает"),

    row("busy_fits_beside", "{ mine: { ...leaves(), waits: { reason: 'free', card: 1, expectSeconds: 24.6 } } }",
        ("busy", f"{STANDS_RU} {ON_RU} {FITS_RU} Старт ≈25 с.", "на карте есть место: старт займёт ≈25 с"),
        ("busy", f"{STANDS_EN} {ON_EN} {FITS_EN} A start takes ≈25 s.", "there is room on the card: a start takes ≈25 s"),
        "модель помещается рядом по замеру (`Join`): прежняя остаётся, и страница так и говорит"),

    row("busy_no_room", "{ mine: NO_ROOM }",
        ("busy", f"{STANDS_RU} {GIVES_RU} Старт ≈25 с.", STRIP_RU), ("busy", f"{STANDS_EN} {GIVES_EN} A start takes ≈25 s.", STRIP_EN),
        "«busy» + «no-room»: полоса макета, состояние 2, той же функцией, что на «Маршрутизации»"),

    row("busy_at_work", "{ mine: AT_WORK }",
        ("busy", f"{STANDS_RU} {GIVES_RU} Старт ≈25 с.", STRIP_RU), ("busy", f"{STANDS_EN} {GIVES_EN} A start takes ≈25 s.", STRIP_EN),
        "#761: для старта места хватает, в работе обеим — нет. Прежняя уступит карту так же, и полоса та же"),

    row("busy_at_work_nothing_promised_yet", "{ mine: { ...AT_WORK, place: null } }",
        ("busy", f"{STANDS_RU} {ON_RU} Старт ≈25 с.", f"ждёт своей очереди: в работе ей нужно 16,5 ГиБ на GPU 1, рядом с {QWEN} останется 16,3"),
        ("busy", f"{STANDS_EN} {ON_EN} A start takes ≈25 s.", f"waits its turn: at work it needs 16.5 GiB on GPU 1, beside {QWEN} there would be 16.3"),
        "#761: полосы ещё нет — под сообщением строка очереди. Она называет очередь и числа, а не «не осталось места»"),

    row("busy_draining", "{ mine: { goes: { card: 1, reason: 'on' }, waits: { reason: 'draining', card: 1, holder: 'c1', since: 990, why: 'no-room', expectSeconds: 24.6 } },"
        " lanes: [lane({ state: 'draining', next: 'c2', since: 990 })] }",
        ("busy", f"{STANDS_RU} {GIVES_RU} Старт ≈25 с.",
         "Перестановка на GPU 1 · после ответа Qwen4-35B-A3B-Basalt отрезок 2:00 прошёл ответ Qwen4-35B-A3B-Basalt загрузка ≈25 с"),
        ("busy", f"{STANDS_EN} {GIVES_EN} A start takes ≈25 s.",
         "Swap on GPU 1 · after Qwen4-35B-A3B-Basalt answers slice of 2:00 over Qwen4-35B-A3B-Basalt answers loading ≈25 s"),
        "«draining»: карта уже обещана этой модели, а прежняя ещё отвечает — модель стоит, слово «встаёт» было бы неправдой"),

    row("busy_behind", "{ mine: { waits: { reason: 'behind', first: 'c3' } }, third: { waits: { reason: 'no-room', card: 1 } } }",
        ("busy", f"{STANDS_RU} {GIVES_RU} Старт ≈25 с.", "уступает очередь: gemma-5-31B ждёт дольше"),
        ("busy", f"{STANDS_EN} {GIVES_EN} A start takes ≈25 s.", "waits its turn behind gemma-5-31B"),
        "«behind»: полосы нет, строка называет, кто ждёт дольше"),

    row("busy_many", "{ mine: leaves('c3', 'c1'), third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} {MANY_RU} {ALL_RU} Старт ≈25 с.", f"{MANY_RU} {ALL_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {MANY_EN} {ALL_EN} A start takes ≈25 s.", f"{MANY_EN} {ALL_EN} A start takes ≈25 s."),
        "на карте две модели группы, и уйти должны обе (#751, уточнение 6): названы обе. До правки: «Караван снимет не больше одной из них»"),

    row("busy_many_one_leaves", "{ mine: { ...NO_ROOM, ...leaves('c3') }, third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} {MANY_RU} {OFF_RU.format(names='gemma-5-31B')} Старт ≈25 с.", STRIP_RU.replace(QWEN, "gemma-5-31B")),
        ("busy", f"{STANDS_EN} {MANY_EN} {OFF_EN.format(names='gemma-5-31B')} A start takes ≈25 s.", STRIP_EN.replace(QWEN, "gemma-5-31B")),
        "хватает ухода одной — названа она: и словами над полем, и полосой"),

    row("busy_many_and_room_beside", "{ mine: leaves(), third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} {MANY_RU} {FITS_RU} Старт ≈25 с.", f"{MANY_RU} {FITS_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {MANY_EN} {FITS_EN} A start takes ≈25 s.", f"{MANY_EN} {FITS_EN} A start takes ≈25 s."),
        "места хватает рядом с обеими: никто не уходит"),

    row("busy_many_no_room", "{ mine: { ...NO_ROOM, ...leaves('c3', 'c1') }, third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} {MANY_RU} {ALL_RU} Старт ≈25 с.",
         f"Перестановка на GPU 1 · после ответов gemma-5-31B, {QWEN} и 10 с тишины отрезок 2:00 прошёл ответы gemma-5-31B, {QWEN} загрузка ≈25 с"),
        ("busy", f"{STANDS_EN} {MANY_EN} {ALL_EN} A start takes ≈25 s.",
         f"Swap on GPU 1 · after gemma-5-31B, {QWEN} answer and 10 s of quiet slice of 2:00 over gemma-5-31B, {QWEN} answer loading ≈25 s"),
        "та же полоса, что на «Маршрутизации»: имена обеих"),

    row("busy_many_draining", "{ mine: { goes: { card: 1, reason: 'on' }, waits: { reason: 'draining', card: 1, holder: 'c3', holders: ['c3', 'c1'], since: 990, why: 'no-room', expectSeconds: 24.6 } },"
        " third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ state: 'draining', holders: [holder('c1'), holder('c3')], next: 'c2', since: 990 })] }",
        ("busy", f"{STANDS_RU} {MANY_RU} {ALL_RU} Старт ≈25 с.",
         f"Перестановка на GPU 1 · после ответов gemma-5-31B, {QWEN} отрезок 2:00 прошёл ответы gemma-5-31B, {QWEN} загрузка ≈25 с"),
        ("busy", f"{STANDS_EN} {MANY_EN} {ALL_EN} A start takes ≈25 s.",
         f"Swap on GPU 1 · after gemma-5-31B, {QWEN} answer slice of 2:00 over gemma-5-31B, {QWEN} answer loading ≈25 s"),
        "контроллер уже решил: обе доводят ответы (`waits.holders`)"),

    # ─────────────────────────────── the room is not enough with everybody gone, and the rule moves nobody
    row("stuck", "{ mine: { ...NO_ROOM, ...nobody('no-room') } }",
        ("stuck", f"Модель стоит. {ON_RU} {KEEPS_RU} {ANOTHER_RU} Старт ≈25 с.", f"{ON_RU} {KEEPS_RU} {CANCEL_RU} Старт ≈25 с."),
        ("stuck", f"The model is stopped. {ON_EN} {KEEPS_EN} {ANOTHER_EN} A start takes ≈25 s.", f"{ON_EN} {KEEPS_EN} {CANCEL_EN} A start takes ≈25 s."),
        "места мало и без той, что на карте: говорит контроллер (`place.why`), и ждать нечего. Над полем и под сообщением — правда, а не «уступит карту» и не «на GPU 1 не осталось"
        " места»: не хватать может и ОЗУ. Над полем нет «напишите ей, и Караван сам поставит» и «отмените сообщение»: человек его ещё не отправил"),

    row("stuck_many", "{ mine: { ...NO_ROOM, ...nobody('no-room') }, third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("stuck", f"Модель стоит. {MANY_RU} {KEEPS_ALL_RU} {ANOTHER_RU} Старт ≈25 с.", f"{MANY_RU} {KEEPS_ALL_RU} {CANCEL_RU} Старт ≈25 с."),
        ("stuck", f"The model is stopped. {MANY_EN} {KEEPS_ALL_EN} {ANOTHER_EN} A start takes ≈25 s.", f"{MANY_EN} {KEEPS_ALL_EN} {CANCEL_EN} A start takes ≈25 s."),
        "то же, когда на карте несколько моделей: мало и без всех"),

    row("stuck_by_ram", "{ mine: lacking([RAM], 'c1') }",
        ("stuck", f"Модель стоит. {ON_RU} {KEEPS_LACK_RU.format(lacks=LACK_RAM_RU.format(names=QWEN))} {ANOTHER_RU} Старт ≈25 с.",
         f"{ON_RU} {KEEPS_LACK_RU.format(lacks=LACK_RAM_RU.format(names=QWEN))} {CANCEL_RU} Старт ≈25 с."),
        ("stuck", f"The model is stopped. {ON_EN} {KEEPS_LACK_EN.format(lacks=LACK_RAM_EN.format(names=QWEN))} {ANOTHER_EN} A start takes ≈25 s.",
         f"{ON_EN} {KEEPS_LACK_EN.format(lacks=LACK_RAM_EN.format(names=QWEN))} {CANCEL_EN} A start takes ≈25 s."),
        "#755: не хватает ОЗУ машины — названа она, с двумя числами, а не «памяти карты или ОЗУ». Слова те же, что в строке очереди на «Маршрутизации»"),

    row("stuck_by_the_card", "{ mine: lacking([CARD], 'c1') }",
        ("stuck", f"Модель стоит. {ON_RU} {KEEPS_LACK_RU.format(lacks=LACK_CARD_RU.format(names=QWEN))} {ANOTHER_RU} Старт ≈25 с.",
         f"{ON_RU} {KEEPS_LACK_RU.format(lacks=LACK_CARD_RU.format(names=QWEN))} {CANCEL_RU} Старт ≈25 с."),
        ("stuck", f"The model is stopped. {ON_EN} {KEEPS_LACK_EN.format(lacks=LACK_CARD_EN.format(names=QWEN))} {ANOTHER_EN} A start takes ≈25 s.",
         f"{ON_EN} {KEEPS_LACK_EN.format(lacks=LACK_CARD_EN.format(names=QWEN))} {CANCEL_EN} A start takes ≈25 s."),
        "#755: не хватает памяти карты — названа карта"),

    row("stuck_many_by_both", "{ mine: lacking([RAM, CARD], 'c1', 'c3'), third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("stuck", f"Модель стоит. {MANY_RU} {KEEPS_ALL_LACK_RU.format(lacks='; '.join([LACK_RAM_RU, LACK_CARD_RU]).format(names=f'{QWEN}, gemma-5-31B'))} {ANOTHER_RU} Старт ≈25 с.",
         f"{MANY_RU} {KEEPS_ALL_LACK_RU.format(lacks='; '.join([LACK_RAM_RU, LACK_CARD_RU]).format(names=f'{QWEN}, gemma-5-31B'))} {CANCEL_RU} Старт ≈25 с."),
        ("stuck", f"The model is stopped. {MANY_EN} {KEEPS_ALL_LACK_EN.format(lacks='; '.join([LACK_RAM_EN, LACK_CARD_EN]).format(names=f'{QWEN}, gemma-5-31B'))} {ANOTHER_EN} A start takes ≈25 s.",
         f"{MANY_EN} {KEEPS_ALL_LACK_EN.format(lacks='; '.join([LACK_RAM_EN, LACK_CARD_EN]).format(names=f'{QWEN}, gemma-5-31B'))} {CANCEL_EN} A start takes ≈25 s."),
        "#755: мало обеих, на карте две модели — названы обе памяти и обе модели"),

    row("busy_by_ram_the_strip_cannot_say", "{ mine: { waits: { reason: 'no-room', card: 1, lacks: [{ of: 'ram' }] }, queue: NO_ROOM.queue, place: null } }",
        ("busy", f"{STANDS_RU} {ON_RU} Старт ≈25 с.", "ждёт: машине не хватает ОЗУ"), ("busy", f"{STANDS_EN} {ON_EN} A start takes ≈25 s.", "waits: the machine is short of RAM"),
        "#755: полосы нет, под сообщением — строка очереди. Она тоже называет ОЗУ, а не карту"),

    ("the_strip_and_the_words_change_places", "",
     """await (async () => { await I.setLang("ru"); try { return [leaves("c1"), nobody("no-room"), { place: null }].map((place) => { const talk = talkOf({ mine: { ...NO_ROOM, ...place } });
        const [over, wait] = [seenIn(talk.html()), seenIn(talk.waitHtml())];
        return [wait.startsWith("Перестановка на GPU 1"), wait.includes("её не снимет"), over.includes("уступит карту"), over.includes("её не снимет")]; }); }
        finally { await I.setLang("en"); } })()""",
     "[[true, false, true, false], [false, true, false, true], [false, false, false, false]]",
     "пункт 3: полоса и слова «не снимет» меняются местами в одной перерисовке, над полем и под сообщением сразу: обе читают одно слово контроллера. Слова ещё нет — нет ни того, ни"
     " другого"),

    ("no_new_words_where_the_strip_is_gone_for_another_reason", "",
     """await (async () => { await I.setLang("ru"); try {
        const never = { mine: { ...NO_ROOM, ...nobody("no-room") } }, said = (talk) => [talk.state, talk.waitHtml().includes("pb-swap"), /не снимет: (даже|места)/.test(seenIn(talk.html()) + seenIn(talk.waitHtml()))];
        const g = groupOf(never);
        return { control: said(talkOf(never)), behind: said(talkOf({ mine: { waits: { reason: "behind", first: "c3" } } })), nobodyWaits: said(talkOf({})), failed: said(talkOf({ mine: { waits: { reason: "failed", error: "E" } } })),
          off: OnDemandTalk.of(groupOf({ ...never, on: false }), g.member("c2")), silent: said(talkOf(never, { silent: true })), noProxy: said(talkOf({ ...never, state: "no-proxy" })) }; }
        finally { await I.setLang("en"); } })()""",
     '''{"control": ["stuck", false, true], "behind": ["busy", false, false], "nobodyWaits": ["busy", false, false], "failed": ["busy", false, false], "off": null, "silent": ["silent", false, false],
        "noProxy": ["quiet", false, false]}''',
     "пункт 3: полосы нет по другой причине — очередь за другим, никто не ждёт, прошлый старт не вышел, группа выключена, машина или прокси молчит — слов «не снимет» нет"),

    # ─────────────────────────────── settings changed since a start (#751), and one that nobody measured
    row("changed_settings_give_the_card_up_as_any", "{ other: { lastRun: { ...RUN, state: 'stale' } }, mine: NO_ROOM }",
        ("busy", f"{STANDS_RU} {GIVES_RU} Старт ≈25 с.", STRIP_RU), ("busy", f"{STANDS_EN} {GIVES_EN} A start takes ≈25 s.", STRIP_EN),
        "#751, строка 6: настройки модели на карте изменили после запуска, и она уступает карту как любая. До правки: «её настройки изменили после запуска, и Караван сам её не снимет»"),

    row("stays_unmeasured", "{ other: { lastRun: { state: 'unmeasured' } }, mine: { ...NO_ROOM, ...nobody('unmeasured', ['c1']) } }",
        ("busy", f"{STANDS_RU} {UNKNOWN_RU.format(name=QWEN)} Старт ≈25 с.", f"{UNKNOWN_RU.format(name=QWEN)} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {UNKNOWN_EN.format(name=QWEN)} A start takes ≈25 s.", f"{UNKNOWN_EN.format(name=QWEN)} A start takes ≈25 s."),
        "#751, уточнение 12: замера нет совсем — такую не снимают, и под ожидающим сообщением стоит, кого остановить, а не только «на GPU 1 не осталось места»"),

    row("one_of_many_stays", "{ mine: nobody('unmeasured', ['c3']), third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} {MANY_RU} {UNKNOWN_RU.format(name='gemma-5-31B')} Старт ≈25 с.", f"{MANY_RU} {UNKNOWN_RU.format(name='gemma-5-31B')} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {MANY_EN} {UNKNOWN_EN.format(name='gemma-5-31B')} A start takes ≈25 s.", f"{MANY_EN} {UNKNOWN_EN.format(name='gemma-5-31B')} A start takes ≈25 s."),
        "на карте несколько моделей — названа та, которую Караван не снимет, хотя мешает и она"),

    row("both_stay", "{ mine: nobody('unmeasured', ['c1', 'c3']), third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} {MANY_RU} {UNKNOWN_RU.format(name=QWEN)} {UNKNOWN_RU.format(name='gemma-5-31B')} Старт ≈25 с.",
         f"{MANY_RU} {UNKNOWN_RU.format(name=QWEN)} {UNKNOWN_RU.format(name='gemma-5-31B')} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {MANY_EN} {UNKNOWN_EN.format(name=QWEN)} {UNKNOWN_EN.format(name='gemma-5-31B')} A start takes ≈25 s.",
         f"{MANY_EN} {UNKNOWN_EN.format(name=QWEN)} {UNKNOWN_EN.format(name='gemma-5-31B')} A start takes ≈25 s."),
        "не измерены обе: названа каждая"),

    row("not_yet_on_the_card", "{ mine: { place: null }, third: { lastRun: { state: 'unmeasured' } }, lanes: [lane({ state: 'starting', holders: [], next: 'c3', since: 990 })] }",
        ("busy", f"{STANDS_RU} {ON_RU.replace(QWEN, 'gemma-5-31B')} Старт ≈25 с.", f"{ON_RU.replace(QWEN, 'gemma-5-31B')} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {ON_EN.replace(QWEN, 'gemma-5-31B')} A start takes ≈25 s.", f"{ON_EN.replace(QWEN, 'gemma-5-31B')} A start takes ≈25 s."),
        "старт другой модели ещё идёт: её измерят, когда она встанет, и до того контроллер ничего не обещает"),

    row("gives_it_to_another", "{ mine: { place: null }, other: { waits: { reason: 'leaving', card: 1, next: 'c3' } }, lanes: [lane({ state: 'draining', next: 'c3', since: 990 })] }",
        ("busy", f"{STANDS_RU} {ON_RU} Старт ≈25 с.", f"{ON_RU} Старт ≈25 с."), ("busy", f"{STANDS_EN} {ON_EN} A start takes ≈25 s.", f"{ON_EN} A start takes ≈25 s."),
        "модель на карте уступает её третьей, а не этой: обещания нет"),

    row("goes_already", "{ other: { lastRun: { ...RUN, state: 'stale' } }, mine: { goes: { card: 1, reason: 'on' }, lastRun: { ...RUN, state: 'stale' },"
        " waits: { reason: 'draining', card: 1, holder: 'c1', since: 990, why: 'no-room' } }, lanes: [lane({ state: 'draining', next: 'c2', since: 990 })] }",
        ("busy", f"{STANDS_RU} {GIVES_RU} До изменений старт занимал ≈25 с.",
         "Перестановка на GPU 1 · после ответа Qwen4-35B-A3B-Basalt отрезок 2:00 прошёл ответ Qwen4-35B-A3B-Basalt загрузка: не измеряли"),
        ("busy", f"{STANDS_EN} {GIVES_EN} Before its changes a start took ≈25 s.",
         "Swap on GPU 1 · after Qwen4-35B-A3B-Basalt answers slice of 2:00 over Qwen4-35B-A3B-Basalt answers loading: not measured"),
        "перестановка уже решена, а настройки обеих сохранили во время неё: прежняя всё равно уходит, и обещание остаётся"),

    # ─────────────────────────────── nobody knows what the one written to needs (#751, point 7): everybody leaves the card first
    row("alone_changed", "{ mine: { ...alone('c1'), lastRun: { ...RUN, state: 'stale', healthSeconds: 42.6 } } }",
        ("busy", f"{STANDS_RU} {ALONE_RU.format(why='её настройки изменили', names=QWEN)} До изменений старт занимал ≈43 с.",
         f"{ALONE_RU.format(why='её настройки изменили', names=QWEN)} До изменений старт занимал ≈43 с."),
        ("busy", f"{STANDS_EN} {ALONE_EN.format(why='its settings were changed', names=QWEN)} Before its changes a start took ≈43 s.",
         f"{ALONE_EN.format(why='its settings were changed', names=QWEN)} Before its changes a start took ≈43 s."),
        "#751, строка 7: настройки этой модели изменили, и сколько ей нужно, не знает никто — Караван сначала снимет прежнюю. До правки: «запустит её рядом с …, и места может не хватить»."
        " Замер старых настроек назван прошлым"),

    row("alone_never_started", "{ mine: { ...NO_ROOM, ...alone('c1'), lastRun: { state: 'unmeasured' } } }",
        ("busy", f"{STANDS_RU} {ALONE_RU.format(why='удачного старта у неё ещё не было', names=QWEN)} Сколько займёт старт, не измеряли.", STRIP_RU.replace("загрузка ≈25 с", "загрузка: не измеряли")),
        ("busy", f"{STANDS_EN} {ALONE_EN.format(why='it has had no successful start yet', names=QWEN)} How long a start takes was not measured.", STRIP_EN.replace("loading ≈25 s", "loading: not measured")),
        "модель ещё не запускали: слова те же, причина другая. Сообщение ждёт — под ним полоса, как у любой"),

    row("alone_after_a_failure", "{ mine: { ...alone('c1'), lastRun: { state: 'unmeasured' }, waits: { reason: 'failed', error: 'out of memory' } } }",
        ("busy", f"{STANDS_RU} Прошлый старт не вышел: out of memory. {ALONE_RU.format(why='удачного старта у неё ещё не было', names=QWEN)} Сколько займёт старт, не измеряли.",
         f"Прошлый старт не вышел: out of memory. {ALONE_RU.format(why='удачного старта у неё ещё не было', names=QWEN)} Сколько займёт старт, не измеряли."),
        ("busy", f"{STANDS_EN} The last start failed: out of memory. {ALONE_EN.format(why='it has had no successful start yet', names=QWEN)} How long a start takes was not measured.",
         f"The last start failed: out of memory. {ALONE_EN.format(why='it has had no successful start yet', names=QWEN)} How long a start takes was not measured."),
        "прошлый сбой назван рядом: слово «её ещё не запускали» спорило бы с ним"),

    row("alone_without_figures", "{ mine: { ...alone('c1'), lastRun: { ...RUN, vramMiB: [], ramMiB: null } } }",
        ("busy", f"{STANDS_RU} {ALONE_RU.format(why='причину никто не назвал', names=QWEN)} Старт ≈25 с.", f"{ALONE_RU.format(why='причину никто не назвал', names=QWEN)} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {ALONE_EN.format(why='nobody said why', names=QWEN)} A start takes ≈25 s.", f"{ALONE_EN.format(why='nobody said why', names=QWEN)} A start takes ≈25 s."),
        "старт измерили, а памяти он не назвал: ни «изменили», ни «не было удачного старта» не подходит, и страница так и говорит"),

    row("alone_takes_everybody_off", "{ mine: { ...alone('c3', 'c1'), lastRun: { ...RUN, state: 'stale' } }, other: { lastRun: { ...RUN, state: 'stale' } }, third: { goes: { card: 1, reason: 'on' } }, lanes: [lane({ holders: [holder('c1'), holder('c3')] })] }",
        ("busy", f"{STANDS_RU} {ALONE_RU.format(why='её настройки изменили', names='gemma-5-31B, ' + QWEN)} До изменений старт занимал ≈25 с.",
         f"{ALONE_RU.format(why='её настройки изменили', names='gemma-5-31B, ' + QWEN)} До изменений старт занимал ≈25 с."),
        ("busy", f"{STANDS_EN} {ALONE_EN.format(why='its settings were changed', names='gemma-5-31B, ' + QWEN)} Before its changes a start took ≈25 s.",
         f"{ALONE_EN.format(why='its settings were changed', names='gemma-5-31B, ' + QWEN)} Before its changes a start took ≈25 s."),
        "#751, уточнение 14: на карте две — уходят обе, и названы обе"),

    row("alone_and_behind", "{ mine: { ...alone('c1'), lastRun: { ...RUN, state: 'stale' }, waits: { reason: 'behind', first: 'c3' } }, third: { waits: { reason: 'no-room', card: 1 } } }",
        ("busy", f"{STANDS_RU} {ALONE_RU.format(why='её настройки изменили', names=QWEN)} До изменений старт занимал ≈25 с.",
         f"уступает очередь: gemma-5-31B ждёт дольше. {ALONE_RU.format(why='её настройки изменили', names=QWEN)} До изменений старт занимал ≈25 с."),
        ("busy", f"{STANDS_EN} {ALONE_EN.format(why='its settings were changed', names=QWEN)} Before its changes a start took ≈25 s.",
         f"waits its turn behind gemma-5-31B. {ALONE_EN.format(why='its settings were changed', names=QWEN)} Before its changes a start took ≈25 s."),
        "сообщение ждёт за другим: названы и очередь, и почему прежняя уйдёт"),

    row("alone_beside_one_that_stays", "{ mine: { ...NO_ROOM, place: { ...nobody('unmeasured', ['c1']).place, alone: true }, lastRun: { ...RUN, state: 'stale' } }, other: { lastRun: { state: 'unmeasured' } } }",
        ("busy", f"{STANDS_RU} {UNKNOWN_RU.format(name=QWEN)} До изменений старт занимал ≈25 с.", f"{UNKNOWN_RU.format(name=QWEN)} До изменений старт занимал ≈25 с."),
        ("busy", f"{STANDS_EN} {UNKNOWN_EN.format(name=QWEN)} Before its changes a start took ≈25 s.", f"{UNKNOWN_EN.format(name=QWEN)} Before its changes a start took ≈25 s."),
        "не измерены обе: Караван прежнюю не снимет, и человеку сказано остановить её"),

    row("free_card_not_measured", "{ mine: { goes: { card: 1, reason: 'free' }, lastRun: { ...RUN, state: 'stale' } }, lanes: [lane({ holders: [] })] }",
        ("free", f"{STANDS_RU} Карта свободна. До изменений старт занимал ≈25 с.", "Карта свободна. До изменений старт занимал ≈25 с."),
        ("free", f"{STANDS_EN} The card is free. Before its changes a start took ≈25 s.", "The card is free. Before its changes a start took ≈25 s."),
        "пункт 7: карта свободна — слова прежние, старту ничто не мешает"),

    row("busy_nobody_named", "{ mine: { place: null }, other: { goes: { card: null, reason: 'busy' } }, lanes: [lane({ holders: [] })] }",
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
        ("none", "Модель не помещается на карту: на GPU 1 24 ГиБ, а ей нужно 29,6 ГиБ.", "Модель не помещается на карту: на GPU 1 24 ГиБ, а ей нужно 29,6 ГиБ."),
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

    row("failed_and_nobody_leaves_for_it_again", "{ mine: { mark: 'failed', goes: { card: null, reason: 'failed' }, ...nobody('failed'), lastRun: { state: 'unmeasured' }, waits: { reason: 'failed', error: 'CUDA error: out of memory' } } }",
        ("failed", f"Прошлый старт не вышел: CUDA error: out of memory. {BARRED_RU}", f"Прошлый старт не вышел: CUDA error: out of memory. {BARRED_RU}"),
        ("failed", f"The last start failed: CUDA error: out of memory. {BARRED_EN}", f"The last start failed: CUDA error: out of memory. {BARRED_EN}"),
        "#751, уточнение 15: модель неизвестного размера не поместилась и на свободной карте. Названы причина и два выхода"),

    row("stopped_as_it_loaded", "{ mine: { mark: 'failed', goes: { card: null, reason: 'failed' }, waits: { reason: 'failed', error: 'c2 was stopped while it was loading', stopped: true, retryAt: 1030 } } }",
        ("failed", "Модель остановили, пока она загружалась.", "Модель остановили, пока она загружалась."),
        ("failed", "The model was stopped while it was loading.", "The model was stopped while it was loading."),
        "#755: её остановил человек. «Прошлый старт не вышел» и английские слова контроллера читались бы как поломка"),

    row("refused_for_minutes", "{ mine: { mark: 'failed', goes: { card: null, reason: 'failed' }, waits: { reason: 'failed', error: 'CUDA error: out of memory', retryAt: 1600 } } }",
        ("failed", *["Прошлый старт не вышел: CUDA error: out of memory. Караван снова запустит её по первому сообщению после 00:26."] * 2),
        ("failed", *["The last start failed: CUDA error: out of memory. The caravan starts it again with the first message after 12:26 AM."] * 2),
        "#755: модель упала дважды подряд, и отказ держится 10 минут. Человек видит, когда писать снова"),

    row("failed_then_free", "{ mine: { mark: 'held', goes: { card: 1, reason: 'free' }, waits: { reason: 'failed', error: 'no room on the card' } }, lanes: [lane({ holders: [] })] }",
        ("free", f"{STANDS_RU} Прошлый старт не вышел: no room on the card. Карта свободна. Старт ≈25 с.",
         "Прошлый старт не вышел: no room on the card. Карта свободна. Старт ≈25 с."),
        ("free", f"{STANDS_EN} The last start failed: no room on the card. The card is free. A start takes ≈25 s.",
         "The last start failed: no room on the card. The card is free. A start takes ≈25 s."),
        "после 30 с запрета модель снова запускают, а слова прошлого сбоя ещё держатся: названо и то и другое"),

    row("failed_then_busy", "{ mine: { goes: { card: 1, reason: 'busy' }, waits: { reason: 'failed', error: 'no room on the card' } } }",
        ("busy", f"{STANDS_RU} Прошлый старт не вышел: no room on the card. {GIVES_RU} Старт ≈25 с.", f"Прошлый старт не вышел: no room on the card. {GIVES_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} The last start failed: no room on the card. {GIVES_EN} A start takes ≈25 s.", f"The last start failed: no room on the card. {GIVES_EN} A start takes ≈25 s."),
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

    row("failed_then_the_card_goes_to_another", "{ mine: { place: null, waits: { reason: 'failed', error: 'no room on the card' } }, other: { waits: { reason: 'leaving', card: 1, next: 'c3', since: 990 } },"
        " lanes: [lane({ state: 'draining', next: 'c3', since: 990 })] }",
        ("busy", f"{STANDS_RU} {FAILED_RU} {ON_RU} Старт ≈25 с.", f"{FAILED_RU} {ON_RU} Старт ≈25 с."),
        ("busy", f"{STANDS_EN} {FAILED_EN} {ON_EN} A start takes ≈25 s.", f"{FAILED_EN} {ON_EN} A start takes ≈25 s."),
        "карту отдают третьей модели, а не этой: полосы нет, обещания тоже"),

    ("failed_then_two_drain", "",
     """(() => { const leaving = { waits: { reason: "leaving", card: 1, next: "c2", since: 990 } }, talk = talkOf({ mine: { goes: { card: 1, reason: "on" }, waits: { reason: "failed", error: "E" } }, other: leaving, third: leaving,
        lanes: [lane({ state: "draining", holders: [holder("c1"), holder("c3")], next: "c2", since: 990 })] }); return seenIn(talk.waitHtml()); })()""",
     json.dumps(f"Swap on GPU 1 · after {QWEN}, gemma-5-31B answer slice of 2:00 over {QWEN}, gemma-5-31B answer loading ≈25 s The last start failed: E.", ensure_ascii=False),
     "#751: прошлый сбой держится, а карту ей отдают две модели — полоса называет обеих, как без сбоя"),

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

    *(row(f"silent_machine_by_its_group{pid}", "{ mine: { mark: 'silent', goes: { card: null, reason: 'silent' }, waits: { reason: 'silent', machine: 'sabre', since: 600 } } }",
          ("silent", *["Машина sabre молчит с 00:10: сообщения её моделям сразу получают отказ."] * 2),
          ("silent", *["The machine sabre has not answered since 12:10 AM: messages to its models are refused at once."] * 2),
          "машина молчит, и группа уже отказывает (#761): названа машина, с какого часа она молчит и что будет с сообщением; полосы нет", page)
      for pid, page in (("", "{ silent: true }"), ("_alone", "{ running: true }"))),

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
        const shown = { cards: [0, 1], mine: { place: null, goes: { card: 1, reason: "busy" }, cardFit: { takes: [1], pair: [1, 0], refused: [] } },
          third: { goes: { card: 0, reason: "on" } }, lanes: [lane({ card: 0, holders: [holder("c3")] }), lane()] };
        return seenIn(talkOf(shown).html()); } finally { await I.setLang("en"); } })()''',
     json.dumps("Модель стоит. Напишите ей, и Караван сам поставит её на GPU 1, 0. Сейчас на GPU 1, 0: gemma-5-31B, Qwen4-35B-A3B-Basalt."
                " Они закончат свои ответы и освободят место. Старт ≈25 с.", ensure_ascii=False),
     "модель на двух картах: названы обе карты в порядке модели и обе сборки, которые их держат"),

    ("pairs_are_cleared_without_figures", "",
     '''await (async () => { await I.setLang("ru"); const old = { lastRun: { ...RUN, state: "stale" } }; try {
        const two = talkOf({ cards: [0, 1], mine: { place: null, goes: { card: 1, reason: "busy" }, cardFit: { takes: [1], pair: [1, 0], refused: [] }, ...old }, other: old,
          third: { goes: { card: 0, reason: "on" }, ...old }, lanes: [lane({ card: 0, holders: [holder("c3")] }), lane()] });
        const beside = talkOf({ cards: [0, 1], other: { cardFit: { takes: [1], pair: [1, 0], refused: [] }, ...old }, mine: { ...old, place: null } });
        return [two, beside].map((talk) => seenIn(talk.html()).split(". ").slice(2).join(". ")); } finally { await I.setLang("en"); } })()''',
     json.dumps(["Сейчас на GPU 1, 0: gemma-5-31B, Qwen4-35B-A3B-Basalt. Они закончат свои ответы и освободят место. До изменений старт занимал ≈25 с.",
                 f"{GIVES_RU} До изменений старт занимал ≈25 с."], ensure_ascii=False),
     "модели двух карт правило освобождает место и без замеров (`release_for_pair`): ждёт она сама или стоит на картах — обещание верно, слов «останется» и «рядом» нет"),

    ("a_group_of_two_cards", "",
     '''await both2({ cards: [0, 1], mine: { place: null, cardFit: { takes: [1, 0], refused: [] }, goes: { card: 0, reason: "busy" } }, other: { goes: { card: 0, reason: "on" } },
        third: { goes: { card: 1, reason: "on" } }, lanes: [lane({ card: 0 }), lane({ card: 1, holders: [holder("c3")] })] },
      { cards: [0, 1], mine: { ...leaves("c3"), cardFit: { takes: [1, 0], refused: [] }, goes: { card: 0, reason: "busy" } }, third: { goes: { card: 1, reason: "on" } },
        lanes: [lane({ card: 0 }), lane({ card: 1, holders: [holder("c3")] })] },
      { cards: [0, 1], mine: { place: null, cardFit: { takes: [1, 0], refused: [] }, goes: { card: 1, reason: "busy" } }, third: { goes: { card: 1, reason: "on" } },
        lanes: [lane({ card: 0, holders: [] }), lane({ card: 1, holders: [holder("c3")] })], heldBy: [{ cellId: "c7", name: "L", cards: [0] }] },
      { cards: [0, 1], mine: { place: null }, third: { goes: { card: 1, reason: "on" } }, lanes: [lane({ card: 0 }), lane({ card: 1, holders: [holder("c3")] })] })''',
     json.dumps(["Модель стоит. Напишите ей, и Караван сам поставит её на карту. Сейчас на GPU 0, 1: Qwen4-35B-A3B-Basalt, gemma-5-31B. Старт ≈25 с.",
                 f"{STANDS_RU} {GIVES_RU.replace(QWEN, 'gemma-5-31B')} Старт ≈25 с.", *[f"{STANDS_RU} {ON_RU.replace(QWEN, 'gemma-5-31B')} Старт ≈25 с."] * 2], ensure_ascii=False),
     "группа из двух карт, модель берут обе: контроллер назвал карту (`place.card`) — страница называет её и ту, что на ней. Не назвал — страница не называет одну. Карта, которую держит"
     " сборка вне группы или которая модель не берёт, не в счёт"),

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
        const strip = parse(talkOf({ mine: NO_ROOM }).waitHtml())[0]; const line = parse(talkOf().waitHtml())[0];
        return { busy: one(talkOf()), held: one(talkOf({ mine: { goes: { card: null, reason: "held" } }, heldBy: [{ cellId: "c7", name: "L", cards: [1] }] })),
          strip: [strip.getAttribute("data-t"), strip.getAttribute("data-t-state"), strip.getAttribute("aria-label")],
          line: [line.tag, line.getAttribute("data-t")], nobodys: talkOf({ mine: { goes: { card: 1, reason: "on" } } }, { running: true }).html() }; })()''',
     '''{"busy": ["div", "cell-chat-over", "busy", ["strong", "span"], null], "held": ["div", "cell-chat-over", "held", ["strong", "span"], null],
        "strip": ["pb-swap", "answer", "Swap on GPU 1 \\u00b7 after Qwen4-35B-A3B-Basalt answers and 10\u00a0s of quiet"], "line": ["p", "cell-chat-why"], "nobodys": ""}''',
     "слова над полем — один блок с состоянием в `data-t-state`, без `role`: он меняется сам, и диктор его не перебивает. Полоса — `pb-swap` «Маршрутизации»"),

    ("names_are_written_as_text", "",
     '''(() => { const talk = talkOf({ other: { name: "<b>x</b>" }, mine: { waits: { reason: "failed", error: "<i>y</i>" } } }); return [talk.html().includes("<b>"), talk.html().includes("<i>"), seenIn(talk.html()).includes("<b>x</b>")]; })()''',
     "[false, false, true]", "имя модели и слова движка пишутся текстом, а не разметкой"),

    ("six_languages", "",
     '''await (async () => { const TWO = { lanes: [lane({ holders: [holder("c1"), holder("c3")] })] }, states = [{}, { mine: { goes: { card: 1, reason: "free" } } }, { mine: { goes: { card: 1, reason: "on" } } },
          { mine: { goes: { card: 1, reason: "on" }, waits: { reason: "starting", card: 1, since: 990 } } }, { mine: { goes: { card: 1, reason: "on" }, waits: { reason: "leaving", card: 1, next: "c3" } } },
          { mine: { goes: { card: null, reason: "held" } }, heldBy: [{ cellId: "c7", name: "L", cards: [1] }] },
          { mine: { goes: { card: null, reason: "none" }, cardFit: { takes: [], needMiB: 30720, refused: [{ card: 1, reason: "small", totalMiB: 24576 }] } } },
          { mine: { goes: { card: null, reason: "failed" }, waits: { reason: "failed", error: "E" } } }, { state: "no-proxy" },
          { mine: leaves() }, { mine: { place: null } }, { mine: nobody("no-room") }, { mine: nobody("unmeasured", ["c1"]) },
          { mine: { ...alone("c1"), lastRun: { ...RUN, state: "stale" } } }, { mine: { ...alone("c1"), lastRun: { state: "unmeasured" } } }, { mine: { ...alone("c1"), lastRun: { ...RUN, vramMiB: [], ramMiB: null } } },
          { mine: leaves("c1", "c3"), ...TWO }, { mine: leaves("c1"), ...TWO }, { mine: nobody("no-room"), ...TWO }, { mine: { goes: { card: null, reason: "failed" }, ...nobody("failed"), waits: { reason: "failed", error: "E" } } }];
        const words = {};
        for (const { code } of D.LANGS) { await I.setLang(code); words[code] = states.map((shown) => seenIn(talkOf(shown, { loading: true }).html())); }
        await I.setLang("en");
        const same = Object.entries(words).flatMap(([code, list]) => code === "en" ? [] : list.filter((said, at) => !said || said === words.en[at]).map(() => code));
        return [Object.keys(words).length, same]; })()''',
     "[6, []]", "в каждом из 6 языков у каждого состояния свои слова: пустых и английских нет"),
]

if __name__ == "__main__":
    sys.exit(js_run("test_js_on_demand_talk", "_probe_on_demand_talk.mjs", PREAMBLE, PINS))
