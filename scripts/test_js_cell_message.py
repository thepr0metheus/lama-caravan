#!/usr/bin/env python3
"""A message from a machine's page to an assembly of an on-demand group, from «Send» to its end (static/js/cell-message.js, issue #746).

The controller keeps the message and its answer; the page holds its number and asks after it once a second. Pinned by value with a scripted
controller, a clock and a timer of the pin's own: what goes on the wire and when, that no second question goes while one is on its way
(issue #735), what a silent and a refusing controller do, «Cancel» at every moment, the page left and given back by the browser, the tab
shown again, and that a message the controller does not know is never sent twice by the page itself.

Run: python3 scripts/test_js_cell_message.py
"""
import sys

from _js_pins import run as js_run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
import { Page } from "./_js_dom.mjs";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const { CellMessages } = await j("cell-message.js");
const settle = () => new Promise((done) => setImmediate(done));
const refusal = (status, error, more = {}) => Object.assign(new Error(error), { status, data: { error, ...more } });

/** A controller and a page of the pin's own. `script` answers each request in its turn: a value is said, an error thrown, "hang" held till
 *  `let go`; the last one stands for every request after it. */
const stand = (script = {}) => {
  const s = { wire: [], beacons: [], drawn: [], ticks: [], ends: {}, timers: new Map(), clock: 1_000_000, held: [] };
  const next = (list) => (list.length > 1 ? list.shift() : list[0]);
  const call = async (path, options = {}) => {
    const kind = path.endsWith("/cancel") ? "cancel" : options.method === "POST" ? "send" : "ask";
    s.wire.push(kind === "ask" ? [kind, path.split("?id=")[1]] : [kind, options.body]);
    s.signals = (s.signals || 0) + (kind === "ask" && options.signal ? 1 : 0);
    const said = next(script[kind] ||= [kind === "send" ? { id: "m1", state: "waiting", waitedSeconds: 0 } : { state: "waiting", waitedSeconds: 1 }]);
    const answer = said === "hang" ? await new Promise((done, failed) => s.held.push({ done, failed })) : said;
    if (answer instanceof Error) throw answer;
    return answer;
  };
  let timers = 0;
  s.messages = new CellMessages({ call, now: () => s.clock, every: (fn, ms) => { s.timers.set(timers += 1, [fn, ms]); return timers; }, stop: (id) => s.timers.delete(id),
    beacon: (url, body) => { s.beacons.push([url, body]); return true; } });
  s.messages.changed = (cellId) => s.drawn.push([cellId, s.messages.of(cellId)?.state ?? null]);
  s.messages.ticked = (cellId) => s.ticks.push(cellId);
  s.send = (cellId = "c2", body = { text: "hi" }) => { const over = s.messages.send(cellId, body).then((end) => { s.ends[cellId] = end; }, (err) => { s.ends[cellId] = { threw: err.message, status: err.status }; }); return over; };
  /** A second passes: the page's beat, and all it answers. */
  s.beat = async (times = 1) => { for (let i = 0; i < times; i += 1) { s.clock += 1000; for (const [fn] of [...s.timers.values()]) fn(); await settle(); await settle(); } };
  s.asked = () => s.wire.filter(([kind]) => kind === "ask").length;
  s.kinds = () => s.wire.map(([kind]) => kind);
  return s;
};
const reset = () => {};
"""

PINS = [
    ("the_whole_life", "",
     '''await (async () => { const s = stand({ ask: [{ state: "waiting", waitedSeconds: 1.2 }, { state: "running", waitedSeconds: 1.9 }, { state: "done", waitedSeconds: 1.9, answer: { text: "4" } }] });
        s.send("c2", { cellId: "c2", mode: "text-chat", text: "2+2?", history: [], attachments: [] });
        const before = s.messages.of("c2"); await settle(); const taken = s.messages.of("c2");
        s.clock += 500; const half = s.messages.of("c2").seconds; s.clock -= 500;
        await s.beat(); const waits = s.messages.of("c2"); s.clock += 400; const later = s.messages.of("c2").seconds; s.clock -= 400;
        await s.beat(); const runs = s.messages.of("c2"); await s.beat();
        return { wire: s.wire, before, taken, half, waits, later, runs: runs.state, end: s.ends.c2, kept: s.messages.of("c2"), drawn: s.drawn, ticks: s.ticks.length, timers: s.timers.size, signals: s.signals }; })()''',
     '''{"wire": [["send", {"cellId": "c2", "mode": "text-chat", "text": "2+2?", "history": [], "attachments": []}], ["ask", "m1"], ["ask", "m1"], ["ask", "m1"]],
        "before": {"state": "sending", "seconds": 0, "stopping": false, "stopError": null}, "taken": {"state": "waiting", "seconds": 0, "stopping": false, "stopError": null},
        "half": 0.5, "waits": {"state": "waiting", "seconds": 1.2, "stopping": false, "stopError": null}, "later": 1.6, "runs": "running",
        "end": {"state": "done", "waitedSeconds": 1.9, "answer": {"text": "4"}}, "kept": null, "drawn": [["c2", "waiting"], ["c2", "running"]], "ticks": 4, "timers": 0, "signals": 3}''',
     "сообщение уходит с телом разговора, его спрашивают по номеру раз в секунду, ожидание считается от слова контроллера и показывается с ним сразу, а между ответами — часами страницы;"
     " ответ пришёл — страница больше ничего не спрашивает и таймера не держит"),

    ("one_question_at_a_time", "",
     '''await (async () => { const s = stand({ ask: ["hang", "hang", { state: "waiting", waitedSeconds: 9 }] }); s.send("c2"); await settle();
        await s.beat(5); const held = s.asked(); s.held.shift().done({ state: "waiting", waitedSeconds: 5 }); await settle(); const freed = s.asked(); await s.beat(); const next = s.asked();
        await s.beat(3); return { held, freed, next, still: s.asked(), ticks: s.ticks.length }; })()''',
     '{"held": 1, "freed": 1, "next": 2, "still": 2, "ticks": 10}',
     "правка 5: пока ответа на прошлый вопрос нет, следующий не уходит, сколько бы секунд ни прошло; а секунды ожидания на странице идут"),

    ("two_messages_take_turns", "",
     '''await (async () => { let n = 0; const s = stand({ send: [{ id: "mA", state: "waiting" }, { id: "mB", state: "waiting" }], ask: ["hang", { state: "waiting", waitedSeconds: 1 }] });
        s.send("cA"); s.send("cB"); await settle(); await s.beat(2); const first = s.wire.filter(([k]) => k === "ask"); s.held.shift().done({ state: "waiting", waitedSeconds: 1 }); await settle();
        await s.beat(4); return { first, all: s.wire.filter(([k]) => k === "ask").map(([, id]) => id), timers: s.timers.size, both: [s.messages.of("cA").state, s.messages.of("cB").state] }; })()''',
     '{"first": [["ask", "mA"]], "all": ["mA", "mB", "mA", "mB", "mA"], "timers": 1, "both": ["waiting", "waiting"]}',
     "правка 6: сообщения двум сборкам ждут оба, их спрашивают по очереди одним вопросом за раз"),

    ("a_silent_controller_is_asked_less_often", "",
     '''await (async () => { const s = stand({ ask: [new TypeError("Failed to fetch"), refusal(503, "busy"), refusal(502, "gateway"), { state: "waiting", waitedSeconds: 30 }] }); s.send("c2"); await settle();
        const at = []; for (let i = 1; i <= 16; i += 1) { const before = s.asked(); await s.beat(); if (s.asked() > before) at.push(i); }
        return { at, state: s.messages.of("c2").state, ends: s.ends }; })()''',
     '{"at": [1, 3, 7, 15, 16], "state": "waiting", "ends": {}}',
     "контроллер молчит или занят: сообщение не теряется, вопросы идут реже — через 2, 4 и 8 с, а после ответа снова раз в секунду (урок #735)"),

    ("a_refused_question_ends_it", "",
     '''await (async () => { const out = {}; for (const status of [400, 403, 404]) { const s = stand({ ask: [refusal(status, "no such door")] }); s.send("c2"); await settle(); await s.beat(3); out[status] = [s.ends.c2, s.asked(), s.timers.size]; }
        const s = stand({ ask: [refusal(401, "sign in"), { state: "waiting" }] }); s.send("c2"); await settle(); await s.beat(3); out.signedOut = [s.ends.c2 ?? null, s.asked()]; return out; })()''',
     '''{"400": [{"threw": "no such door", "status": 400}, 1, 0], "403": [{"threw": "no such door", "status": 403}, 1, 0], "404": [{"threw": "no such door", "status": 404}, 1, 0], "signedOut": [null, 2]}''',
     "контроллер отказал самому вопросу (прежняя версия без этой ручки, роль сменили): вопрос не повторяют вечно, отказ его словами; 401 — дело страницы входа"),

    ("the_message_itself_refused", "",
     '''await (async () => { const s = stand({ send: [refusal(503, "the list is full", { key: "pageTalkFull" })] }); s.send("c2"); await settle(); await settle();
        const fell = [s.ends.c2, s.messages.of("c2"), s.timers.size, s.kinds()]; s.send("c2"); await settle(); return { fell, again: s.kinds() }; })()''',
     '''{"fell": [{"threw": "the list is full", "status": 503}, null, 0, ["send"]], "again": ["send", "send"]}''',
     "контроллер не взял сообщение (список полон): ничего не ждёт, отказ уходит разговору, и человек может отправить снова"),

    ("cancel_while_it_waits", "",
     '''await (async () => { const s = stand({ cancel: ["hang"] }); s.send("c2"); await settle(); s.messages.cancel("c2"); s.messages.cancel("c2"); await settle(); const pressed = s.messages.of("c2");
        s.held.shift().done({ id: "m1", state: "cancelled", waitedSeconds: 3 }); await settle(); await settle(); await s.beat(3);
        return { wire: s.wire, pressed: [pressed.state, pressed.stopping], end: s.ends.c2, kept: s.messages.of("c2"), asked: s.asked() }; })()''',
     '''{"wire": [["send", {"text": "hi"}], ["cancel", {"id": "m1"}]], "pressed": ["waiting", true], "end": {"id": "m1", "state": "cancelled", "waitedSeconds": 3}, "kept": null, "asked": 0}''',
     "«Отменить» уходит один раз, сколько бы его ни нажали, и конец сообщения — слово контроллера, а не догадка страницы"),

    ("cancel_before_the_number", "",
     '''await (async () => { const s = stand({ send: ["hang"], cancel: [{ state: "cancelled" }] }); s.send("c2"); s.messages.cancel("c2"); await settle(); const early = s.kinds();
        s.held.shift().done({ id: "m7", state: "waiting" }); await settle(); await settle(); await settle(); return { early, wire: s.wire.slice(1), end: s.ends.c2 }; })()''',
     '''{"early": ["send"], "wire": [["cancel", {"id": "m7"}]], "end": {"state": "cancelled"}}''',
     "«Отменить» нажали раньше, чем контроллер дал номер: отмена уходит, как только номер пришёл"),

    ("cancel_when_the_answer_is_under_way", "",
     '''await (async () => { const s = stand({ cancel: [{ state: "running", waitedSeconds: 8 }], ask: [{ state: "done", answer: { text: "4" } }] }); s.send("c2"); await settle(); s.messages.cancel("c2"); await settle(); await settle();
        const runs = s.messages.of("c2"); await s.beat(); return { runs: [runs.state, runs.stopping], drawn: s.drawn, end: s.ends.c2.state }; })()''',
     '''{"runs": ["running", false], "drawn": [["c2", "waiting"], ["c2", "waiting"], ["c2", "running"]], "end": "done"}''',
     "отменять поздно, модель уже отвечает: сообщение идёт дальше и ответ приходит"),

    ("cancel_not_heard", "",
     '''await (async () => { const s = stand({ cancel: [new TypeError("Failed to fetch"), "hang"] }); s.send("c2"); await settle(); s.messages.cancel("c2"); await settle(); await settle(); const failed = s.messages.of("c2");
        s.messages.cancel("c2"); const again = s.messages.of("c2"); await settle(); s.held.shift().done({ state: "cancelled" }); await settle(); await settle();
        return { failed: [failed.state, failed.stopping, failed.stopError?.message], again: [again.stopping, again.stopError], end: s.ends.c2, sent: s.kinds() }; })()''',
     '''{"failed": ["waiting", false, "Failed to fetch"], "again": [true, null], "end": {"state": "cancelled"}, "sent": ["send", "cancel", "cancel"]}''',
     "отмена не дошла: сообщение всё ещё ждёт, страница знает причину, и «Отменить» можно нажать ещё раз — прошлая причина тогда уходит"),

    ("an_answer_that_crosses_the_end", "",
     '''await (async () => { const s = stand({ ask: ["hang"], cancel: [{ state: "cancelled" }] }); s.send("c2"); await settle(); await s.beat(); s.messages.cancel("c2"); await settle(); await settle();
        const end = s.ends.c2; const drawn = s.drawn.length + s.ticks.length; s.held.shift().done({ state: "waiting", waitedSeconds: 2 }); await settle(); return { end, kept: s.messages.of("c2"), later: s.drawn.length + s.ticks.length - drawn, timers: s.timers.size }; })()''',
     '''{"end": {"state": "cancelled"}, "kept": null, "later": 0, "timers": 0}''',
     "ответ на вопрос пришёл после отмены: сообщение не оживает"),

    ("the_page_left_and_given_back", "",
     '''await (async () => { const s = stand({ send: [{ id: "mA", state: "waiting" }, { id: "mB", state: "running" }, "hang"], ask: [{ state: "cancelled", waitedSeconds: 4 }, { state: "running" }] });
        const doc = new Page(); const win = new Page(); doc.defaultView = win; s.messages.bind(doc); s.send("cA"); s.send("cB"); s.send("cC"); await settle();
        win.fire("pagehide", { persisted: true }); const left = [...s.beacons]; const asked = s.asked(); win.fire("pageshow", { persisted: false }); await settle(); const fresh = s.asked() - asked;
        win.fire("pageshow", { persisted: true }); await settle(); await settle(); return { left, fresh, back: s.wire.filter(([k]) => k === "ask"), end: s.ends.cA, others: [s.messages.of("cB").state, s.messages.of("cC").state] }; })()''',
     '''{"left": [["/api/cell-talk/message/cancel", "{\\"id\\":\\"mA\\"}"]], "fresh": 0, "back": [["ask", "mA"]], "end": {"state": "cancelled", "waitedSeconds": 4, "reason": "left"},
        "others": ["running", "sending"]}''',
     "Т5 и ловушка 6: закрытая страница отменяет то, что ждёт, маяком и не трогает идущий ответ; браузер вернул страницу кнопкой «Назад» — вопрос уходит сразу,"
     " и страница знает, что сообщение ушло из-за неё, а не по кнопке"),

    ("the_tab_shown_again", "",
     '''await (async () => { const s = stand({ ask: [refusal(503, "busy"), { state: "waiting", waitedSeconds: 2 }, "hang"] }); const doc = new Page(); doc.defaultView = new Page(); s.messages.bind(doc);
        doc.fire("visibilitychange"); await settle(); const idle = s.wire.length; s.send("c2"); await settle(); await s.beat(); const failed = s.asked();
        doc.hidden = true; doc.fire("visibilitychange"); await settle(); const hidden = s.asked(); doc.hidden = false; doc.fire("visibilitychange"); await settle(); const shown = s.asked();
        await s.beat(); const flying = s.asked(); doc.fire("visibilitychange"); await settle(); return { idle, failed, hidden, shown, flying, second: s.asked() }; })()''',
     '{"idle": 0, "failed": 1, "hidden": 1, "shown": 2, "flying": 3, "second": 3}',
     "правка 5: вкладку открыли снова — вопрос уходит сразу, даже если шла пауза после сбоя; скрытая вкладка и вопрос в пути второго не дают; без сообщения спрашивать нечего"),

    ("not_known_is_not_sent_again", "",
     '''await (async () => { const s = stand({ ask: [{ id: "m1", state: "unknown" }] }); s.send("c2"); await settle(); await s.beat(4);
        const odd = stand({ ask: [{ state: "teleported" }] }); odd.send("c2"); await settle(); await odd.beat(2); return { wire: s.kinds(), end: s.ends.c2, odd: [odd.ends.c2.state, odd.kinds()] }; })()''',
     '''{"wire": ["send", "ask"], "end": {"id": "m1", "state": "unknown"}, "odd": ["unknown", ["send", "ask"]]}''',
     "ловушка 7: контроллер перезапустился и сообщения не знает — это конец, второй раз страница сама не отправляет; незнакомое слово — тоже «не знаю», а не вечное ожидание"),

    ("refused_with_its_reason", "",
     '''await (async () => { const s = stand({ ask: [{ id: "m1", state: "refused", reason: "limit", error: "waited 3300 s", limitSeconds: 3300, waitedSeconds: 3300 }] }); s.send("c2"); await settle(); await s.beat(); return s.ends.c2; })()''',
     '''{"id": "m1", "state": "refused", "reason": "limit", "error": "waited 3300 s", "limitSeconds": 3300, "waitedSeconds": 3300}''',
     "Т6: причина отказа приходит кодом и числами — слова говорит разговор на языке страницы"),
]

if __name__ == "__main__":
    sys.exit(js_run("test_js_cell_message", "_probe_cell_message.mjs", PREAMBLE, PINS))
