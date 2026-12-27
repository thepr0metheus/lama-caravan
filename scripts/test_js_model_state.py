#!/usr/bin/env python3
"""One look for each state of a local model, the words of each look, and the memory a model holds or takes (issue #754).

The state is decided in one place (static/js/model-state.js) for the whole page of Routing: a card's tile, a pool's row, «Напрямую» and the panel.
The pins go through every row of the issue's table and its special cases with the real modules in Node: what the machine's scout says, what the
answer of the groups says, and what the monitor says of the queue. The sizes are those of static/js/model-room.js.

Run: python3 scripts/test_js_model_state.py
"""
import json
import sys

from _js_pins import run as js_run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
globalThis.document ||= { querySelector: () => null, querySelectorAll: () => [], addEventListener: () => {}, createElement: () => ({ setAttribute: () => {} }) };
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const I = await j("i18n.js");
const D = await j("i18n-data.js");
const { OutputCells } = await j("output-cells.js");
const { ModelMark } = await j("model-mark.js");
const { ModelStates } = await j("model-state.js");
const { ModelRoom } = await j("model-room.js");
const t = (key, vars) => I.t(key, vars);
const NOW = 1000;
await I.setLang("ru");
const reset = () => {};

const GPUS = [{ index: 0, name: "NVIDIA GeForce RTX 3090", memoryTotalMiB: "24576", memoryUsedMiB: "3277", memoryFreeMiB: "21197" },
              { index: 1, name: "NVIDIA GeForce RTX 5090", memoryTotalMiB: "32607", memoryUsedMiB: "23391", memoryFreeMiB: "9216" }];
const RUN = { state: "measured", at: 700, healthSeconds: 24.8, vramMiB: [{ card: 1, mib: 31666 }], ramMiB: 4096 };
const FIT = { by: "lastRun", takes: [1], refused: [], words: null };
// An assembly of a group as the answer gives it: parked and asked by nobody, until a pin says otherwise.
const cell = (id, over = {}) => ({ cellId: id, output: "mm:" + id, name: id, lastRun: RUN, mark: "held", card: null, goes: { card: 1, reason: "busy" },
  queue: { waiting: 0, waitingSince: null, running: 0, lastDoneAt: null }, waits: null, cardFit: FIT, ...over });
const group = (cells, over = {}) => ({ id: "g1", hostId: "hotel", cards: [1], sliceMinutes: 1, waitSeconds: 10, on: true, heldBy: [], admits: [], cells,
  switch: { state: "steady", holders: [], next: null, since: null, history: [], lanes: [{ card: 1, state: "steady", holders: [], next: null, since: null }] }, ...over });
const read = (...groups) => ({ answer: { ok: true, groups }, at: 1 });

// The machine: each model by its id — what the scout says of it (`word`), and of its assemblies (`cells`: phase, memory by card, crash, the process). Of a model that
// failed its assembly says `error`.
const PHASE = { failed: "error" };
const world = ({ models = {}, said = read(), heard, node = {}, waiting = [] } = {}) => {
  const host = { id: "hotel", name: "sabre", online: true, gpus: GPUS, engines: [],
    entryModels: Object.entries(models).map(([id, m]) => ({ id, state: m.word || "stopped", loading: !!m.loading, copies: Object.keys(m.cells || { [id]: 1 }).map((c) => ({ id: c })) })),
    servers: Object.entries(models).flatMap(([id, m]) => Object.entries(m.cells || { [id]: m }).map(([c, s]) => ({ cellId: c, phase: s.phase || PHASE[m.word] || m.word || "stopped",
      gpuIndexes: Object.keys(s.mem || {}).map(Number), gpuMem: s.mem || {}, crash: s.crash || null, pid: s.pid ?? null, startedAt: s.startedAt ?? null, ...(s.justFell ? { justFell: true } : {}) }))), ...node };
  const cells = new OutputCells({ nodes: [host] });
  const states = new ModelStates({ cells, said, heard, now: NOW, waiting: (key) => waiting.includes(key) });
  const out = (id) => ({ id: "mm:" + id, upstreamType: "machine", hostId: "hotel", upstreamModel: id });
  return { states, host, of: (id) => states.of(out(id)), room: (id) => new ModelRoom(states.of(out(id))), out };
};
const look = (over, id = "a") => world(over).of(id).look;
// One model `a` of a group on GPU 1: what the machine says, what the group says of it, and of itself.
const member = (word, said = {}, over = {}, more = {}) => ({ models: { a: { word, ...more } }, said: read(group([cell("a", said)], over)) });
const lane = (over) => ({ switch: { state: "steady", holders: [], next: null, since: null, history: [], lanes: [{ card: 1, state: "steady", holders: [], next: null, since: null, ...over }] } });
const spots = (room) => room.spots.map((s) => [s.card, s.mib]);
const said = (room) => [room.words, room.title];
"""

PINS = [
    ("member_looks", "",
     '''({ live: look(member("running", { mark: "open", card: 1 })),
          held: look(member("stopped")),
          asks_by_the_monitor: look({ ...member("stopped"), waiting: ["out:mm:a"] }),
          asks_by_the_group: look(member("stopped", { queue: { waiting: 1, waitingSince: 990, running: 0 } })),
          asks_behind: look(member("stopped", { waits: { reason: "behind", card: 1, first: "b" } })),
          asks_no_room: look(member("stopped", { waits: { reason: "no-room", card: 1 } })),
          asks_its_turn_at_work: look(member("stopped", { waits: { reason: "at-work", card: 1, lacks: [{ of: "card" }], beside: ["b"] } })),
          asks_while_others_leave: look(member("stopped", { waits: { reason: "draining", card: 1, holder: "b" } })),
          asks_a_held_card: look(member("stopped", { waits: { reason: "held", heldBy: [] } })),
          starts_by_the_group: look(member("stopped", { waits: { reason: "starting", card: 1, since: 995, expectSeconds: 25 } })),
          starts_by_the_scout: look(member("starting", { mark: "open" })),
          loads: look(member("running", { mark: "open" }, {}, { loading: true })),
          leaves: look(member("running", { waits: { reason: "leaving", card: 1, next: "b", since: 990 } })),
          leaves_its_lane: look(member("running", {}, lane({ state: "leaving", holders: [{ cellId: "a", since: 900 }] }))) })''',
     '''{"live": "live", "held": "held", "asks_by_the_monitor": "ask", "asks_by_the_group": "ask", "asks_behind": "ask", "asks_no_room": "ask", "asks_its_turn_at_work": "ask",
        "asks_while_others_leave": "ask", "asks_a_held_card": "ask", "starts_by_the_group": "up", "starts_by_the_scout": "up", "loads": "up",
        "leaves": "down", "leaves_its_lane": "down"}''',
     "Модель включённой группы: живая, заглушена, запрос ждёт, встаёт, уступает карту"),

    ("the_group_holds_a_standing_one", "",
     '''({ taken_into_the_group_from_another_card: look(member("running", { card: 0, goes: { card: 0, reason: "on" }, queue: { waiting: 1, waitingSince: 990, running: 1 } })),
          its_stop_is_sent: look(member("running", { waits: { reason: "free", card: 1, expectSeconds: 25 } })), its_card_is_given_up: look(member("running")),
          it_has_just_come_up: look(member("running", { card: 1, waits: { reason: "starting", card: 1, since: 995, expectSeconds: 25 } })),
          it_came_up_after_a_failed_start: look(member("running", { waits: { reason: "failed", error: "out of memory" } })),
          its_requests_are_refused: look(member("running", { mark: "failed", waits: { reason: "failed", error: "out of memory" } })) })''',
     '''{"taken_into_the_group_from_another_card": "down", "its_stop_is_sent": "down", "its_card_is_given_up": "down", "it_has_just_come_up": "up",
        "it_came_up_after_a_failed_start": "up", "its_requests_are_refused": "bad"}''',
     "Движок отвечает, а группа запросы держит: сразу он не ответит никому (#772) — уступает карту, и ту, что вне группы, или только что встал"),

    # The groups were read at 997.4 s, and the reading is not of the start yet: «free» is what they said of a card about to take the model.
    ("a_model_up_before_the_groups_are_read_again", "",
     '''(() => { const said = { waits: { reason: "free", card: 1, expectSeconds: 2 } }, seen = (startedAt, over = {}) => look({ ...member("running", said, {}, { startedAt }), heard: 997.4, ...over });
          return { it_began_after_the_reading: seen(998), in_the_second_of_the_reading: seen(997), it_stood_before_it: seen(996), nobody_said_when_it_began: seen(null),
            another_assembly_of_the_model_began: look({ ...member("running", said, {}, { cells: { a: { startedAt: 990 }, "a-2": { startedAt: 998 } } }), heard: 997.4 }),
            nobody_knows_when_they_were_read: seen(998, { heard: undefined }) }; })()''',
     '''{"it_began_after_the_reading": "up", "in_the_second_of_the_reading": "up", "it_stood_before_it": "down", "nobody_said_when_it_began": "down",
        "another_assembly_of_the_model_began": "down", "nobody_knows_when_they_were_read": "down"}''',
     "Маленькая модель встала раньше, чем страница снова спросила группы (раз в 5 с): она «встаёт», а не «уступает карту» (#772)"),

    # The scout says that it runs, the group holds it, and only the check is answered by it.
    ("a_check_has_the_card", "",
     '''(() => { const seen = (check, said = {}, over = {}, word = "running") => look({ ...member(word, { goes: { card: 1, reason: "free" }, check, ...said }), ...over }), passes = 3;
          return { nobody_asks: seen({ passes }), with_no_loop: seen({ passes: 0 }), loads: seen({ passes }, {}, {}, "starting"),
            asked_by_the_group: seen({ passes }, { queue: { waiting: 1, waitingSince: 990, running: 0 } }), asked_by_the_monitor: seen({ passes }, {}, { waiting: ["out:mm:a"] }),
            gives_way: seen({ passes }, {}, { said: read(group([cell("a", { check: { passes } })], lane({ state: "leaving", holders: [{ cellId: "a", since: 900 }] }))) }),
            its_saved_line_is_refused: seen({ passes }, { mark: "failed", waits: { reason: "failed", error: "x", retryAt: null } }),
            nobody_can_say_the_number: seen({ passes: null, unsure: true }),
            as_it_is_saved: seen({ passes: null }, { mark: "open", goes: { card: 1, reason: "on" } }) }; })()''',
     '''{"nobody_asks": "held", "with_no_loop": "held", "loads": "held", "asked_by_the_group": "ask", "asked_by_the_monitor": "ask", "gives_way": "held",
        "its_saved_line_is_refused": "dead", "nobody_can_say_the_number": "held", "as_it_is_saved": "live"}''',
     "На карте идёт проверка номинаций со своим числом повторов: запросам она не отвечает и сразу уступает. Модель «заглушена», запрос её поднимет, а не «уступает карту» всю проверку (#778)"),

    ("group_switched_off", "",
     '''({ stands: look(member("running", { mark: "off" }, { on: false })), loads: look(member("starting", { mark: "off" }, { on: false })),
          stopped: look(member("stopped", { mark: "off" }, { on: false })), failed: look(member("failed", { mark: "off" }, { on: false })),
          before_the_switch_was_made: look(member("stopped", {}, { on: undefined })) })''',
     '''{"stands": "ending", "loads": "ending", "stopped": "goff", "failed": "goff", "before_the_switch_was_made": "held"}''',
     "Группа выключена: стоящая доводит ответы, остальные сами не встанут"),

    ("does_not_start", "",
     '''(() => { const failed = (over = {}, more = {}) => look(member("stopped", { mark: "failed", waits: { reason: "failed", error: "out of memory", ...over }, ...more }));
        return { refused: failed(), refused_till: failed({ retryAt: 1024 }), for_good: failed({ retryAt: null }),
          nobody_leaves_for_it: failed({}, { place: { card: 1, leaves: [], at: null, why: "failed", alone: false } }),
          refusal_over: failed({}, { mark: "held" }), second_passed: failed({ retryAt: 990 }),
          no_card_takes_it: look(member("stopped", { goes: { card: null, reason: "none" }, cardFit: { by: "lastRun", takes: [], refused: [], words: "a needs 40.0 GiB of a card" } })),
          asked_again: look({ ...member("stopped", { mark: "held", waits: { reason: "failed", error: "x" } }), waiting: ["out:mm:a"] }),
          stands_after_all: look(member("running", { mark: "open", waits: { reason: "failed", error: "x" } })),
          crashed_on_its_card: look(member("failed", { mark: "open" })),
          its_machine_raises_it: look(member("failed", { mark: "open" }, {}, { crash: { count: 1, retryTry: 1 } })),
          its_machine_leaves_it: look(member("failed", {}, {}, { crash: { count: 1, gaveUp: true } })),
          left_and_asked: look({ ...member("failed", {}, {}, { crash: { count: 1, gaveUp: true } }), waiting: ["out:mm:a"] }) }; })()''',
     '''{"refused": "bad", "refused_till": "bad", "for_good": "dead", "nobody_leaves_for_it": "dead", "refusal_over": "again", "second_passed": "again",
        "no_card_takes_it": "dead", "asked_again": "again", "stands_after_all": "live", "crashed_on_its_card": "bad", "its_machine_raises_it": "up",
        "its_machine_leaves_it": "again", "left_and_asked": "ask"}''',
     "Не встаёт: пулы пропускают её до срока, навсегда, или новый запрос попробует снова — и после падения, когда машина её сама не поднимает (#755)"),

    ("outside_the_groups", "",
     '''(() => { const alone = (word, more = {}, over = {}) => look({ models: { a: { word, ...more } }, ...over });
        const held = (over = {}) => ({ said: read(group([cell("b")], { heldBy: [{ cellId: "a", name: "a", cards: [1], barred: "it takes no requests", stopping: true }], ...over })) });
        return { stands: alone("running"), stopped: alone("stopped"), starts: alone("starting"), loads: alone("running", { loading: true }),
          crashed: alone("failed", { crash: { count: 5, gaveUp: true } }), its_machine_raises_it: alone("failed", { crash: { count: 1, retryTry: 1 } }),
          failed_with_no_word: alone("failed"), takes_no_requests: alone("running", {}, held()), takes_none_and_loads: alone("starting", {}, held()),
          holds_the_card_of_a_group_that_is_off: alone("running", {}, held({ on: false, heldBy: [{ cellId: "a", name: "a", cards: [1], barred: null, stopping: false }] })),
          not_said: alone("strange") }; })()''',
     '''{"stands": "live", "stopped": "off", "starts": "up", "loads": "up", "crashed": "dead", "its_machine_raises_it": "up", "failed_with_no_word": "dead",
        "takes_no_requests": "bar", "takes_none_and_loads": "bar", "holds_the_card_of_a_group_that_is_off": "live", "not_said": "untold"}''',
     "Вне групп: живая, выключена, чужая на карте включённой группы, упавшая и та, о которой машина не сказала"),

    ("a_fall_the_machine_has_not_looked_at_yet", "",
     '''(() => { const alone = (more, over = {}) => look({ models: { a: { word: "failed", ...more } }, ...over }), again = { count: 1, reason: "exited (code 1)" };
        return { fell_for_the_first_time: alone({ justFell: true }), fell_again: alone({ justFell: true, crash: again }), its_row_still_has_the_process: alone({ phase: "starting", pid: 49405 }),
          the_groups_did_not_read: alone({ justFell: true }, { said: null }), of_a_group: look(member("failed", {}, {}, { justFell: true })), of_a_group_that_refuses: look(member("failed", { mark: "failed" }, {}, { justFell: true })),
          the_machine_gave_up: alone({ crash: { ...again, count: 4, gaveUp: true } }), the_start_came_to_no_process: alone({}) }; })()''',
     '''{"fell_for_the_first_time": "up", "fell_again": "up", "its_row_still_has_the_process": "up", "the_groups_did_not_read": "up", "of_a_group": "up", "of_a_group_that_refuses": "bad",
        "the_machine_gave_up": "dead", "the_start_came_to_no_process": "dead"}''',
     "Упала только что (#772): машина ещё не сказала, что поднимет её снова, — «сама не запустится» не пишем, пока машина не сдалась"),

    ("machine_or_groups_not_known", "",
     '''(() => { const one = (over) => look({ models: { a: { word: "stopped" } }, ...over }), stands = (over) => look({ models: { a: { word: "running" } }, ...over });
        const fell = (over, crash = { count: 5, gaveUp: true }) => look({ models: { a: { word: "failed", crash } }, ...over });
        const broken = (hostId) => ({ said: { answer: { ok: true, groups: [{ id: "g9", ...(hostId ? { hostId } : {}), unreadable: "its cards do not read" }] } } });
        return { silent: one({ node: { online: false } }), silent_and_stands: stands({ node: { online: false } }), waits_for_its_first_word: stands({ node: { waiting: true } }),
          silent_member: look({ ...member("running", { mark: "open" }), node: { online: false } }),
          silent_by_its_group: ["running", "starting", "stopped", "failed"].map((word) => look(member(word, { mark: "silent", goes: { card: null, reason: "silent" }, waits: { reason: "silent", machine: "sabre", since: 600 } }))),
          no_answer: one({ said: { answer: null, error: "502" } }),
          last_answer_is_kept: one({ said: { ...read(), error: "502" } }), record_broken: one(broken("hotel")), record_broken_and_stands: stands(broken("hotel")),
          record_of_another_machine: one(broken("india")), record_of_no_machine: one(broken("")),
          fell_and_no_answer: fell({ said: { answer: null, error: "502" } }), fell_and_record_broken: fell(broken("hotel")), fell_beside_another_s_record: fell(broken("india")),
          fell_and_is_raised: fell({ said: null }, { count: 1, retryTry: 1 }) }; })()''',
     '''{"silent": "lost", "silent_and_stands": "lost", "waits_for_its_first_word": "lost", "silent_member": "lost",
        "silent_by_its_group": ["lost", "lost", "lost", "lost"],
        "no_answer": "idle", "last_answer_is_kept": "off", "record_broken": "idle", "record_broken_and_stands": "live", "record_of_another_machine": "off",
        "record_of_no_machine": "idle", "fell_and_no_answer": "unsure", "fell_and_record_broken": "unsure", "fell_beside_another_s_record": "dead",
        "fell_and_is_raised": "up"}''',
     "Машина молчит — состояние не известно, и тогда, когда это пока говорит одна группа (#761); группы не прочитаны — не известно, встанет ли сама остановленная и упавшая"),

    ("groups_still_read", "",
     '''(() => { const w = world({ models: { a: { word: "stopped" }, b: { word: "running" }, c: { word: "failed" } }, said: null });
        return [w.of("a").look, w.of("b").look, w.of("c").look, w.of("c").failed, w.states.groupsOf(w.host).unread, w.states.groupsOf(w.host).why]; })()''',
     '''["idle", "live", "unsure", true, "reading", "Читаю группы…"]''',
     "Группы ещё читаются: у остановленной модели кольцо из точек, живая остаётся живой, упавшая — упавшей: сама ли она встанет, не известно"),

    ("why_groups_are_not_known", "",
     '''(() => { const why = (over) => { const w = world({ models: { a: { word: "stopped" } }, ...over }), g = w.states.groupsOf(w.host); return [g.unread, g.why, g.groups.length]; };
        return [why({ said: { answer: null, error: "Караван не ответил (502)" } }), why({ said: { answer: null } }), why({ said: { answer: { ok: true, groups: [group([cell("b")]), { id: "g9", hostId: "hotel", unreadable: "its cards do not read" }] } } }),
          why({ said: read(group([cell("b")]), group([cell("c")], { id: "g2", hostId: "india" })) })]; })()''',
     '''[["silent", "Караван не ответил (502)", 0], ["silent", "Караван не ответил", 0], ["broken", "Запись группы не читается: its cards do not read", 1], ["", "", 1]]''',
     "Причину называют слова страницы машины, прочитанные группы остаются"),

    ("copies_of_one_model", "",
     '''(() => { const of = (first, second, word = "running") => look({ models: { a: { word, cells: { a1: {}, a2: {} } } },
          said: read(group([cell("a1", { output: "mm:a", ...first }), cell("a2", { output: "mm:a", ...second })])) });
        return { one_stands: of({}, { mark: "open", card: 1 }), one_leaves: of({ waits: { reason: "leaving", card: 1, next: "b", since: 990 } }, { mark: "open", card: 1 }), both_parked: of({}, {}, "stopped"), one_gone: look({ models: { a: { word: "stopped" } },
          said: read(group([{ cellId: "a0", output: "mm:a", gone: "its slot is gone" }, cell("a")])) }) }; })()''',
     '''{"one_stands": "live", "one_leaves": "live", "both_parked": "held", "one_gone": "held"}''',
     "У модели 2 сборки в группе: говорит та, что стоит на карте; удалённую запись пропускаем"),

    ("nothing_behind", "", '''[world().states.of(null).look, world().states.of({ id: "mm:x", upstreamType: "machine", hostId: "nowhere", upstreamModel: "x" }).look]''',
     '''["gone", "lost"]''', "Модели или аккаунта больше нет; машины нет на доске — не известно"),

    ("card_held_by_an_outsider", "",
     '''[["held", {}], ["busy", {}], ["busy", { waits: { reason: "held", heldBy: [] } }]].map(([reason, more]) => world(member("stopped", { goes: { card: null, reason }, ...more })).of("a").jammed)''',
     '''[true, false, true]''', "Карту заглушённой модели держит сборка вне группы"),

    ("mark_html", "",
     '''[ModelMark.html("held"), ModelMark.html("bad")]''',
     '''["<i class=\\"pb-mark\\" data-look=\\"held\\" role=\\"img\\" aria-label=\\"заглушена\\" title=\\"заглушена: встанет сама, когда придёт запрос\\"></i>",
         "<i class=\\"pb-mark\\" data-look=\\"bad\\" role=\\"img\\" aria-label=\\"не встаёт\\" title=\\"не встаёт: пулы её пропускают, потом новый запрос попробует снова\\"></i>"]''',
     "Значок называет себя для экранной читалки, подсказка добавляет, что будет с запросом"),

    ("mark_of_a_model_on_its_way_up", "",
     '''[ModelMark.html("up"), ModelMark.html("up", { grouped: false }), ModelMark.html("live", { grouped: false })].map((html) => / title="([^"]*)"/.exec(html)[1])''',
     '''["встаёт на карту: запрос дождётся её", "встаёт на карту", "живая: отвечает сразу"]''',
     "Модель встаёт на карту: в группе запрос её дождётся, вне группы этого не обещает никто — её движок может не слушать порт, пока не загрузит модель"),

    ("mark_words", "",
     '''Object.keys(ModelMark.WORDS).map((look) => [look, ModelMark.word(look), ModelMark.next(look)])''',
     json.dumps([
         ["live", "живая", "отвечает сразу"],
         ["held", "заглушена", "встанет сама, когда придёт запрос"],
         ["ask", "заглушена, запрос уже ждёт", "встанет сама, когда освободится карта"],
         ["up", "встаёт на карту", "запрос дождётся её"],
         ["down", "уступает карту", "станет заглушённой"],
         ["ending", "доводит ответы", "группа выключена, сама не встанет"],
         ["bar", "не принимает запросы", "стоит на карте включённой группы, в которой её нет"],
         ["bad", "не встаёт", "пулы её пропускают, потом новый запрос попробует снова"],
         ["again", "не встаёт", "новый запрос попробует запустить её снова"],
         ["dead", "не встаёт", "сама не запустится, пулы её пропускают"],
         ["unsure", "не встаёт", "встанет ли сама, не известно: группы не прочитаны"],
         ["goff", "группа выключена", "сама не встанет, запросы получают отказ"],
         ["off", "выключена", "сама не встанет, пулы её пропускают"],
         ["idle", "остановлена", "встанет ли сама, не известно: группы не прочитаны"],
         ["lost", "не известно", "машина не отвечает"],
         ["untold", "не известно", "машина не говорит, что с моделью"],
         ["gone", "такой больше нет", "пул её пропускает"],
     ], ensure_ascii=False),
     "Слова каждого значка стоят в одной таблице"),

    ("six_languages", "",
     '''await (async () => { const M = await D.allMessages(), keys = Object.values(ModelMark.WORDS).flat();
        const ours = Object.keys(M.en).filter((k) => /^pb(Mark|Size)/.test(k));
        const holes = (text) => [...String(text).matchAll(/\\{(\\w+)[},]/g)].map((m) => m[1]).sort().join(",");
        const bad = []; for (const k of new Set([...keys, ...ours])) for (const code of ["en", "zh", "es", "de", "ru", "ar"]) {
          if (!M[code][k] || holes(M[code][k]) !== holes(M.en[k])) bad.push(`${code}.${k}`); }
        return bad; })()''',
     '''[]''', "Слова значков и памяти есть на 6 языках"),

    # ── the memory
    ("sizes_by_state", "",
     '''(() => { const w = (over, id) => said(world(over).room(id || "a"));
        return { live: w(member("running", { mark: "open", card: 1 }, {}, { mem: { 1: 22976 } })), held: w(member("stopped")),
          up: w(member("starting", { mark: "open", card: 1 }, {}, { mem: { 1: 900 } })),
          down: w(member("running", { waits: { reason: "leaving", card: 1, next: "b" } }, {}, { mem: { 1: 22976 } })),
          ending: w(member("running", { mark: "off" }, { on: false }, { mem: { 1: 22976 } })),
          bad: w(member("stopped", { mark: "failed", waits: { reason: "failed", error: "x" } })), goff: w(member("stopped", { mark: "off" }, { on: false })),
          bar: w({ models: { a: { word: "running", mem: { 1: 14541 } } }, said: read(group([cell("b")], { heldBy: [{ cellId: "a", cards: [1], barred: "no", stopping: true }] })) }),
          never: w(member("stopped", { lastRun: { state: "unmeasured" } })), stale: w(member("stopped", { lastRun: { ...RUN, state: "stale" } })),
          outside: w({ models: { a: { word: "running", mem: { 0: 582 } } } }), outside_starts: w({ models: { a: { word: "starting", mem: { 0: 2048 } } } }) }; })()''',
     json.dumps({
         "live": ["22,4\u00a0ГиБ", "Занимает сейчас"],
         "held": ["30,9\u00a0ГиБ · ≈25\u00a0с", "Заняла при прошлом запуске"],
         "up": ["30,9\u00a0ГиБ · стартует", "Заняла при прошлом запуске"],
         "down": ["22,4\u00a0ГиБ · уступает", "Занимает сейчас"],
         "ending": ["22,4\u00a0ГиБ · доводит ответы", "Занимает сейчас"],
         "bad": ["30,9\u00a0ГиБ", "Заняла при прошлом запуске"],
         "goff": ["30,9\u00a0ГиБ", "Заняла при прошлом запуске"],
         "bar": ["14,2\u00a0ГиБ · не принимает запросы", "Занимает сейчас"],
         "never": ["размер не измеряли", "Размер не измеряли: Караван сначала освободит карту, потом запустит модель"],
         "stale": ["30,9\u00a0ГиБ до изменений", "Замер прошлого запуска. С тех пор настройки поменяли"],
         "outside": ["0,6\u00a0ГиБ", "Занимает сейчас"],
         "outside_starts": ["2,0\u00a0ГиБ · стартует", "Занимает сейчас"],
     }, ensure_ascii=False),
     "Память справа: сколько держит сейчас, сколько заняла в прошлый раз, и что с моделью"),

    ("live_not_measured", "",
     '''(() => { const one = (more, lastRun = RUN) => { const r = world(member("running", { mark: "open", card: 1, lastRun }, {}, more)).room("a"); return [...said(r), spots(r)]; };
        return [one({}), one({ mem: { 1: 0 } }), one({}, { state: "unmeasured" })]; })()''',
     '''[["30,9\u00a0ГиБ", "Заняла при прошлом запуске", [[1, 31666]]], ["30,9\u00a0ГиБ", "Заняла при прошлом запуске", [[1, 31666]]],
         ["размер не измеряли", "Размер не измеряли", [[1, null]]]]''',
     "Память живой модели не измерили — стоит память её последнего запуска"),

    ("copies_are_summed_on_a_card", "",
     '''(() => { const r = world({ models: { a: { word: "running", cells: { a1: { mem: { 0: 2048 } }, a2: { mem: { 0: 1024, 1: 512 } }, a3: { phase: "stopped" } } } } }).room("a");
        return [spots(r), r.words]; })()''',
     '''[[[0, 3072], [1, 512]], "3,5\u00a0ГиБ"]''', "Память модели с копиями — сумма копий на каждой карте"),

    ("card_of_a_parked_model", "",
     '''(() => { const at = (over, gr = {}) => spots(world(member("stopped", { cardFit: { takes: [0, 1], refused: [], words: null }, ...over }, { cards: [0, 1], ...gr })).room("a"));
        return { the_controller_names_it: at({ goes: { card: 0, reason: "free" } }), its_place: at({ goes: { card: null, reason: "busy" }, place: { card: 0, leaves: [], at: null, why: null } }),
          of_its_last_run: at({ goes: { card: null, reason: "busy" } }), the_first_that_takes_it: at({ goes: { card: null, reason: "busy" }, lastRun: { state: "unmeasured" } }),
          the_only_one: at({ goes: null, cardFit: null, lastRun: { state: "unmeasured" } }, { cards: [1] }), nobody_says: at({ goes: null, cardFit: null, lastRun: { state: "unmeasured" } }),
          pair: at({ goes: { card: null, reason: "busy" }, cardFit: { takes: [], refused: [], words: null, pair: [0, 1] }, lastRun: { ...RUN, vramMiB: [{ card: 0, mib: 20480 }, { card: 1, mib: 27648 }] } }),
          pair_never_ran: at({ goes: { card: null, reason: "busy" }, cardFit: { takes: [], refused: [], words: null, pair: [0, 1] }, lastRun: { state: "unmeasured" } }) }; })()''',
     '''{"the_controller_names_it": [[0, 31666]], "its_place": [[0, 31666]], "of_its_last_run": [[1, 31666]], "the_first_that_takes_it": [[0, null]], "the_only_one": [[1, null]],
         "nobody_says": [], "pair": [[0, 20480], [1, 27648]], "pair_never_ran": [[0, null], [1, null]]}''',
     "Карта заглушённой модели: её называет Караван, иначе карта прошлого запуска, иначе первая подходящая"),

    ("machine_went_silent", "",
     '''(() => { const w = world({ node: { online: false }, models: { a: { word: "running", mem: { 1: 8192 } }, b: { word: "starting", mem: { 1: 1024 } }, c: {}, d: { word: "failed", mem: { 1: 512 } } } });
        return ["a", "b", "c", "d"].map((id) => [w.of(id).look, w.of(id).stood, w.of(id).stands, spots(w.room(id))]); })()''',
     '''[["lost", true, false, [[1, 8192]]], ["lost", true, false, [[1, 1024]]], ["lost", false, false, []], ["lost", false, false, []]]''',
     "Машина замолчала: известно, кто и на какой карте стоял, когда её слышали в последний раз; что стоит сейчас — никто не говорит"),

    ("a_very_small_model", "",
     '''[60, 102, 103, 1000].map((mib) => world({ models: { a: { word: "running", mem: { 0: mib } } } }).room("a").words)''',
     '''["0,06\u00a0ГиБ", "0,1\u00a0ГиБ", "0,1\u00a0ГиБ", "1,0\u00a0ГиБ"]''', "Память меньше 0,1\u00a0ГиБ не становится нулём"),

    ("cards_words", "",
     '''(() => { const w = world({ models: { a: { word: "running", mem: { 0: 20480, 1: 27648 } }, b: { word: "running", mem: { 1: 100 } }, c: { word: "running" } } });
        return ["a", "b", "c"].map((id) => [w.room(id).label, w.room(id).words]); })()''',
     '''[["GPU 0 + 1", "47,0\u00a0ГиБ"], ["GPU 1", "0,1\u00a0ГиБ"], ["", "размер не измеряли"]]''',
     "Модель на двух картах подписана «GPU 0 + 1», модель без карты подписи не имеет"),

    ("former_version", "",
     '''await (async () => {
        const { ModelPanel } = await j("model-panel.js");
        const text = (run) => {
          const room = world(member("stopped", { lastRun: { ...RUN, ...run } })).room("a");
          const panel = Object.assign(Object.create(ModelPanel.prototype), { room, cards: [] });
          return [room.words, room.title, room.load, panel.share];
        };
        const bad = [];
        try {
          for (const lang of ["ru", "en", "de", "es", "zh", "ar"]) {
            await I.setLang(lang);
            if (!text({ formerVersion: "b10" }).every((word) => word.includes("b10") && !word.includes("{"))) bad.push(lang);
          }
        } finally { await I.setLang("ru"); }
        return [bad, text({ formerVersion: "b10" }), text({ state: "stale" })];
     })()''',
     json.dumps([[], ["30,9\u00a0ГиБ на b10", "Замер прошлого запуска на прежней версии движка, b10", "≈25\u00a0с на b10", "30,9\u00a0ГиБ на b10"],
                 ["30,9\u00a0ГиБ до изменений", "Замер прошлого запуска. С тех пор настройки поменяли", "≈25\u00a0с до изменений", "30,9\u00a0ГиБ до изменений"]], ensure_ascii=False),
     "Маршрутизация различает замер другой версии и замер прежних настроек на шести языках"),

    ("load_time", "",
     '''[{}, { lastRun: { ...RUN, state: "stale" } }, { lastRun: { state: "unmeasured" } }].map((over) => world(member("stopped", over)).room("a").load)''',
     '''["≈25\u00a0с", "≈25\u00a0с до изменений", ""]''', "Время загрузки: замер, замер до изменений, пусто — не измеряли"),
]


def main():
    return js_run("js model-state", "_js_model_state_probe.mjs", PREAMBLE, PINS)


if __name__ == "__main__":
    sys.exit(main())
