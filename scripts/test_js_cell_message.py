#!/usr/bin/env python3
"""A message from a machine's page to an assembly of an on-demand group, from «Send» to its end (static/js/cell-message.js, issue #746).

The controller keeps the message and its answer; the page gives the message its number and asks after it once a second. Pinned by value with a
scripted controller, a clock and a timer of the pin's own: what goes on the wire and when, that no second question goes while one is on its way
(issue #735), what a silent and a refusing controller do, «Cancel» at every moment, the page left and given back by the browser, the tab
shown again, the answer to «Send» lost on its way (issue #772), and that a message the controller does not know is never sent twice by the page
itself.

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
/** A gateway's own page in place of the controller's answer (utils.js `api`): it says nothing of the message. */
const gateway = (status) => Object.assign(new Error(`${status}: not the caravan's answer`), { status, data: null });

/** A controller and a page of the pin's own. `script` answers each request in its turn: a value is said, an error thrown, "hang" held till
 *  `let go`; the last one stands for every request after it. */
const stand = (script = {}) => {
  const s = { wire: [], beacons: [], drawn: [], ticks: [], ends: {}, timers: new Map(), clock: 1_000_000, held: [], numbers: 0 };
  const next = (list) => (list.length > 1 ? list.shift() : list[0]);
  const call = async (path, options = {}) => {
    const kind = path.endsWith("/cancel") ? "cancel" : options.method === "POST" ? "send" : "ask";
    s.wire.push(kind === "ask" ? [kind, path.split("?id=")[1]] : [kind, options.body]);
    s.signals = (s.signals || 0) + (kind === "ask" && options.signal ? 1 : 0);
    const said = next(script[kind] ||= [kind === "send" ? { state: "waiting", waitedSeconds: 0 } : { state: "waiting", waitedSeconds: 1 }]);
    const words = said === "hang" ? await new Promise((done, failed) => s.held.push({ done, failed })) : said;
    // The controller keeps the message by the number it came with, and says it back.
    const answer = kind === "send" && !(words instanceof Error) ? { id: options.body.id, ...words } : words;
    if (answer instanceof Error) throw answer;
    return answer;
  };
  let timers = 0;
  s.messages = new CellMessages({ call, now: () => s.clock, every: (fn, ms) => { s.timers.set(timers += 1, [fn, ms]); return timers; }, stop: (id) => s.timers.delete(id),
    beacon: (url, body) => { s.beacons.push([url, body]); return true; }, number: () => `m${s.numbers += 1}` });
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
     '''{"wire": [["send", {"cellId": "c2", "mode": "text-chat", "text": "2+2?", "history": [], "attachments": [], "id": "m1"}], ["ask", "m1"], ["ask", "m1"], ["ask", "m1"]],
        "before": {"state": "sending", "seconds": 0, "stopping": false, "stopError": null}, "taken": {"state": "waiting", "seconds": 0, "stopping": false, "stopError": null},
        "half": 0.5, "waits": {"state": "waiting", "seconds": 1.2, "stopping": false, "stopError": null}, "later": 1.6, "runs": "running",
        "end": {"state": "done", "waitedSeconds": 1.9, "answer": {"text": "4"}}, "kept": null, "drawn": [["c2", "waiting"], ["c2", "running"]], "ticks": 4, "timers": 0, "signals": 3}''',
     "сообщение уходит с телом разговора и с номером, который дала страница; его спрашивают по этому номеру раз в секунду, ожидание считается от слова контроллера и показывается с ним сразу, а между ответами — часами страницы;"
     " ответ пришёл — страница больше ничего не спрашивает и таймера не держит"),

    ("one_question_at_a_time", "",
     '''await (async () => { const s = stand({ ask: ["hang", "hang", { state: "waiting", waitedSeconds: 9 }] }); s.send("c2"); await settle();
        await s.beat(5); const held = s.asked(); s.held.shift().done({ state: "waiting", waitedSeconds: 5 }); await settle(); const freed = s.asked(); await s.beat(); const next = s.asked();
        await s.beat(3); return { held, freed, next, still: s.asked(), ticks: s.ticks.length }; })()''',
     '{"held": 1, "freed": 1, "next": 2, "still": 2, "ticks": 10}',
     "правка 5: пока ответа на прошлый вопрос нет, следующий не уходит, сколько бы секунд ни прошло; а секунды ожидания на странице идут"),

    ("two_messages_take_turns", "",
     '''await (async () => { let n = 0; const s = stand({ ask: ["hang", { state: "waiting", waitedSeconds: 1 }] });
        s.send("cA"); s.send("cB"); await settle(); await s.beat(2); const first = s.wire.filter(([k]) => k === "ask"); s.held.shift().done({ state: "waiting", waitedSeconds: 1 }); await settle();
        await s.beat(4); return { first, all: s.wire.filter(([k]) => k === "ask").map(([, id]) => id), timers: s.timers.size, both: [s.messages.of("cA").state, s.messages.of("cB").state] }; })()''',
     '{"first": [["ask", "m1"]], "all": ["m1", "m2", "m1", "m2", "m1"], "timers": 1, "both": ["waiting", "waiting"]}',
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

    ("the_answer_to_send_is_lost", "",
     '''await (async () => { const out = {}; for (const [name, err] of [["network", new TypeError("Failed to fetch")], ["gateway", gateway(504)]]) {
          const s = stand({ send: [err], ask: ["hang", { state: "running", waitedSeconds: 7 }, { state: "done", waitedSeconds: 7, answer: { text: "4" } }] }); s.send("c2"); await settle(); await settle();
          const lost = [s.messages.of("c2").state, s.ends.c2 ?? null]; s.held.shift().done({ state: "waiting", waitedSeconds: 1 }); await settle(); await settle(); const waits = s.messages.of("c2").state;
          await s.beat(2); out[name] = { lost, waits, wire: s.kinds(), end: s.ends.c2 }; } return out; })()''',
     '''{"network": {"lost": ["sending", null], "waits": "waiting", "wire": ["send", "ask", "ask", "ask"], "end": {"state": "done", "waitedSeconds": 7, "answer": {"text": "4"}}},
        "gateway": {"lost": ["sending", null], "waits": "waiting", "wire": ["send", "ask", "ask", "ask"], "end": {"state": "done", "waitedSeconds": 7, "answer": {"text": "4"}}}}''',
     "ответ на «Отправить» потерялся в сети или на шлюзе, а сообщение контроллер взял: страница спрашивает о нём по своему номеру, оно ждёт дальше и получает ответ; второй раз ничего не уходит"),

    ("on_its_way_it_is_not_asked_after", "",
     '''await (async () => { const s = stand({ send: ["hang"], ask: [{ state: "unknown" }, { state: "waiting", waitedSeconds: 1 }] }); s.send("c2"); await settle(); await s.beat(60);
        const going = [s.kinds(), s.messages.of("c2")?.state ?? null, s.ends.c2 ?? null]; s.held.shift().failed(new TypeError("Failed to fetch")); await settle(); await settle(); await settle();
        return { going, then: s.kinds() }; })()''',
     '''{"going": [["send"], "sending", null], "then": ["send", "ask", "cancel"]}''',
     "сообщение с картинками уходит минуту: до конца отправки контроллер о нём не знает, поэтому страница о нём не спрашивает, иначе «не знаю такого» кончило бы его в пути;"
     " связь оборвалась — вопрос уходит сразу"),

    ("lost_and_not_taken", "",
     '''await (async () => { const s = stand({ send: [new TypeError("Failed to fetch")], ask: [{ state: "unknown" }], cancel: [{ state: "cancelled" }] }); s.send("c2"); await settle(); await settle(); await settle();
        const old = stand({ send: [gateway(502)], ask: [{ state: "unknown" }], cancel: [{ state: "unknown" }] }); old.send("c2"); await settle(); await settle(); await settle();
        const crossed = stand({ send: [gateway(504)], ask: [{ state: "unknown" }, { state: "done", answer: { text: "4" } }], cancel: [{ state: "running" }] }); crossed.send("c2"); await settle(); await settle(); await settle();
        const goes = crossed.messages.of("c2").state; await crossed.beat(); return { wire: s.wire.slice(1), end: s.ends.c2, timers: s.timers.size, old: old.ends.c2, goes, came: [crossed.ends.c2.state, crossed.kinds()] }; })()''',
     '''{"wire": [["ask", "m1"], ["cancel", {"id": "m1"}]], "end": {"threw": "Failed to fetch"}, "timers": 0, "old": {"threw": "502: not the caravan's answer", "status": 502},
        "goes": "running", "came": ["done", ["send", "ask", "cancel", "ask"]]}''',
     "контроллер такого номера не знает: страница снимает сообщение по номеру — придёт позже, в очередь не встанет, — и только тогда говорит, что его не взяли;"
     " пришло между вопросом и отменой и уже получает ответ — идёт дальше"),

    ("lost_and_the_controller_is_silent", "",
     '''await (async () => { const down = new TypeError("Failed to fetch"); const s = stand({ send: [down], ask: [down, { state: "unknown" }, { state: "cancelled" }], cancel: [down] }); s.send("c2"); await settle(); await settle();
        const at = []; for (let i = 1; i <= 8; i += 1) { const before = s.wire.length; await s.beat(); if (s.wire.length > before) at.push([i, ...s.kinds().slice(before)]); }
        return { at, end: s.ends.c2, sent: s.kinds().filter((kind) => kind === "send").length }; })()''',
     '''{"at": [[2, "ask", "cancel"], [6, "ask"]], "end": {"threw": "Failed to fetch"}, "sent": 1}''',
     "контроллер молчит и на вопросы: их задают всё реже, сообщение не теряется и не отправляется снова; отмена дошла, а её ответ потерялся — это тоже «не взяли»"),

    ("lost_and_cancelled_by_the_person", "",
     '''await (async () => { const down = new TypeError("Failed to fetch"); const s = stand({ send: [down], ask: [down], cancel: [{ state: "cancelled" }] }); s.send("c2"); await settle(); await settle();
        s.messages.cancel("c2"); await settle(); await settle(); return { wire: s.kinds(), end: s.ends.c2 }; })()''',
     '''{"wire": ["send", "ask", "cancel"], "end": {"state": "cancelled"}}''',
     "ответа нет, и человек нажал «Отменить»: сообщение отменено по его слову, а не «не взято»"),

    ("not_let_through_is_not_taken", "",
     '''await (async () => { const s = stand({ send: [gateway(413)] }); s.send("c2"); await settle(); await settle(); await s.beat(2); return { wire: s.kinds(), end: s.ends.c2 }; })()''',
     '''{"wire": ["send"], "end": {"threw": "413: not the caravan's answer", "status": 413}}''',
     "шлюз сам не пропустил сообщение (слишком большое): контроллер его не видел, спрашивать не о чем"),

    ("the_controller_forgot_what_it_took", "",
     '''await (async () => { const s = stand({ send: [gateway(504)], ask: [{ state: "waiting", waitedSeconds: 1 }, { state: "unknown" }] }); s.send("c2"); await settle(); await settle(); await s.beat(); return { wire: s.kinds(), end: s.ends.c2 }; })()''',
     '''{"wire": ["send", "ask", "ask"], "end": {"state": "unknown"}}''',
     "сообщение нашлось и ждало, а потом контроллер перезапустился: конец — «не знает такого», как у любого другого, а не «не взял»"),

    ("cancel_while_it_waits", "",
     '''await (async () => { const s = stand({ cancel: ["hang"] }); s.send("c2"); await settle(); s.messages.cancel("c2"); s.messages.cancel("c2"); await settle(); const pressed = s.messages.of("c2");
        s.held.shift().done({ id: "m1", state: "cancelled", waitedSeconds: 3 }); await settle(); await settle(); await s.beat(3);
        return { wire: s.wire, pressed: [pressed.state, pressed.stopping], end: s.ends.c2, kept: s.messages.of("c2"), asked: s.asked() }; })()''',
     '''{"wire": [["send", {"text": "hi", "id": "m1"}], ["cancel", {"id": "m1"}]], "pressed": ["waiting", true], "end": {"id": "m1", "state": "cancelled", "waitedSeconds": 3}, "kept": null, "asked": 0}''',
     "«Отменить» уходит один раз, сколько бы его ни нажали, и конец сообщения — слово контроллера, а не догадка страницы"),

    ("cancel_before_the_answer_to_send", "",
     '''await (async () => { const s = stand({ send: ["hang"], cancel: ["hang"] }); s.send("c2"); s.messages.cancel("c2"); await settle(); const early = [s.kinds(), s.messages.of("c2").stopping, s.asked()];
        const [send, cancel] = s.held; cancel.done({ id: "m1", state: "cancelled" }); await settle(); await settle(); const end = s.ends.c2;
        send.done({ state: "cancelled" }); await settle(); await settle(); await s.beat(3); return { early, wire: s.wire.slice(1), end, kept: s.messages.of("c2"), timers: s.timers.size }; })()''',
     '''{"early": [["send", "cancel"], true, 0], "wire": [["cancel", {"id": "m1"}]], "end": {"id": "m1", "state": "cancelled"}, "kept": null, "timers": 0}''',
     "«Отменить» нажали раньше, чем пришёл ответ на «Отправить»: номер у страницы свой, поэтому отмена уходит сразу, и сообщение кончается её ответом"),

    ("cancel_crosses_the_answer_to_send", "",
     '''await (async () => { const s = stand({ send: ["hang"], cancel: ["hang"] }); s.send("c2"); s.messages.cancel("c2"); await settle(); const [send, cancel] = s.held;
        send.done({ state: "waiting" }); await settle(); await settle(); const taken = s.messages.of("c2"); cancel.done({ state: "cancelled" }); await settle(); await settle();
        return { taken: [taken.state, taken.stopping], wire: s.kinds(), end: s.ends.c2 }; })()''',
     '''{"taken": ["waiting", true], "wire": ["send", "cancel"], "end": {"state": "cancelled"}}''',
     "ответ на «Отправить» пришёл, пока отмена в пути: она уже ушла по тому же номеру, второй не нужно"),

    ("a_controller_that_draws_the_number_itself", "",
     '''await (async () => { const s = stand({ send: ["hang"], cancel: [{ id: "m1", state: "unknown" }, { id: "mOLD", state: "cancelled" }] }); s.send("c2"); s.messages.cancel("c2"); await settle(); await settle();
        const early = [s.messages.of("c2")?.state, s.messages.of("c2")?.stopping, s.ends.c2 ?? null]; s.held.shift().done({ id: "mOLD", state: "waiting" }); await settle(); await settle(); await settle();
        const asks = stand({ send: [{ id: "mOLD", state: "waiting" }] }); asks.send("c2"); await settle(); await asks.beat(); return { early, wire: s.wire.slice(1), end: s.ends.c2, asked: asks.wire.slice(1) }; })()''',
     '''{"early": ["sending", true, null], "wire": [["cancel", {"id": "m1"}], ["cancel", {"id": "mOLD"}]], "end": {"id": "mOLD", "state": "cancelled"}, "asked": [["ask", "mOLD"]]}''',
     "контроллер прежнего выпуска номера страницы не знает и даёт свой: страница берёт номер из ответа, и отмена, нажатая до него, уходит с ним ещё раз"),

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

    ("a_new_message_asks_no_second_question", "",
     '''await (async () => { const s = stand({ ask: ["hang", { state: "waiting", waitedSeconds: 1 }], cancel: [{ state: "cancelled" }] }); s.send("c2"); await settle(); await s.beat(); s.messages.cancel("c2"); await settle(); await settle();
        s.send("c2"); await settle(); await s.beat(3); const held = s.asked(); s.held.shift().done({ state: "waiting", waitedSeconds: 2 }); await settle(); await s.beat();
        return { held, then: s.wire.filter(([kind]) => kind === "ask").map(([, id]) => id), state: s.messages.of("c2").state }; })()''',
     '''{"held": 1, "then": ["m1", "m2"], "state": "waiting"}''',
     "отменили и отправили новое, а вопрос о прежнем ещё в пути: вопрос о новом ждёт его конца, двух сразу нет (урок #735)"),

    ("the_page_left_and_given_back", "",
     '''await (async () => { const s = stand({ send: [{ state: "waiting" }, { state: "running" }, "hang"], ask: [{ state: "cancelled", waitedSeconds: 4 }, { state: "running" }] });
        const doc = new Page(); const win = new Page(); doc.defaultView = win; s.messages.bind(doc); s.send("cA"); s.send("cB"); s.send("cC"); await settle();
        win.fire("pagehide", { persisted: true }); const left = [...s.beacons]; const asked = s.asked(); win.fire("pageshow", { persisted: false }); await settle(); const fresh = s.asked() - asked;
        win.fire("pageshow", { persisted: true }); await settle(); await settle(); return { left, fresh, back: s.wire.filter(([k]) => k === "ask"), end: s.ends.cA, others: [s.messages.of("cB").state, s.messages.of("cC").state] }; })()''',
     '''{"left": [["/api/cell-talk/message/cancel", "{\\"id\\":\\"m1\\"}"], ["/api/cell-talk/message/cancel", "{\\"id\\":\\"m3\\"}"]], "fresh": 0, "back": [["ask", "m1"]],
        "end": {"state": "cancelled", "waitedSeconds": 4, "reason": "left"}, "others": ["running", "sending"]}''',
     "Т5 и ловушка 6: закрытая страница отменяет маяком то, что ждёт, и то, на что контроллер ещё не ответил, и не трогает идущий ответ; браузер вернул страницу кнопкой «Назад» —"
     " вопрос уходит сразу, и страница знает, что сообщение ушло из-за неё, а не по кнопке"),

    ("left_on_its_way_and_given_back", "",
     '''await (async () => { const s = stand({ send: ["hang"], ask: [{ state: "cancelled" }] }); const doc = new Page(); const win = new Page(); doc.defaultView = win; s.messages.bind(doc); s.send("c2"); await settle();
        win.fire("pagehide", { persisted: true }); s.held.shift().failed(new TypeError("Load failed")); await settle(); await settle(); await settle(); return { wire: s.kinds(), end: s.ends.c2 }; })()''',
     '''{"wire": ["send", "ask"], "end": {"state": "cancelled", "reason": "left"}}''',
     "страницу закрыли, пока сообщение уходило, и браузер вернул её: сообщение снято из-за закрытой страницы, и страница говорит это, а не «контроллер не взял»"),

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

    ("the_number_is_the_page_s", "",
     '''(() => { const drawn = Array.from({ length: 200 }, () => CellMessages.number()); return { shape: drawn.every((one) => /^m[A-Za-z0-9_-]{16}$/.test(one)), all: new Set(drawn).size }; })()''',
     '''{"shape": true, "all": 200}''',
     "номер сообщения — 12 случайных байтов, как у контроллера: по нему читают ответ, поэтому угадать его нельзя"),
]

if __name__ == "__main__":
    sys.exit(js_run("test_js_cell_message", "_probe_cell_message.mjs", PREAMBLE, PINS))
