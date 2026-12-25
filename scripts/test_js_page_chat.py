#!/usr/bin/env python3
"""A conversation with an assembly of an on-demand group, stopped or not, on its machine's page (static/js/cell-chat.js, issue #746).

The person writes to a model that stands; the message waits its turn in the group's queue, the caravan changes the model on the card by its
own rule, and the answer comes into the same conversation. The pins press what the page draws and read what a person sees, in the small page
of scripts/_js_dom.mjs: the field over the whole life of a message, what waits and «Cancel», the text and the pictures back in the field for
every way it can end, the reason in the page's language and again in another one, and that the element with the keyboard, the caret and the
history's scroll are the very same after a second's beat. What the assemblies outside groups do is scripts/test_js_cell_chat.py; the life of a
message on the wire is scripts/test_js_cell_message.py; a real browser is scripts/test_js_page_chat_chrome.py.

Run: python3 scripts/test_js_page_chat.py
"""
import json
import sys

from _js_pins import run as js_run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
import { Page, seen } from "./_js_dom.mjs";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const I = await j("i18n.js");
const { OnDemandGroup } = await j("on-demand.js");
const { OnDemandTalk } = await j("on-demand-talk.js");
const { CellMessages } = await j("cell-message.js");
const { CellChat } = await j("cell-chat.js");
const settle = async (times = 4) => { for (let i = 0; i < times; i += 1) await new Promise((done) => setImmediate(done)); };
const refusal = (status, error, more = {}) => Object.assign(new Error(error), { status, data: { error, ...more } });

// ─────────────── the group as the controller says it: a Qwen4 on GPU 1 answers, a Qwen3.8 is written to
const RUN = { state: "measured", at: 700, healthSeconds: 24.6, vramMiB: [{ card: 1, mib: 20480 }], ramMiB: 4096 };
const QUEUE = { waiting: 0, waitingSince: null, running: 0, lastDoneAt: null };
const cell = (cellId, name, over = {}) => ({ cellId, output: "mm:" + cellId, name, mark: "held", lastRun: RUN, queue: QUEUE, waits: null,
  goes: { card: 1, reason: "busy" }, cardFit: { takes: [1], refused: [] }, ...over });
const holds = (cellId, over = {}) => ({ card: 1, state: "steady", holders: [{ cellId, since: 800 }], next: null, since: null, ...over });
const ON = { goes: { card: 1, reason: "on" } };
/** Who leaves the card for the one written to and when, or that nobody does, in the controller's words (`place`, issue #751). */
const GIVES = { place: { card: 1, leaves: [{ cellId: "c1", at: 1010 }], at: 1010, why: null, alone: false } };
const NOBODY = { place: { card: 1, leaves: [], at: null, why: "no-room", alone: false } };
/** What the controller says at each step of the swap: the reading's `mine` and the card's lane. */
const STEP = {
  busy: [GIVES, holds("c1")],
  noRoom: [{ ...GIVES, waits: { reason: "no-room", card: 1, expectSeconds: 24.6 } }, holds("c1")],
  // The rule weighed the one on the card and keeps it: even without it there is no room.
  stuck: [{ ...NOBODY, waits: { reason: "no-room", card: 1, expectSeconds: 24.6 } }, holds("c1")],
  starting: [{ ...ON, waits: { reason: "starting", card: 1, since: 988, expectSeconds: 24.6 } }, { ...holds("c1"), state: "starting", holders: [], next: "c2", since: 988 }],
  clears: [{ ...ON, waits: { reason: "draining", card: 1, holder: "c1", since: 990, expectSeconds: 24.6 } }, { ...holds("c1"), state: "draining", next: "c2", since: 990 }],
  on: [ON, holds("c2")],
  failed: [{ mark: "failed", goes: { card: null, reason: "failed" }, waits: { reason: "failed", error: "exit 1" } }, { ...holds("c1"), holders: [] }],
  // The next start after a failed one: the controller names the old failure first, and the card's own lane says what goes on.
  againClears: [{ ...ON, waits: { reason: "failed", error: "exit 1" } }, { ...holds("c1"), state: "draining", next: "c2", since: 990 }],
  againStarts: [{ ...ON, waits: { reason: "failed", error: "exit 1" } }, { ...holds("c1"), state: "starting", holders: [], next: "c2", since: 988 }],
  none: [{ goes: { card: null, reason: "none" }, cardFit: { takes: [], needMiB: 30720, refused: [{ card: 1, reason: "small", totalMiB: 24576 }] } }, holds("c1")],
};
const groupOf = (step, over = {}, now = 1000) => new OnDemandGroup({ id: "g1", hostId: "hotel", on: true, cards: [1], sliceMinutes: 2, waitSeconds: 10, heldBy: [],
  cells: [cell("c1", "Qwen4", { ...ON, mark: "open", queue: { ...QUEUE, running: 1, lastDoneAt: 990 } }), cell("c2", "Qwen3.8", STEP[step][0])],
  switch: { state: "steady", holders: [], next: null, since: null, lanes: [STEP[step][1]], history: [] }, ...over }, now);

const ANSWER = { mode: "text-chat", status: 200, text: "Hello! I am Qwen3.8.", ms: { first: 100, total: 600 }, tokens: { read: 20, written: 31 }, speed: { read: 300, written: 96.4 } };
/** The page of the assembly c2 (and of c1 beside it, when the pin shows that one), its controller scripted by the pin. `step` names the reading
 *  of the group; `running` and `loading` are what the board's own reading says of the assembly: it answers, or its process is on the way. */
const stand = ({ step = "busy", running = false, loading = false, silent = false, meanwhile, over = {}, script = {}, vision = null, trial = false } = {}) => {
  const s = { step, running, loading, silent, meanwhile, over, now: 1000, wire: [], beacons: [], refreshed: 0, clock: 5_000_000, timers: new Map(), held: [], vision, trial };
  const next = (list) => (list.length > 1 ? list.shift() : list[0]);
  const kindOf = (path, method) => (path === "/api/cell-talk" ? "straight" : path.endsWith("/cancel") ? "cancel" : method === "POST" ? "send" : "ask");
  const DEFAULTS = { send: { id: "m1", state: "waiting", waitedSeconds: 0 }, ask: { state: "waiting", waitedSeconds: 1 }, cancel: { state: "cancelled" }, straight: ANSWER };
  const call = async (path, options = {}) => {
    const kind = kindOf(path, options.method);
    const body = typeof options.body === "string" ? JSON.parse(options.body) : options.body;
    s.wire.push(kind === "ask" ? [kind] : [kind, body]);
    const said = next(script[kind] ||= [DEFAULTS[kind]]);
    const answer = said === "hang" ? await new Promise((done) => s.held.push(done)) : typeof said === "function" ? said(s) : said;
    if (answer instanceof Error) throw answer;
    return answer;
  };
  let timers = 0;
  const messages = new CellMessages({ call, now: () => s.clock, every: (fn) => { s.timers.set(timers += 1, fn); return timers; }, stop: (id) => s.timers.delete(id),
    beacon: (url, body) => { s.beacons.push([url, body]); return true; }, number: () => "m1" });
  s.chat = new CellChat({ call, messages });
  // What the page writes anew is one part of it (the board's own container); the reader's line stands beside it.
  s.doc = new Page("<main></main>"); s.doc.defaultView = new Page();
  // The screen is 900 high, the room's tabs end at 600; the row that waits and «Send» stand `low` under the screen's lower edge, until something is brought into sight.
  let met = 0; s.low = 40; s.doc.defaultView.innerHeight = 900;
  s.doc.placed = (el) => { if (s.doc.brought.length > met) { met = s.doc.brought.length; s.low = 0; } return { top: 600, bottom: el.matches('[role="tablist"]') ? 600 : 900 + (el.matches("[data-cell-chat-wait], [data-cell-chat-send]") ? s.low : 0) }; };
  s.draws = (html) => { s.doc.querySelector("main").innerHTML = html; };
  // The assembly c2's talk, off the reading of this moment; c1 is the group's too, on its card. Off the group (`step` ""), neither has one.
  const talk = (cellId) => { if (!s.step) return null; const g = groupOf(s.step, s.over, s.now); return OnDemandTalk.of(g, g.member(cellId), { silent: s.silent, running: cellId === "c1" || s.running, loading: s.loading }); };
  s.chat.bind(s.doc, { format: (n) => n.toFixed(1), talk, silent: () => s.silent,
    // `meanwhile`: what the groups say once they are read again after a message ended; `late` — that reading is still on its way; `unread` — it did not come.
    refresh: async () => { s.refreshed += 1; await s.late; if (s.unread) return false; if (s.meanwhile !== undefined && !messages.of("c2")) s.step = s.meanwhile; return true; } });
  const section = (cellId) => s.chat.html(cellId, { running: cellId === "c1" || s.running, carried: 8, model: cellId + ".gguf", vision: s.vision, trial: s.trial });
  // The Power step's block: its card with the tabs over it, in the one room that scrolls (launch-cell-stage.js).
  const block = (html) => `<input data-elsewhere><div data-build-stage class="launch-stage"><div class="launch-stage-list" data-stage-list><div class="stage-card"><div role="tablist"></div>${html}</div></div></div>`;
  /** The page's own drawing: the block written again, whole, with the conversation of `cellId`; `stale` — the words of a drawing made before. */
  s.show = (cellId = "c2", stale = null) => { s.stale = stale ?? section(cellId); s.draws(block(s.stale)); s.chat.page.mounted(s.doc); return s; };
  /** The page drawn whole under a person, as machine-head.js MachinePanes.replace does it: the keyboard is asked for, everything is written, the
   *  keyboard is given back, and what stands in the block is brought to its moment. */
  s.drawn = () => { const held = s.chat.page.held(s.doc); s.draws(block(section("c2"))); if (held) s.chat.page.resume(s.doc.body, held); s.chat.page.mounted(s.doc); return s; };
  /** What a person at the field has: the conversation's state, its parts, the field with its caret, whether the cursor is in it, and what is shut. */
  s.at = () => { const box = s.hook("cell-chat-draft"); return { state: s.state(), order: s.order(), field: box && [box.value, box.selectionStart, box.selectionEnd, box.disabled], held: !!box && s.doc.activeElement === box,
    shut: [s.hook("cell-chat-send")?.disabled ?? null, s.of("[data-cell-chat-file]")?.disabled ?? null] }; };
  /** The log is open on the card, or another step: the conversation is off the page. */
  s.away = () => { s.draws(block("")); s.chat.page.mounted(s.doc); return s; };
  s.room = () => s.of("[data-stage-list]");
  s.scroll = (top) => { s.room().scrollTop = top; s.doc.fire("scroll", { target: s.room() }); return s; };
  s.section = section;
  s.of = (sel) => s.doc.querySelector(sel);
  s.hook = (name) => s.doc.querySelector(`[data-t="${name}"]`);
  s.words = (name) => { const el = s.hook(name); return el ? seen(el) : null; };
  s.all = () => seen(s.hook("cell-chat"));
  s.state = () => s.hook("cell-chat").getAttribute("data-t-state");
  s.box = () => { const box = s.hook("cell-chat-draft"); return box && { value: box.value, shut: box.disabled }; };
  /** What the talk is made of, from top to bottom, by its hooks. */
  s.order = () => s.hook("cell-chat").children.map((el) => el.getAttribute("data-t") || el.classes[0]);
  s.write = async (text = "2+2?") => { s.doc.type('[data-t="cell-chat-draft"]', text); s.doc.press('[data-t="cell-chat-send"]'); await settle(); return s; };
  /** The page's next drawing, some seconds later, with what is known by then. */
  s.later = (now = {}) => { Object.assign(s, now); s.chat.page.mounted(s.doc); return s; };
  /** What a person whose message came back reads: over the field, why it came back, and the field. */
  s.told = () => [s.words("cell-chat-over"), s.words("cell-chat-refused"), s.box()?.value ?? null];
  s.beat = async (times = 1) => { for (let i = 0; i < times; i += 1) { s.clock += 1000; for (const fn of [...s.timers.values()]) fn(); await settle(); } return s; };
  s.sent = () => s.wire.filter(([kind]) => kind !== "ask");
  s.voice = () => s.hook("cell-chat-status")?.textContent ?? null;
  return s.show();
};
/** What `say` gives in Russian, then in English — of a stand made anew for each. */
const both = async (say) => { const words = {}; try { for (const code of ["ru", "en"]) { await I.setLang(code); words[code] = await say(); } } finally { await I.setLang("en"); } return words; };
/** A message that ends as `end`, the first time the page asks after it; what the page shows then. `at` — the group's reading at that moment. */
const ends = async (end, { at = "busy", text = "2+2?", ...more } = {}) => { const s = stand({ script: { ask: [end] }, ...more }); await s.write(text); s.step = at; await s.beat(); return s; };
const PICTURE = { name: "cat.png", type: "image/png", size: 4, data: "UklGRg==" };
const reset = () => {};
"""

PINS = [
    # ─────────────────────────────── Т1: the field of a stopped model
    ("a_stopped_model_is_written_to", "",
     '''await both(async () => { const s = stand(); return { state: s.state(), order: s.order(), over: s.words("cell-chat-over"), lead: seen(s.of(".cw-lead")), box: s.box(),
          send: [s.words("cell-chat-send"), s.hook("cell-chat-send").disabled], off: s.all().includes(I.t("cwChatOff")) }; })''',
     json.dumps({"ru": {"state": "idle", "order": ["cell-chat-over", "cw-lead", "cell-chat-draft", "cw-chat-foot"],
                        "over": "Модель стоит. Напишите ей, и Караван сам поставит её на GPU 1. Сейчас на карте Qwen4. Она закончит свои ответы и уступит карту. Старт ≈25 с.",
                        "lead": "Прямо в сборку, мимо пулов и их маршрутов · на вход: текст, картинки? · на выход: текст", "box": {"value": "", "shut": False}, "send": ["Отправить", False], "off": False},
                 "en": {"state": "idle", "order": ["cell-chat-over", "cw-lead", "cell-chat-draft", "cw-chat-foot"],
                        "over": "The model is stopped. Write to it, and the caravan puts it on GPU 1 itself. Qwen4 is on the card now. It finishes its answers and gives the card up. A start takes ≈25 s.",
                        "lead": "Straight to the assembly, past the pools and their routes · in: text, pictures? · out: text", "box": {"value": "", "shut": False}, "send": ["Send", False], "off": False}}, ensure_ascii=False),
     "Т1, макет 1: слова над полем стоят первыми, поле и «Отправить» открыты, слов «Сборка не работает» нет"),

    ("the_words_stand_by_the_field_once_there_is_a_history", "",
     '''await (async () => { const s = stand(); s.chat.keep("c2", { turns: [{ role: "user", text: "q1" }, { role: "assistant", text: "a1" }] }); s.show(); const talked = s.order();
        await s.write(); const waits = s.order(); s.doc.press('[data-t="cell-chat-cancel"]'); await settle(); return { talked, waits, back: s.order(), first: s.words("cell-chat-over").split(".")[0] }; })()''',
     '''{"talked": ["cw-lead", "cw-chat-turns", "cell-chat-over", "cell-chat-draft", "cw-chat-foot"],
        "waits": ["cw-lead", "cw-chat-turns", "cell-chat-wait", "cell-chat-draft", "cw-chat-foot"],
        "back": ["cw-lead", "cw-chat-turns", "cell-chat-over", "cell-chat-refused", "cell-chat-draft", "cw-chat-foot"], "first": "The model is stopped"}''',
     "Т1 у разговора с историей: слова «модель стоит» — сразу над полем, а не над всей историей, где их не видно; причина отмены — между ними и полем"),

    ("a_block_at_its_field_stays_there", "",
     '''(() => { const s = stand(); const block = s.room;
        // The model leaves its card: the words come, and the block is 60 higher with them.
        const leaves = (top, anew, high = 640) => { Object.assign(s, { step: "on", running: true }); s.show(); const el = block(); Object.defineProperty(el, "scrollHeight", { get: () => high + (el.querySelector('[data-t="cell-chat-over"]') ? 60 : 0) });
          el.scrollTop = top; s.doc.fire("scroll", { target: el }); Object.assign(s, { step: "busy", running: false }); if (anew) s.show(); else s.chat.page.mounted(s.doc); return block().scrollTop; };
        return { inPlace: [340, 120, 0].map((top) => leaves(top, false)), anew: [340, 120, 0].map((top) => leaves(top, true)), whole: leaves(0, false, 300) }; })()''',
     '''{"inPlace": [700, 120, 0], "anew": [640, 120, 0], "whole": 0}''',
     "человек стоит у поля, в конце блока: слова появились над полем — поле и «Отправить» остались перед глазами; стоял выше — блок не двигается."
     " Блок, который помещался целиком, читают сверху: он не прыгает в конец, когда вырос"),

    ("the_field_is_described_by_the_words_over_it", "",
     '''(() => { const s = stand(); const box = s.hook("cell-chat-draft"), over = s.hook("cell-chat-over"); const on = stand({ step: "on", running: true });
        return [box.getAttribute("aria-label"), box.getAttribute("aria-describedby") === over.getAttribute("id") && !!over.getAttribute("id"),
                on.hook("cell-chat-over"), on.hook("cell-chat-draft").hasAttribute("aria-describedby"), on.state()]; })()''',
     '["Message to the model", true, null, false, "idle"]',
     "диктор, войдя в поле, читает и слова над ним; у модели на карте слов нет, и ссылки на пустое место тоже"),

    # ─────────────────────────────── Т2, Т3: the message waits
    ("send_puts_it_into_the_queue", "",
     '''await both(async () => { const s = stand(); s.chat.keep("c2", { attachments: [PICTURE] }); s.show(); await s.write("  2+2?  "); const took = s.refreshed; s.step = "noRoom"; s.show(); await s.beat(12);
        return { wire: s.sent(), took, state: s.state(), order: s.order(), log: seen(s.of(".cw-chat-turns")), wait: s.words("cell-chat-wait"), name: s.hook("cell-chat-wait").getAttribute("aria-label"),
          box: s.box(), send: s.hook("cell-chat-send").disabled, pick: s.of("[data-cell-chat-file]").disabled, clear: s.hook("cell-chat-clear") }; })''',
     json.dumps({"ru": {"wire": [["send", {"cellId": "c2", "mode": "text-chat", "text": "2+2?", "history": [], "attachments": [{"name": "cat.png", "type": "image/png", "data": "UklGRg=="}], "id": "m1"}]],
                        "took": 1, "state": "waiting", "order": ["cw-lead", "cw-chat-turns", "cell-chat-wait", "cell-chat-draft", "cw-chat-foot"], "log": "2+2?",
                        "wait": "Сообщение ждёт очереди · 1 с Отменить Перестановка на GPU 1 · после ответа Qwen4 и 10 с тишины отрезок 2:00 прошёл ответ Qwen4 загрузка ≈25 с",
                        "name": "Сообщение ждёт очереди", "box": {"value": "", "shut": True}, "send": True, "pick": True, "clear": None},
                 "en": {"wire": [["send", {"cellId": "c2", "mode": "text-chat", "text": "2+2?", "history": [], "attachments": [{"name": "cat.png", "type": "image/png", "data": "UklGRg=="}], "id": "m1"}]],
                        "took": 1, "state": "waiting", "order": ["cw-lead", "cw-chat-turns", "cell-chat-wait", "cell-chat-draft", "cw-chat-foot"], "log": "2+2?",
                        "wait": "The message waits its turn · 1 s Cancel Swap on GPU 1 · after Qwen4 answers and 10 s of quiet slice of 2:00 over Qwen4 answers loading ≈25 s",
                        "name": "The message waits its turn", "box": {"value": "", "shut": True}, "send": True, "pick": True, "clear": None}}, ensure_ascii=False),
     "Т2, Т3, макет 2: сообщение уходит в очередь группы, а не прямо в сборку; под вопросом — ожидание с секундами, «Отменить» и полоса «Маршрутизации»;"
     " поле, «Приложить картинку» и «Отправить» закрыты, «Очистить разговор» нет; имя ожидания для диктора — без секунд"),

    ("it_is_brought_into_sight_once", "",
     '''await (async () => { const s = stand(); await s.write(); const rows = () => s.doc.brought.filter((el) => el === s.hook("cell-chat-wait")).length; const sent = rows(); await s.beat(3); s.chat.page.mounted(s.doc); return [sent, rows()]; })()''',
     "[1, 1]", "ожидание само встаёт в видимую часть блока, когда сообщение ушло; дальше блок под человеком не двигается"),

    ("it_stays_on_the_screen_when_the_page_grows_over_it", "",
     '''await (async () => { const s = stand(); await s.write(); const at = [s.doc.brought.length]; const now = () => at.push(s.doc.brought.length);
        s.low = 9; s.chat.page.mounted(s.doc); now(); s.low = 9; await s.beat(); now(); await s.beat(3); s.chat.page.mounted(s.doc); now(); return [at, s.doc.brought.every((el) => el === s.hook("cell-chat-wait"))]; })()''',
     "[[1, 2, 3, 3], true]", "шапка машины стала выше, когда модель начала грузиться, и на телефоне увела ожидание за край экрана: отрисовка страницы или следующая секунда"
     " возвращает его, а пока оно видно — страницу никто не двигает"),

    ("a_person_who_scrolled_away_is_left_there", "",
     '''await (async () => { const s = stand(); await s.write(); const at = []; const now = () => at.push(s.doc.brought.length); const scroll = (low) => { s.low = low; s.doc.fire("scroll", { target: s.doc }); };
        scroll(300); await s.beat(2); s.chat.page.mounted(s.doc); now(); scroll(0); s.low = 9; await s.beat(); now(); scroll(300); await s.beat(); now();
        s.show("c1"); s.low = 300; s.show("c2"); now(); scroll(300); s.doc.press('[data-t="cell-chat-cancel"]'); await settle(); now(); await s.write("again?"); now(); return at; })()''',
     "[1, 2, 2, 3, 3, 4]", "человек сам прокрутил страницу в другое место — его не дёргают ни отрисовка, ни секунда; вернулся к ожиданию — оно снова держится на экране; открыл"
     " другую сборку и вернулся, написал новое сообщение — ожидание видно сразу, где бы он ни стоял"),

    ("one_taller_than_its_place_is_brought_once", "",
     '''await (async () => { const s = stand(); s.doc.placed = (el) => ({ top: 100, bottom: el.matches("[data-cell-chat-wait]") ? 1200 : 900 }); await s.write(); await s.beat(3); s.chat.page.mounted(s.doc); return s.doc.brought.length; })()''',
     "1", "ожидание выше экрана целиком не покажешь: его показали один раз и больше страницу не двигают"),

    ("the_field_is_before_the_eyes_after_an_answer", "",
     '''await (async () => { const RUNS = { step: "", running: true, script: { straight: ["hang"] } }, comes = (end) => ({ script: { ask: [(s) => { s.low = 120; return end; }] } });
        // What is brought into sight when the message is sent, meanwhile, and when it has ended — its end stands 120 under the edge —, and what has the keyboard then.
        const run = async (more, meanwhile = () => {}) => { const s = stand(more), at = []; let met = 0; const now = () => { at.push(s.doc.brought.slice(met).map((el) => el.getAttribute("data-t").slice(10)).join(" ")); met = s.doc.brought.length; };
          await s.write(); now(); await meanwhile(s); now(); for (const done of s.held.splice(0)) { s.low = 120; done(ANSWER); } await settle(); await s.beat(); now(); return [...at, s.doc.activeElement.getAttribute("data-t")]; };
        const away = (s) => { s.low = 300; s.doc.fire("scroll", { target: s.doc }); s.drawn(); };
        return { runs: await run(RUNS), queued: await run(comes({ state: "done", waitedSeconds: 38, answer: ANSWER })), cameBack: await run(comes({ state: "refused", reason: "off", error: "off" })), drawn: await run(RUNS, (s) => { s.low = 30; s.drawn(); }), returned: await run(RUNS, (s) => { away(s); s.low = 0; s.doc.fire("scroll", { target: s.doc }); }),
          away: await run(RUNS, away), elsewhere: await run(RUNS, (s) => s.of("[data-elsewhere]").focus()) }; })()''',
     '''{"runs": ["send", "", "send", "cell-chat-draft"], "queued": ["wait", "", "send", "cell-chat-draft"], "cameBack": ["wait", "", "send refused", "cell-chat-draft"], "drawn": ["send", "send", "send", "cell-chat-draft"],
        "returned": ["send", "", "send", "cell-chat-draft"], "away": ["send", "", "", "cell-chat-draft"], "elsewhere": ["send", "", "", null]}''',
     "ответ встал над полем и столкнул его под край низкого окна: «Отправить» с полем возвращаются на экран — после отправки и после ответа, у работающей модели и у модели из очереди;"
     " сообщение вернулось — последней показана причина; negative: человек прокрутил страницу к другой её части или пишет в другом месте — страница стоит"),

    ("what_is_seen_whole", "",
     '''(() => { const s = stand(); s.draws(`<div class="ui-win-body"><div data-stage-list><div role="tablist"></div><p data-cell-chat-wait></p></div></div>`); const row = s.of("[data-cell-chat-wait]");
        const seen = (mine, room, page, tabs = room[0]) => { s.doc.placed = (el) => { const [top, bottom] = el === row ? mine : el.matches("[data-stage-list]") ? room : el.matches('[role="tablist"]') ? [tabs - 41, tabs] : page; return { top, bottom }; };
          return s.chat.page.constructor.seen(row); };
        return { phone: [[760, 852], [769, 861], [-3, 90]].map((at) => seen(at, [-10, 1000], [-300, 1400])), low: [[110, 290], [90, 170], [210, 310]].map((at) => seen(at, [0, 600], [106, 300])),
          block: [[610, 700], [590, 690], [720, 820]].map((at) => seen(at, [600, 800], [106, 900])), rounded: seen([599.4, 800.6], [600, 800], [106, 900]),
          tabs: [[645, 700], [630, 690]].map((at) => seen(at, [600, 800], [106, 900], 641)) }; })()''',
     '''{"phone": [true, true, false], "low": [true, false, false], "block": [true, false, false], "rounded": true, "tabs": [true, false]}''',
     "видно целиком — на экране, под шапкой машины, внутри блока и не под вкладками, которые стоят у его верха; доля пикселя не в счёт"),

    ("it_waits_at_the_words_of_the_controller", "",
     '''await (async () => { const s = stand({ script: { ask: [{ state: "waiting", waitedSeconds: 11.6 }, "hang"] } }); await s.write(); const at = []; const say = () => at.push(s.words("cell-chat-wait").split(" Cancel")[0]);
        say(); await s.beat(); say(); s.clock += 600; await s.beat(); say(); await s.beat(60); say(); return at; })()''',
     '["The message waits its turn \\u00b7 0 s", "The message waits its turn \\u00b7 11 s", "The message waits its turn \\u00b7 13 s", "The message waits its turn \\u00b7 1:13"]',
     "секунды — слово контроллера плюс прошедшее с его ответа; пока ответа нет, счёт идёт сам, после минуты — минутами"),

    ("the_load_and_the_answer", "",
     '''await both(async () => { const s = stand({ script: { ask: [{ state: "waiting", waitedSeconds: 25 }, { state: "running", waitedSeconds: 38 }, { state: "done", waitedSeconds: 38, answer: ANSWER }] } });
        await s.write(); s.step = "starting"; await s.beat(); const load = [s.words("cell-chat-wait"), s.hook("cell-chat-wait").getAttribute("aria-label"), s.box().shut];
        s.step = "on"; s.running = true; await s.beat(); const runs = [s.hook("cell-chat-wait"), s.words("cell-chat-turn"), seen(s.of(".cw-chat-turns")), s.state()];
        const asked = s.refreshed; await s.beat(); const turns = s.doc.querySelectorAll('[data-t="cell-chat-turn"]').map(seen);
        return { load, runs, turns, box: s.box(), state: s.state(), clear: s.words("cell-chat-clear"), refreshed: s.refreshed > asked, order: s.order() }; })''',
     json.dumps({"ru": {"load": ["Модель встаёт на карту · сообщение ждёт 25 с Отменить Загрузка на GPU 1 · 0:12 из ≈25 с загрузка ≈25 с", "Модель встаёт на карту", True],
                        "runs": [None, "2+2?", "2+2? Модель отвечает…", "busy"],
                        "turns": ["2+2?", "Hello! I am Qwen3.8. ждало очереди 38 с · токенов: 31 · генерация 96.4 t/s · чтение 300.0 t/s · 0.6 с"],
                        "box": {"value": "", "shut": False}, "state": "idle", "clear": "Очистить разговор", "refreshed": True,
                        "order": ["cw-lead", "cw-chat-turns", "cell-chat-draft", "cw-chat-foot"]},
                 "en": {"load": ["The model is coming onto the card · the message has waited 25 s Cancel Loading on GPU 1 · 0:12 of ≈25 s loading ≈25 s", "The model is coming onto the card", True],
                        "runs": [None, "2+2?", "2+2? The model is answering…", "busy"],
                        "turns": ["2+2?", "Hello! I am Qwen3.8. waited 38 s in the queue · tokens: 31 · writing 96.4 t/s · reading 300.0 t/s · 0.6 s"],
                        "box": {"value": "", "shut": False}, "state": "idle", "clear": "Clear the talk", "refreshed": True,
                        "order": ["cw-lead", "cw-chat-turns", "cell-chat-draft", "cw-chat-foot"]}}, ensure_ascii=False),
     "Т2, Т3, макеты 3 и 4: загрузка — другие слова и полоса загрузки, потом «Модель отвечает…» без «Отменить», потом ответ в том же разговоре, первым —"
     " сколько он ждал очереди"),

    ("its_model_has_come_and_the_message_goes", "",
     '''await (async () => { const s = stand({ script: { ask: [{ state: "waiting", waitedSeconds: 25 }, "hang"] } }); await s.write(); const row = (of) => of.words("cell-chat-wait").split(" Cancel")[0];
        s.step = "starting"; await s.beat(); s.chat.page.mounted(s.doc); const said = [[row(s), s.voice()]]; s.step = "on"; s.running = true; s.show(); said.push([row(s), s.voice()]); await s.beat(); said.push([row(s), s.voice()]);
        const old = stand({ step: "on", running: true }); await old.write(); return { said, old: row(old) }; })()''',
     '''{"said": [["The model is coming onto the card \\u00b7 the message has waited 25 s", "The model is coming onto the card"],
                 ["The model is coming onto the card \\u00b7 the message has waited 25 s", "The model is coming onto the card"],
                 ["The model is coming onto the card \\u00b7 the message has waited 26 s", "The model is coming onto the card"]], "old": "The message waits its turn \\u00b7 0 s"}''',
     "модель уже встала, а слово контроллера о сообщении придёт на секунду позже: строка не возвращается к «ждёт очереди», и диктор этого не слышит (найдено в"
     " настоящем Chrome); negative: страница думала, что модель на карте, а она с неё ушла — «ждёт очереди»"),

    ("on_its_card_it_goes_at_once", "",
     '''await (async () => { const s = stand({ step: "on", running: true, script: { send: ["hang"], ask: [{ state: "done", waitedSeconds: 0, answer: ANSWER }] } }); await s.write(); const sending = [s.hook("cell-chat-wait"), seen(s.of(".cw-chat-turns"))];
        s.held.shift()({ id: "m1", state: "running", waitedSeconds: 0 }); await settle(); const runs = [s.hook("cell-chat-wait"), s.state()]; await s.beat();
        return { sending, runs, wire: s.sent().map(([kind]) => kind), meta: seen(s.of(".cw-turn-meta")) }; })()''',
     '''{"sending": [null, "2+2? The model is answering\\u2026"], "runs": [null, "busy"], "wire": ["send"], "meta": "tokens: 31 \\u00b7 writing 96.4 t/s \\u00b7 reading 300.0 t/s \\u00b7 0.6 s"}''',
     "модель на карте: сообщение уходит сразу, ожидание на миг не мелькает, а «ждало очереди 0 с» под ответом не пишется"),

    # ─────────────────────────────── ловушки 2 и 3: a second's beat
    ("a_beat_touches_only_what_waits", "",
     '''await (async () => { const s = stand(); s.chat.keep("c2", { turns: [{ role: "user", text: "q1", attachments: [PICTURE] }, { role: "assistant", text: "a1" }] }); s.show(); await s.write(); s.step = "noRoom"; s.chat.page.mounted(s.doc);
        const log = s.of(".cw-chat-turns"), picture = s.of(".cw-attach-thumb"), row = s.hook("cell-chat-wait"), cancel = s.hook("cell-chat-cancel"), strip = s.hook("pb-swap");
        s.scroll(77); cancel.focus(); const before = s.words("cell-chat-wait"); const said = s.voice(); await s.beat(3); const after = s.words("cell-chat-wait");
        return { moved: before !== after, same: [log === s.of(".cw-chat-turns"), picture === s.of(".cw-attach-thumb"), row === s.hook("cell-chat-wait"), cancel === s.hook("cell-chat-cancel"), strip === s.hook("pb-swap")],
          scroll: s.room().scrollTop, keyboard: s.doc.activeElement === cancel, voice: [said, s.voice()], live: row.closest("[aria-live]"), labels: row.getAttribute("aria-label") }; })()''',
     '''{"moved": true, "same": [true, true, true, true, true], "scroll": 77, "keyboard": true, "voice": ["", ""], "live": null, "labels": "The message waits its turn"}''',
     "ловушки 2 и 3: за секунду меняются только слова ожидания — элементы те же, прокрутка истории и блока на месте, клавиатура на «Отменить»; секунды не стоят в"
     " живой области и не входят в имя"),

    ("typing_is_not_disturbed", "",
     '''await (async () => { const s = stand(); s.doc.type('[data-t="cell-chat-draft"]', "a long question"); const box = s.hook("cell-chat-draft"); box.setSelectionRange(2, 6, "backward"); box.setAttribute("style", "height: 120px");
        s.step = "starting"; s.chat.page.mounted(s.doc); const over = s.words("cell-chat-over"); s.step = "busy"; s.chat.page.mounted(s.doc); const same = box === s.hook("cell-chat-draft");
        return [same, box.value, box.selectionStart, box.selectionEnd, box.selectionDirection, box.getAttribute("style"), s.doc.activeElement === box, over]; })()''',
     '''[true, "a long question", 2, 6, "backward", "height: 120px", true, "The model is coming onto GPU 1. A start takes \\u224825 s."]''',
     "ловушка 2: слова над полем меняются, пока человек пишет, а поле, набранное, выделение, высота поля и фокус остаются"),

    ("a_message_that_begins_with_an_empty_line_is_written_by_nobody", "",
     '''(() => { const s = stand(); s.doc.type('[data-t="cell-chat-draft"]', "\\nfirst line\\nsecond line"); const box = s.hook("cell-chat-draft"); box.setSelectionRange(11, 11);
        // How many times the page writes the field, and a letter typed in the middle of the words after every drawing.
        const own = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(box), "value"); let writes = 0; Object.defineProperty(box, "value", { get: () => own.get.call(box), set: (text) => { writes += 1; own.set.call(box, text); } });
        for (const letter of "abc") { s.step = s.step === "busy" ? "starting" : "busy"; s.chat.page.mounted(s.doc); const at = box.selectionStart; box.typed = box.value.slice(0, at) + letter + box.value.slice(at); box.setSelectionRange(at + 1, at + 1); s.doc.fire("input", { target: box }); }
        s.chat.page.mounted(s.doc); return [box.value, box.selectionStart, writes, s.chat.of("c2").draft === box.value]; })()''',
     json.dumps(["\nfirst lineabc\nsecond line", 14, 0, True]),
     "defect-764-review: сообщение начинается с пустой строки, буквы набирают в середине: первый перевод строки после <textarea> — не слово поля, и разметка была короче набранного; "
     "страница писала поле заново и уводила курсор в конец"),

    ("what_a_screen_reader_hears", "",
     '''await (async () => { const s = stand({ script: { ask: [{ state: "waiting", waitedSeconds: 1 }, { state: "waiting", waitedSeconds: 2 }, { state: "waiting", waitedSeconds: 3 }, { state: "refused", reason: "deleted", error: "gone" }] } });
        const heard = [s.voice()]; const el = s.hook("cell-chat-status"); s.doc.type('[data-t="cell-chat-draft"]', "2+2?"); s.of("[data-elsewhere]").focus(); s.doc.press('[data-t="cell-chat-send"]'); await settle(); heard.push(s.voice());
        await s.beat(); heard.push(s.voice()); s.step = "starting"; s.chat.page.mounted(s.doc); await s.beat(); heard.push(s.voice()); s.show(); await s.beat(); heard.push(s.voice()); await s.beat(); heard.push(s.voice());
        return { heard, kept: el === s.hook("cell-chat-status"), outside: !el.closest("[data-build-stage]"), role: el.getAttribute("role"), unseen: el.classes }; })()''',
     '''{"heard": ["", "The message waits its turn", "The message waits its turn", "The model is coming onto the card", "The model is coming onto the card",
        "The assembly was deleted, and the message left the queue. The text is in the field again."], "kept": true, "outside": true, "role": "status", "unseen": ["sr-only"]}''',
     "ловушка 3: диктору говорят начало ожидания, начало загрузки и отказ — по разу; область одна на страницу и стоит вне блока, поэтому перерисовка её не повторяет"),

    ("a_second_message_is_told_anew", "",
     '''await (async () => { const s = stand({ script: { ask: [{ state: "refused", reason: "deleted", error: "gone" }] } }); const heard = []; const send = async (from) => { s.of(from).focus(); s.doc.press('[data-t="cell-chat-send"]'); await settle(); heard.push(s.voice()); };
        s.doc.type('[data-t="cell-chat-draft"]', "2+2?"); await send("[data-elsewhere]"); await s.beat(); heard.push(s.voice()); await send("[data-elsewhere]"); await s.beat(); await send('[data-t="cell-chat-draft"]');
        return [...heard, s.doc.activeElement === s.hook("cell-chat-wait")]; })()''',
     json.dumps(["The message waits its turn", "The assembly was deleted, and the message left the queue. The text is in the field again.", "The message waits its turn", "", True]),
     "ловушка 3: ожидание второго сообщения диктор слышит тоже; клавиатура встала на само ожидание — его имя диктор прочтёт сам, а слова прошлого отказа из живой области уходят"),

    ("the_keyboard_through_a_message", "",
     '''await (async () => { const run = async ({ from = null, at = null, end = { state: "done", waitedSeconds: 2, answer: ANSWER } } = {}) => { const s = stand({ script: { ask: [end] } }); s.doc.type('[data-t="cell-chat-draft"]', "2+2?");
          if (from) s.of(from).focus(); s.chat.onKey({ key: "Enter", target: s.hook("cell-chat-draft"), preventDefault() {} }, s.doc); await settle();
          const waits = s.doc.activeElement.getAttribute("data-t") ?? s.doc.activeElement.tag; if (at) s.doc.holds = at === "nowhere" ? null : s.of(at); s.scroll(5); await s.beat();
          return [waits, s.doc.activeElement.getAttribute("data-t") ?? s.doc.activeElement.tag, s.room().scrollTop]; };
        return { inChat: await run(), elsewhere: await run({ from: "[data-elsewhere]" }), movedAway: await run({ at: "[data-elsewhere]" }), onCancel: await run({ at: '[data-t="cell-chat-cancel"]' }), nowhere: await run({ at: "nowhere" }), refused: await run({ end: { state: "refused", reason: "off", error: "off" } }) }; })()''',
     '''{"inChat": ["cell-chat-wait", "cell-chat-draft", 640], "elsewhere": ["input", "input", 640], "movedAway": ["cell-chat-wait", "input", 640], "onCancel": ["cell-chat-wait", "cell-chat-draft", 640], "nowhere": ["cell-chat-wait", "cell-chat-draft", 640], "refused": ["cell-chat-wait", "cell-chat-draft", 640]}''',
     "поле закрылось — клавиатура встаёт на ожидание, а не на «Отменить»: зажатый Enter не отменяет сообщение; конец — она снова в поле; человек ушёл в другое"
     " поле — её не отнимают, а щёлкнул мимо полей — отдают. Блок показывает новейшее, страница не прыгает"),

    # ─────────────────────────────── Important 5: nobody will leave the card
    ("the_strip_gives_way_to_the_truth", "",
     """await both(async () => { const s = await stand({ step: "noRoom" }).write(); await s.beat(); const row = () => [!!s.hook("pb-swap"), s.words("cell-chat-why")];
          const strip = row(), told = s.voice(); s.hook("cell-chat-cancel").focus(); s.step = "stuck"; await s.beat();
          const now = [...row(), s.hook("cell-chat-over"), s.doc.activeElement === s.hook("cell-chat-cancel"), s.voice() === told]; s.step = "noRoom"; await s.beat();
          const back = row(), other = stand({ step: "stuck" }); return { strip, now, back, whoHasNotWritten: [other.words("cell-chat-over"), other.box(), other.hook("cell-chat-send").disabled] }; })""",
     json.dumps({"ru": {"strip": [True, None], "now": [False, "Сейчас на карте Qwen4. Караван её не снимет: даже без неё этой модели не хватит памяти карты или ОЗУ машины. Отмените сообщение или остановите другую модель на этой машине. Старт ≈25 с.",
                                                       None, True, True], "back": [True, None],
                        "whoHasNotWritten": ["Модель стоит. Сейчас на карте Qwen4. Караван её не снимет: даже без неё этой модели не хватит памяти карты или ОЗУ машины. Остановите другую модель на этой машине. Старт ≈25 с.",
                                             {"value": "", "shut": False}, False]},
                 "en": {"strip": [True, None], "now": [False, "Qwen4 is on the card now. The caravan does not take it off: even without it, the memory of the card or the RAM of the machine is not enough for this model."
                                                       " Cancel the message, or stop another model on this machine. A start takes ≈25 s.", None, True, True], "back": [True, None],
                        "whoHasNotWritten": ["The model is stopped. Qwen4 is on the card now. The caravan does not take it off: even without it, the memory of the card or the RAM of the machine is not enough for this model."
                                             " Stop another model on this machine. A start takes ≈25 s.", {"value": "", "shut": False}, False]}}, ensure_ascii=False),
     "Important 5: полоса ушла, потому что правило взвесило модель на карте и оставило её — на том же месте стоит правда и совет, «Отменить» под рукой, чтец экрана молчит. У того, кто ещё"
     " не писал, те же слова над полем, без «отмените сообщение». Место появилось — полоса снова на месте"),

    # ─────────────────────────────── Т4: «Отменить»
    ("cancel_gives_the_text_back", "",
     '''await both(async () => { const s = stand({ script: { cancel: ["hang"] } }); s.chat.keep("c2", { attachments: [PICTURE], turns: [{ role: "user", text: "q1" }, { role: "assistant", text: "a1" }] }); s.show(); await s.write(); s.doc.press('[data-t="cell-chat-cancel"]'); await settle();
        const pressed = s.hook("cell-chat-cancel").disabled; s.held.shift()({ state: "cancelled" }); await settle();
        return { pressed, wire: s.sent().map(([kind]) => kind), turns: s.doc.querySelectorAll('[data-t="cell-chat-turn"]').map(seen), box: s.box(), files: s.chat.of("c2").attachments.map((a) => a.name), line: s.words("cell-chat-refused"),
          look: s.hook("cell-chat-refused").getAttribute("data-t-state"), wait: s.hook("cell-chat-wait"), state: s.state(), send: s.hook("cell-chat-send").disabled }; })''',
     json.dumps({code: {"pressed": True, "wire": ["send", "cancel"], "turns": ["q1", "a1"], "box": {"value": "2+2?", "shut": False}, "files": ["cat.png"], "line": line, "look": "cancelled",
                        "wait": None, "state": "idle", "send": False}
                 for code, line in (("ru", "Сообщение отменено. Текст и файлы снова в поле."), ("en", "The message is cancelled. The text and the files are in the field again."))}, ensure_ascii=False),
     "Т4: «Отменить» убирает сообщение из очереди; текст и картинка снова в поле, вопроса в истории нет, и можно отправить снова"),

    ("cancel_while_the_model_loads", "",
     '''await both(async () => { const s = stand(); await s.write(); Object.assign(s, { step: "starting", loading: true }); s.chat.page.mounted(s.doc); s.doc.press('[data-t="cell-chat-cancel"]'); await settle(); const load = s.words("cell-chat-refused");
        Object.assign(s, { step: "on", loading: false, running: true }); s.chat.page.mounted(s.doc); return [load, s.words("cell-chat-refused")]; })''',
     json.dumps({"ru": ["Сообщение отменено. Модель уже встаёт на карту и уступит её по правилу. Текст снова в поле."] * 2,
                 "en": ["The message is cancelled. The model is already coming onto the card, and gives it up by the group's rule. The text is in the field again."] * 2}, ensure_ascii=False),
     "«Отменить» во время загрузки: одной строкой сказано, что модель всё равно встанет и уступит карту по правилу — отмена сработала"),

    ("cancel_before_the_process_is_on_its_way", "",
     '''await both(async () => { const seen = {}; for (const step of ["clears", "starting"]) { const s = stand(); await s.write(); s.step = step; s.chat.page.mounted(s.doc); s.doc.press('[data-t="cell-chat-cancel"]'); await settle();
        const at = () => [s.words("cell-chat-refused"), s.words("cell-chat-over").split(". ")[0]]; seen[step] = [at()]; s.step = "busy"; s.chat.page.mounted(s.doc); seen[step].push(at()); } return seen; })''',
     json.dumps({"ru": {"clears": [["Сообщение отменено. Текст снова в поле.", "Модель стоит"]] * 2,
                        "starting": [["Сообщение отменено. Текст снова в поле.", "Модель встаёт на GPU 1"], ["Сообщение отменено. Текст снова в поле.", "Модель стоит"]]},
                 "en": {"clears": [["The message is cancelled. The text is in the field again.", "The model is stopped"]] * 2,
                        "starting": [["The message is cancelled. The text is in the field again.", "The model is coming onto GPU 1"],
                                     ["The message is cancelled. The text is in the field again.", "The model is stopped"]]}}, ensure_ascii=False),
     "«Отменить», пока карта только освобождается или старт ждёт её памяти: такой старт Караван снимает вместе с сообщением (`revoked`), и страница не обещает, что модель встанет."
     " Что с картой сейчас, говорят слова над полем"),

    ("a_start_begun_meanwhile_is_said_of_a_cancel", "",
     '''await both(async () => { const ended = async (loading) => { const s = stand({ loading }); await s.write(); s.meanwhile = "starting"; s.doc.press('[data-t="cell-chat-cancel"]'); await settle(); return [s.words("cell-chat-refused"), s.box().value]; };
        return { loads: await ended(true), waitsForMemory: await ended(false) }; })''',
     json.dumps({"ru": {"loads": ["Сообщение отменено. Модель уже встаёт на карту и уступит её по правилу. Текст снова в поле.", "2+2?"], "waitsForMemory": ["Сообщение отменено. Текст снова в поле.", "2+2?"]},
                 "en": {"loads": ["The message is cancelled. The model is already coming onto the card, and gives it up by the group's rule. The text is in the field again.", "2+2?"],
                        "waitsForMemory": ["The message is cancelled. The text is in the field again.", "2+2?"]}}, ensure_ascii=False),
     "отмена разошлась со стартом: страница о нём ещё не знала, перечитала группы — и строка говорит, что модель всё равно встанет, если её процесс уже загружается"),

    ("a_start_seen_seconds_later_is_said_of_a_cancel", "",
     '''await both(async () => { const cancelled = async () => { const s = stand(); await s.write(); s.later({ step: "starting" }); s.doc.press('[data-t="cell-chat-cancel"]'); await settle(); return s; }; const why = (s) => s.words("cell-chat-refused");
        const s = await cancelled(); const line = [why(s)]; line.push(why(s.later({ loading: true, now: 1004 }))); line.push(why(s.later({ step: "on", loading: false, running: true, now: 1030 })));
        // The start of before went with the message; minutes later somebody else writes to the model.
        const other = await cancelled(); other.later({ step: "busy", now: 1002 }); const later = STEP.starting; STEP.starting = [{ ...later[0], waits: { ...later[0].waits, since: 1200 } }, { ...later[1], since: 1200 }];
        try { return { line, other: why(other.later({ step: "starting", loading: true, now: 1210 })) }; } finally { STEP.starting = later; } })''',
     json.dumps({"ru": {"line": ["Сообщение отменено. Текст снова в поле."] + ["Сообщение отменено. Модель уже встаёт на карту и уступит её по правилу. Текст снова в поле."] * 2,
                        "other": "Сообщение отменено. Текст снова в поле."},
                 "en": {"line": ["The message is cancelled. The text is in the field again."]
                        + ["The message is cancelled. The model is already coming onto the card, and gives it up by the group's rule. The text is in the field again."] * 2,
                        "other": "The message is cancelled. The text is in the field again."}}, ensure_ascii=False),
     "#772: «Отменить» в первые секунды старта, когда процесса ещё не видно: строка молчала о том, что модель всё равно придёт, хотя это видно через 3,5 с. Теперь слова встают, как только старт виден,"
     " и больше не уходят; negative: старт, начатый позже отмены, — чужой, и об этом сообщении он ничего не говорит"),

    ("written_to_again_after_a_failed_start", "",
     """await both(async () => { const seen = {}; for (const step of ["againClears", "againStarts"]) { const s = stand({ loading: step === "againStarts" }); await s.write(); s.step = step; s.chat.page.mounted(s.doc); const row = s.words("cell-chat-wait");
        s.doc.press('[data-t="cell-chat-cancel"]'); await settle(); seen[step] = [row, s.words("cell-chat-refused")]; } return seen; })""",
     json.dumps({"ru": {"againClears": ["Сообщение ждёт очереди · 0 с Отменить Перестановка на GPU 1 · после ответа Qwen4 отрезок 2:00 прошёл ответ Qwen4 загрузка ≈25 с Прошлый старт не вышел: exit 1.",
                                        "Сообщение отменено. Текст снова в поле."],
                        "againStarts": ["Модель встаёт на карту · сообщение ждёт 0 с Отменить Загрузка на GPU 1 · 0:12 из ≈25 с загрузка ≈25 с Прошлый старт не вышел: exit 1.",
                                        "Сообщение отменено. Модель уже встаёт на карту и уступит её по правилу. Текст снова в поле."]},
                 "en": {"againClears": ["The message waits its turn · 0 s Cancel Swap on GPU 1 · after Qwen4 answers slice of 2:00 over Qwen4 answers loading ≈25 s The last start failed: exit 1.",
                                        "The message is cancelled. The text is in the field again."],
                        "againStarts": ["The model is coming onto the card · the message has waited 0 s Cancel Loading on GPU 1 · 0:12 of ≈25 s loading ≈25 s The last start failed: exit 1.",
                                        "The message is cancelled. The model is already coming onto the card, and gives it up by the group's rule. The text is in the field again."]}}, ensure_ascii=False),
     "прошлый старт не вышел, человек пишет ещё раз (Important 4): строка, полоса и «Отменить» — как без сбоя, причина прошлого сбоя стоит под полосой"),

    ("cancel_that_did_not_go_through", "",
     '''await both(async () => { const s = stand({ script: { cancel: [new TypeError("Failed to fetch")] } }); await s.write(); s.doc.press('[data-t="cell-chat-cancel"]'); await settle(); await s.beat();
        return [s.words("cell-chat-wait"), s.hook("cell-chat-cancel").disabled, s.box().value]; })''',
     json.dumps({"ru": ["Сообщение ждёт очереди · 1 с Отменить Сейчас на карте Qwen4. Она закончит свои ответы и уступит карту. Старт ≈25 с. Отменить не вышло: Failed to fetch", False, ""],
                 "en": ["The message waits its turn · 1 s Cancel Qwen4 is on the card now. It finishes its answers and gives the card up. A start takes ≈25 s. The message was not cancelled: Failed to fetch", False, ""]},
                ensure_ascii=False),
     "отмена не дошла до контроллера: сообщение всё ещё ждёт, причина под ним, «Отменить» снова открыта"),

    # ─────────────────────────────── Т5, Т6: every other end
    ("every_end_says_why_and_gives_the_text_back", "",
     '''await both(async () => { const words = {}; const ENDS = {
          failed: [{ state: "refused", reason: "failed", error: "exit 1." }, "failed"], none: [{ state: "refused", reason: "failed", error: "No card of the group takes c2" }, "none"],
          limit: [{ state: "refused", reason: "limit", error: "waited", limitSeconds: 3300 }], shortLimit: [{ state: "refused", reason: "limit", error: "waited", limitSeconds: 45 }],
          removed: [{ state: "refused", reason: "removed", error: "x" }], deleted: [{ state: "refused", reason: "deleted", error: "x" }], left: [{ state: "refused", reason: "left", error: "x" }],
          silent: [{ state: "refused", reason: "silent", error: "the machine m1 does not report" }, "busy", { silent: true }], cell: [{ state: "refused", reason: "cell", error: "the scout did not answer" }], model: [{ state: "done", answer: { status: 500, error: "image input is not supported" } }],
          unknown: [{ state: "unknown" }], newer: [{ state: "refused", reason: "eclipse", error: "the sun is out" }], noDoor: [refusal(404, "no such door")] };
        for (const [name, [end, at, more]] of Object.entries(ENDS)) { const s = await ends(end, { at, ...more }); words[name] = s.words("cell-chat-refused");
          if (s.box().value !== "2+2?" || s.box().shut || s.hook("cell-chat-turn") || s.hook("cell-chat-wait") || s.sent().length !== 1) words[name] = [words[name], s.box(), s.all(), s.sent()]; }
        return words; })''',
     json.dumps({"ru": {"failed": "Модель не запустилась: exit 1. Текст снова в поле.",
                        "none": "Модель не помещается на карту: на GPU 1 24 ГиБ, а ей нужно 30 ГиБ. Текст снова в поле.",
                        "limit": "Время ожидания в очереди вышло: 55 мин. Текст снова в поле.", "shortLimit": "Время ожидания в очереди вышло: 45 с. Текст снова в поле.",
                        "removed": "Сборку убрали из группы, и сообщение ушло из очереди. Текст снова в поле.", "deleted": "Сборку удалили, и сообщение ушло из очереди. Текст снова в поле.",
                        "left": "Страница была закрыта или спала, и сообщение ушло из очереди. Текст снова в поле.", "cell": "Модель не ответила: the scout did not answer. Текст снова в поле.",
                        "silent": "Машина не на связи, модели на ней сейчас не меняются. Текст снова в поле.",
                        "model": "Модель не ответила: image input is not supported. Текст снова в поле.",
                        "unknown": "Караван не помнит это сообщение: он перезапустился, или страница слишком долго спала. Текст снова в поле.",
                        "newer": "Модель не ответила: the sun is out. Текст снова в поле.", "noDoor": "Контроллер не взял сообщение: no such door. Текст снова в поле."},
                 "en": {"failed": "The model did not start: exit 1. The text is in the field again.",
                        "none": "The model does not fit on the card: GPU 1 has 24 GiB, and it needs 30 GiB. The text is in the field again.",
                        "limit": "The time to wait in the queue is over: 55 min. The text is in the field again.", "shortLimit": "The time to wait in the queue is over: 45 s. The text is in the field again.",
                        "removed": "The assembly was taken out of the group, and the message left the queue. The text is in the field again.",
                        "deleted": "The assembly was deleted, and the message left the queue. The text is in the field again.",
                        "left": "The page was closed or asleep, and the message left the queue. The text is in the field again.", "cell": "The model did not answer: the scout did not answer. The text is in the field again.",
                        "silent": "The machine does not answer: no model on it changes now. The text is in the field again.",
                        "model": "The model did not answer: image input is not supported. The text is in the field again.",
                        "unknown": "The caravan does not remember this message: it was restarted, or the page slept too long. The text is in the field again.",
                        "newer": "The model did not answer: the sun is out. The text is in the field again.", "noDoor": "The controller did not take the message: no such door. The text is in the field again."}}, ensure_ascii=False),
     "Т6 и ловушка 7: у каждого конца свои слова на языке страницы, текст снова в поле, вопроса в истории нет, второй раз страница сама не отправляет"),

    ("why_nobody_could_be_written_to_goes_with_its_cause", "",
     '''await both(async () => { const nobody = { send: [refusal(409, "the on-demand group g1 is off")], straight: [refusal(409, "c2 is not running on m1: start it first")] };
        const s = stand({ script: nobody }); let read; s.late = new Promise((done) => { read = done; }); await s.write(); const seen = () => { const [over, why, text] = s.told(); return [over?.split(". ")[0] ?? null, why, text]; };
        const off = { before: seen() }; s.meanwhile = ""; read(); await settle(); s.later(); off.known = seen(); s.later({ step: "busy" }); off.on = seen(); s.later({ step: "" }); off.offAgain = seen();
        // Switched off and on between two readings: the page never saw it off. And a reading that did not come says nothing new.
        const quick = stand({ script: nobody }); quick.meanwhile = "busy"; await quick.write(); const lost = stand({ script: nobody }); lost.unread = true; await lost.write(); lost.later();
        const silent = await ends({ state: "refused", reason: "silent", error: "x" }, { silent: true }); const dumb = [silent.told()]; dumb.push(silent.later({ silent: false }).told()[1]);
        // An assembly of no group, sent through the queue by the straight door: there is no group to say that the machine is back.
        const alone = stand({ step: "", running: true, silent: true, script: { straight: [refusal(409, "it restarts", { key: "cellTalkRestarting" })], ask: [{ state: "refused", reason: "silent", error: "x" }] } });
        await alone.write(); await alone.beat(); const own = [alone.told()[1]]; own.push(alone.later({ silent: false }).told()[1]);
        return { off, quick: quick.told()[1], lost: lost.told()[1], dumb, own }; })''',
     json.dumps({code: {"off": {"before": [stands, nobody, "2+2?"], "known": [None, nobody, "2+2?"], "on": [stands, None, "2+2?"], "offAgain": [None, None, "2+2?"]},
                        "quick": None, "lost": nobody, "dumb": [[None, silent, "2+2?"], None], "own": [silent, None]}
                 for code, stands, nobody, silent in (
                     ("ru", "Модель стоит", "Группу по запросу только что выключили, или сборку убрали из неё. Поставить модель на карту сейчас некому. Текст снова в поле.",
                      "Машина не на связи, модели на ней сейчас не меняются. Текст снова в поле."),
                     ("en", "The model is stopped", "The on-demand group was just switched off, or the assembly was taken out of it. Nobody puts the model on a card now. The text is in the field again.",
                      "The machine does not answer: no model on it changes now. The text is in the field again."))}, ensure_ascii=False),
     "#772: слова «Поставить модель на карту сейчас некому» стояли рядом с «Напишите ей, и Караван сам поставит её»: отказ говорит о том, что сейчас, и уходит вместе с причиной — группа снова включена, машина"
     " снова отвечает. Он стоит, пока страница знает только старое чтение групп; ушедший не возвращается; negative: чтение не пришло — слова на месте"),

    ("one_reason_is_said_once", "",
     '''await both(async () => { const failed = (error, key) => ({ state: "refused", reason: "failed", error, ...(key ? { key } : {}) }); const seen = {};
        const tail = " — no other assembly leaves the card for it again with these settings: change them, or switch the group off and on";
        const at = async (end, more) => { const s = await ends(end, more); return s.told(); }; const kept = STEP.failed, busy = STEP.busy;
        const group = (waits, more = {}) => { STEP.failed = [{ ...kept[0], waits: { reason: "failed", ...waits }, ...more }, kept[1]]; };
        try { group({ error: "CUDA out of memory" }); const s = await ends(failed("CUDA out of memory"), { at: "failed" }); seen.failed = s.told(); s.chat.clear("c2", s.doc); seen.cleared = s.told();
          seen.another = await at(failed("the machine refused it"), { at: "failed" }); group({ error: "c2 was stopped while it was loading", stopped: true }); seen.stopped = await at(failed("c2 was stopped while it was loading", "onDemandWhyStopped"), { at: "failed" });
          group({ error: "CUDA out of memory" }, { place: { card: 1, leaves: [], at: null, why: "failed", alone: false } }); seen.barred = await at(failed("CUDA out of memory" + tail), { at: "failed" });
          STEP.busy = [{ ...GIVES, waits: { reason: "failed", error: "CUDA out of memory" } }, holds("c1")]; seen.triedAgain = await at(failed("CUDA out of memory"), { at: "busy" }); } finally { STEP.failed = kept; STEP.busy = busy; }
        seen.none = await at(failed("No card of the group takes c2"), { at: "none" }); return Object.fromEntries(Object.entries(seen).map(([name, [over, why]]) => [name, [over, why]])); })''',
     json.dumps({"ru": {"failed": [None, "Модель не запустилась: CUDA out of memory. Текст снова в поле."], "cleared": ["Прошлый старт не вышел: CUDA out of memory.", None],
                        "another": ["Прошлый старт не вышел: CUDA out of memory.", "Модель не запустилась: the machine refused it. Текст снова в поле."],
                        "stopped": [None, "Модель не запустилась: остановлена, пока загружалась. Текст снова в поле."],
                        "barred": ["Караван больше не снимает ради неё другие модели. Поменяйте её настройки или выключите и включите группу.", "Модель не запустилась: CUDA out of memory. Текст снова в поле."],
                        "triedAgain": ["Модель стоит. Напишите ей, и Караван сам поставит её на GPU 1. Сейчас на карте Qwen4. Она закончит свои ответы и уступит карту. Старт ≈25 с.",
                                       "Модель не запустилась: CUDA out of memory. Текст снова в поле."],
                        "none": [None, "Модель не помещается на карту: на GPU 1 24 ГиБ, а ей нужно 30 ГиБ. Текст снова в поле."]},
                 "en": {"failed": [None, "The model did not start: CUDA out of memory. The text is in the field again."], "cleared": ["The last start failed: CUDA out of memory.", None],
                        "another": ["The last start failed: CUDA out of memory.", "The model did not start: the machine refused it. The text is in the field again."],
                        "stopped": [None, "The model did not start: stopped while it was loading. The text is in the field again."],
                        "barred": ["The caravan takes no other model off for it any more. Change its settings, or switch the group off and on.", "The model did not start: CUDA out of memory. The text is in the field again."],
                        "triedAgain": ["The model is stopped. Write to it, and the caravan puts it on GPU 1 itself. Qwen4 is on the card now. It finishes its answers and gives the card up. A start takes ≈25 s.",
                                       "The model did not start: CUDA out of memory. The text is in the field again."],
                        "none": [None, "The model does not fit on the card: GPU 1 has 24 GiB, and it needs 30 GiB. The text is in the field again."]}}, ensure_ascii=False),
     "#772: причина стояла дважды — над полем «Прошлый старт не вышел: …» и под ним «Модель не запустилась: …». Говорит её строка сообщения, слова над полем — остальное; negative: у группы другая причина — видны обе; строку убрали — причина снова над полем"),

    ("pictures_alone_come_back_as_files", "",
     '''await both(async () => { const back = async (text) => { const s = stand(); s.chat.keep("c2", { attachments: [PICTURE] }); s.show(); await s.write(text); s.doc.press('[data-t="cell-chat-cancel"]'); await settle(); return [s.words("cell-chat-refused"), s.box().value, s.chat.of("c2").attachments.length]; };
        return [await back(""), await back("2+2?")]; })''',
     json.dumps({"ru": [["Сообщение отменено. Файлы снова в поле.", "", 1], ["Сообщение отменено. Текст и файлы снова в поле.", "2+2?", 1]],
                 "en": [["The message is cancelled. The files are in the field again.", "", 1], ["The message is cancelled. The text and the files are in the field again.", "2+2?", 1]]}, ensure_ascii=False),
     "#772: отправлены одни картинки, без текста, — «Текст и файлы снова в поле» было неправдой"),

    ("a_refusal_does_not_look_like_a_cancel", "",
     '''await (async () => { const look = async (end) => (await ends(end)).hook("cell-chat-refused").classes; return [await look({ state: "refused", reason: "off" }), await look({ state: "unknown" }), await look({ state: "cancelled" })]; })()''',
     '[["cw-chat-ended", "is-bad"], ["cw-chat-ended", "is-bad"], ["cw-chat-ended"]]', "отказ и потерянное сообщение выделены как ошибка, отмена человека — нет"),

    ("why_it_ended_is_read_from_its_first_word", "",
     '''await (async () => { const at = async (why, tabs = 0) => { const s = stand({ script: { ask: [{ state: "refused", reason: "failed", error: "exit 1" }] } }); await s.write();
          s.doc.placed = (el) => ({ top: el.classes.includes("cw-chat-ended") ? why : el.matches("[data-stage-list]") ? 577.9 : 0, bottom: el.matches('[role="tablist"]') ? tabs : 0 }); await s.beat(); return s.room().scrollTop; };
        return [await at(590), await at(561.4), await at(590, 618.9)]; })()''',
     "[640, 623, 611]", "причина и поле выше блока (телефон, длинные слова движка): блок стоит не в самом конце, а так, что видно начало причины — и не под вкладками, — под край уходят кнопки"
     " под полем (найдено в настоящем Chrome, 393×852); negative: всё помещается — блок в конце"),

    ("the_group_switched_off_while_it_waited", "",
     '''await both(async () => { const s = stand({ script: { ask: [{ state: "refused", reason: "off", error: "the group is off" }] } }); await s.write(); s.step = ""; await s.beat(); const off = { state: s.state(), line: s.words("cell-chat-refused"), box: s.box(), send: s.hook("cell-chat-send").disabled, pick: s.of("[data-cell-chat-file]").disabled };
        s.step = "busy"; s.chat.page.mounted(s.doc); return { off, on: [s.state(), s.box().value, s.hook("cell-chat-send").disabled] }; })''',
     json.dumps({code: {"off": {"state": "off", "line": line, "box": {"value": "2+2?", "shut": False}, "send": True, "pick": True}, "on": ["idle", "2+2?", False]}
                 for code, line in (("ru", "Группу по запросу выключили, и сообщение ушло из очереди. Текст снова в поле."),
                                    ("en", "The on-demand group was switched off, and the message left the queue. The text is in the field again."))}, ensure_ascii=False),
     "Т6: группу выключили, пока сообщение ждало. Писать некому, но текст виден в поле — его можно забрать; группу включили — его можно отправить"),

    # ─────────────────────────────── Т10: the assembly stopped or started elsewhere while a person is at the field
    ("stopped_elsewhere_the_field_stays_with_the_person", "",
     '''await both(async () => { const run = async (step, words) => { const s = stand({ step, running: true, script: { ask: [{ state: "done", answer: ANSWER }] } }); await s.write("2+2?"); await s.beat(); if (words) { s.doc.type('[data-t="cell-chat-draft"]', words); s.hook("cell-chat-draft").setSelectionRange(2, 5); }
          Object.assign(s, { step: "", running: false }); s.drawn(); const off = s.of(".cw-empty"), box = s.hook("cell-chat-draft"); return { ...s.at(), says: off && seen(off), described: !!off && box?.getAttribute("aria-describedby") === off.getAttribute("id") }; };
        return { outside: await run("", ""), typed: await run("", "half a question"), switchedOff: await run("on", "half a question") }; })''',
     json.dumps({code: {who: {"state": "off", "order": ["cw-lead", "cw-chat-turns", "cw-empty", "cell-chat-draft", "cw-chat-foot"], "field": field, "held": True, "shut": [True, True],
                              "says": says, "described": True} for who, field in (("outside", ["", 0, 0, False]), ("typed", ["half a question", 2, 5, False]), ("switchedOff", ["half a question", 2, 5, False]))}
                 for code, says in (("ru", "Сборка не работает: разговор идёт прямо со сборкой."),
                                    ("en", "The assembly is not running: the talk goes straight to the assembly."))}, ensure_ascii=False),
     "Т10, находка ревью: пришёл ответ, курсор в поле, сборку остановили в другом месте (вне группы; группу выключили). Поле с набранным и каретка остаются у человека, над полем сказано,"
     " что сборка не работает, «Отправить» и картинка закрыты; диктор, войдя в поле, читает и эти слова"),

    ("a_stopped_assembly_has_no_field_of_its_own", "",
     '''await (async () => { const s = stand({ step: "", running: true }); await s.write("2+2?"); s.hit = () => s.doc.hit("[data-elsewhere]").focus(); s.hit(); s.running = false; s.drawn(); const left = s.at(); s.running = true; s.drawn(); s.doc.type('[data-t="cell-chat-draft"]', "keep me"); s.running = false; s.drawn(); s.hit(); s.drawn(); const typed = s.at();
        s.running = true; s.drawn(); s.doc.type('[data-t="cell-chat-draft"]', ""); s.running = false; s.drawn(); const under = s.at().field; s.hit(); s.drawn(); return { left: [left.field, left.order], typed: [typed.field[0], typed.held, typed.shut], under, after: s.at().field }; })()''',
     '''{"left": [null, ["cw-lead", "cw-chat-turns", "cw-empty", "cw-buttons"]], "typed": ["keep me", false, [true, true]], "under": ["", 0, 0, false], "after": null}''',
     "negative: курсора в поле нет и ничего не набрано — у стоящей сборки поля нет, как раньше; набранное не прячется и тогда, когда курсор ушёл; пустое поле уходит вместе с курсором"),

    ("enter_sends_nothing_to_a_stopped_assembly", "",
     '''await (async () => { const s = stand({ step: "", running: true }); await s.write("2+2?"); s.doc.type('[data-t="cell-chat-draft"]', "and 3+3?"); s.running = false; s.drawn(); const enter = async () => { s.doc.fire("keydown", { target: s.hook("cell-chat-draft"), key: "Enter" }); await settle(); };
        await enter(); const shut = [s.sent().length, s.box().value, s.chat.of("c2").turns.length]; s.running = true; s.drawn(); const open = s.at(); await enter(); return { shut, open: [open.state, open.field, open.held, open.shut, s.of(".cw-empty")], sent: s.sent().map(([kind, body]) => [kind, body.text]) }; })()''',
     '''{"shut": [1, "and 3+3?", 2], "open": ["idle", ["and 3+3?", 8, 8, false], true, [false, false], null], "sent": [["straight", "2+2?"], ["straight", "and 3+3?"]]}''',
     "Enter — то же нажатие, что «Отправить»: у стоящей сборки закрыто и оно, текст не уходит в отказ на английском. Сборку запустили в другом месте — поле и курсор на месте, Enter отправляет"),

    ("the_field_stays_while_the_page_learns_the_group_is_off", "",
     '''await (async () => { const s = stand({ step: "busy" }); s.doc.type('[data-t="cell-chat-draft"]', ""); const box = s.hook("cell-chat-draft"); s.step = ""; s.chat.page.mounted(s.doc); return [s.hook("cell-chat-draft") === box, s.doc.activeElement === box, s.at().shut]; })()''',
     "[true, true, [true, true]]", "группу выключили: слова о ней пишутся на месте раньше, чем страница нарисована заново, — поле под курсором то же самое"),

    ("the_field_given_back_is_as_it_was_left", "",
     '''(() => { const s = stand({ step: "on", running: true }); s.doc.type('[data-t="cell-chat-draft"]', "a long question"); const box = s.hook("cell-chat-draft"); box.setAttribute("style", "height: 220px;"); box.scrollTop = 96; s.drawn(); const now = s.hook("cell-chat-draft");
        return [now !== box, now.scrollTop, now.getAttribute("style"), s.doc.activeElement === now]; })()''',
     '[true, 96, "height: 220px;", true]', "полная отрисовка под курсором: длинный текст в поле прокручен туда же, и высота, до которой человек растянул поле, та же"),

    ("a_word_half_made_is_not_broken", "",
     '''(() => { const s = stand(); const page = s.chat.page, box = () => s.hook("cell-chat-draft"); s.doc.type('[data-t="cell-chat-draft"]', "ni h"); const typed = page.keeps(box()); s.doc.fire("compositionstart", { target: box() }); const making = page.keeps(box()); s.drawn(); const another = page.keeps(box());
        s.doc.fire("compositionstart", { target: box() }); s.doc.fire("compositionend", { target: box() }); return [typed, making, another, page.keeps(box()), page.keeps(s.of("[data-elsewhere]")), page.keeps(null)]; })()''',
     "[true, false, true, true, false, false]", "страницу можно рисовать под курсором разговора, но не посреди слова, которое набирают через метод ввода; поле, которое всё же написали заново, страницу не держит;"
     " negative: чужое поле страница не возвращает"),

    ("a_word_half_made_holds_the_block", "",
     '''await (async () => { const { MachineModels } = await j("machine-models.js"), { CELL_CHAT } = await j("cell-chat.js"); const doc = new Page("<main></main>"); doc.defaultView = new Page(); CELL_CHAT.page.bind(doc);
        const block = (words) => `<div data-t="machine-build" data-t-id="c2"><p>${words}</p><textarea data-cell-chat-draft="c2"></textarea></div>`; const main = doc.querySelector("main"), field = () => doc.querySelector("textarea"), words = () => seen(doc.querySelector("p"));
        main.innerHTML = block("runs"); const build = { rendered: block("runs"), parts: null, carry: null, mounted() {} };
        const patch = (said) => { MachineModels.prototype.patchBuild.call({ build, map: { plan: null }, buildRailHtml: () => (build.rendered = block(said)) }, main, () => {}); return words(); };
        const first = field(); doc.fire("compositionstart", { target: first }); const half = [patch("stands"), field() === first]; doc.fire("compositionend", { target: first }); const done = [patch("stands"), field() === first];
        // The field went with a whole drawing in the middle of a word: nobody tells of its end, and the block does not wait for it for ever.
        doc.fire("compositionstart", { target: field() }); main.innerHTML = build.rendered; return { half, done, gone: patch("runs") }; })()''',
     '{"half": ["runs", true], "done": ["stands", false], "gone": "runs"}',
     "#772: модель ушла с карты, пока человек набирает слово методом ввода: страница писала блок заново и ломала слово. Теперь блок ждёт конца слова, как ждёт его рисунок всей страницы, и рисуется со"
     " следующим чтением; negative: поле пропало посреди слова — блок не ждёт вечно"),

    ("what_was_typed_meanwhile_is_kept", "",
     '''await (async () => { const s = stand({ script: { ask: [{ state: "unknown" }] } }); await s.write("the first"); s.chat.draft("c2", "and the second"); s.chat.keep("c2", { attachments: [{ ...PICTURE, name: "new.png" }] }); await s.beat();
        const t = stand({ script: { ask: [{ state: "unknown" }] } }); t.chat.keep("c2", { attachments: [PICTURE] }); await t.write(""); t.chat.keep("c2", { attachments: [{ ...PICTURE, name: "new.png" }] }); await t.beat();
        return [s.box().value, s.words("cell-chat-refused"), t.box().value, t.chat.of("c2").attachments.map((a) => a.name), t.words("cell-chat-refused")]; })()''',
     '''["the first\\nand the second", "The caravan does not remember this message: it was restarted, or the page slept too long. The text is in the field again.", "", ["cat.png", "new.png"],
        "The caravan does not remember this message: it was restarted, or the page slept too long. The files are in the field again."]''',
     "Т4–Т6: возвращённый текст встаёт перед набранным после него, картинки складываются — ничего не потеряно"),

    ("the_next_send_takes_the_line_away", "",
     '''await (async () => { const s = await ends({ state: "refused", reason: "deleted", error: "x" }); const line = !!s.hook("cell-chat-refused"); s.doc.press('[data-t="cell-chat-send"]'); await settle(); const sent = [s.hook("cell-chat-refused"), s.sent().length, s.words("cell-chat-turn")];
        const c = await ends({ state: "refused", reason: "deleted", error: "x" }); c.chat.keep("c2", { turns: [{ role: "user", text: "q" }, { role: "assistant", text: "a" }] }); c.chat.page.mounted(c.doc); c.doc.press('[data-t="cell-chat-clear"]');
        return { line, sent, cleared: [c.hook("cell-chat-refused"), c.box().value] }; })()''',
     '''{"line": true, "sent": [null, 2, "2+2?"], "cleared": [null, "2+2?"]}''', "причина стоит до следующей отправки или до «Очистить разговор»; набранное очистка не трогает"),

    ("the_controller_did_not_take_it", "",
     '''await both(async () => { const say = async (err) => { const s = stand({ script: { send: [err], ask: [{ state: "unknown" }] } }); await s.write(); return [s.words("cell-chat-refused"), s.box().value, s.words("cell-chat-wait"), s.timers.size]; };
        return { full: await say(refusal(503, "32 messages are under way", { key: "pageTalkFull", params: { count: "32" } })), net: await say(new TypeError("Failed to fetch")) }; })''',
     json.dumps({"ru": {"full": ["Контроллер не взял сообщение: Уже ждут или получают ответ сообщений со страниц машин: 32. Отмените одно из них или подождите. Текст снова в поле.", "2+2?", None, 0],
                        "net": ["Контроллер не взял сообщение: Failed to fetch. Текст снова в поле.", "2+2?", None, 0]},
                 "en": {"full": ["The controller did not take the message: Messages from the machines' pages that wait or are answered already: 32. Cancel one of them, or wait. The text is in the field again.", "2+2?", None, 0],
                        "net": ["The controller did not take the message: Failed to fetch. The text is in the field again.", "2+2?", None, 0]}}, ensure_ascii=False),
     "список сообщений полон (503 pageTalkFull) — слова на языке страницы, сеть пропала и сообщения у контроллера нет — слова браузера; текст снова в поле"),

    ("the_answer_was_lost_and_the_message_waits", "",
     '''await (async () => { const s = stand({ script: { send: [new TypeError("Failed to fetch")], ask: [{ state: "waiting", waitedSeconds: 3 }, { state: "done", waitedSeconds: 4, answer: ANSWER }] } }); await s.write();
        const waits = [s.hook("cell-chat-wait")?.getAttribute("data-t-state"), s.hook("cell-chat-refused"), s.box()]; await s.beat(); return { waits, end: seen(s.of(".cw-chat-turns")), sent: s.sent().length, box: s.box() }; })()''',
     '''{"waits": ["queue", null, {"value": "", "shut": true}],
        "end": "2+2? Hello! I am Qwen3.8. waited 4 s in the queue \\u00b7 tokens: 31 \\u00b7 writing 96.4 t/s \\u00b7 reading 300.0 t/s \\u00b7 0.6 s", "sent": 1, "box": {"value": "", "shut": false}}''',
     "ответ на «Отправить» потерялся, а сообщение у контроллера: страница не говорит «не взял» и не возвращает текст, сообщение ждёт и получает ответ, второго никто не отправлял (#772)"),

    # ─────────────────────────────── ловушка 4: the language switched
    ("another_language_at_any_moment", "",
     '''await (async () => { try { const s = stand({ script: { ask: [{ state: "waiting", waitedSeconds: 3 }, { state: "refused", reason: "limit", error: "waited", limitSeconds: 3300 }] } }); await s.write(); s.step = "noRoom"; await s.beat(); const waits = [s.words("cell-chat-wait")];
        await I.setLang("ru"); s.show(); waits.push(s.words("cell-chat-wait")); await s.beat(); const line = [s.words("cell-chat-refused")]; await I.setLang("de"); s.show(); line.push(s.words("cell-chat-refused"));
        const full = stand({ script: { send: [refusal(503, "32 messages are under way", { key: "pageTalkFull", params: { count: "32" } })] } }); await full.write(); const german = full.words("cell-chat-refused"); await I.setLang("ru"); full.show();
        return { waits, line, full: [german.includes("32 messages"), full.words("cell-chat-refused")] }; } finally { await I.setLang("en"); } })()''',
     json.dumps({"waits": ["The message waits its turn · 3 s Cancel Swap on GPU 1 · after Qwen4 answers and 10 s of quiet slice of 2:00 over Qwen4 answers loading ≈25 s",
                           "Сообщение ждёт очереди · 3 с Отменить Перестановка на GPU 1 · после ответа Qwen4 и 10 с тишины отрезок 2:00 прошёл ответ Qwen4 загрузка ≈25 с"],
                 "line": ["Время ожидания в очереди вышло: 55 мин. Текст снова в поле.", "Die Wartezeit in der Warteschlange ist abgelaufen: 55 Min. Der Text steht wieder im Feld."],
                 "full": [False, "Контроллер не взял сообщение: Уже ждут или получают ответ сообщений со страниц машин: 32. Отмените одно из них или подождите. Текст снова в поле."]}, ensure_ascii=False),
     "ловушка 4: язык сменили — ожидание, полоса и причина отказа сразу на нём, и причина контроллера тоже: страница хранит код, а не слова"),

    # ─────────────────────────────── ловушка 8 и Т10: which door
    ("restart_message", "", """await (async () => {
        const busy = refusal(409, "restarting", {key:"cellTalkRestarting", params:{cell:"Night shift"}});
        const s = stand({step:"",running:true,script:{straight:[busy],ask:[{state:"done",waitedSeconds:75,answer:ANSWER}]}});
        await s.write(); await s.beat();
        return [s.sent().map(([kind])=>kind),seen(s.of(".cw-chat-turns")).includes("Hello!"),s.box().value];
     })()""", """[["straight","send"],true,""]""", "Во время перезапуска вне группы прямой запрос переходит в очередь, ответ возвращается через 75 секунд"),

    ("two_doors", "",
     '''await (async () => { const gone = refusal(409, "c2 is not on its card", { key: "cellTalkNotOnCard", params: { cell: "c2", group: "g1" } }); const noQueue = refusal(409, "c2 is in no on-demand group");
        const kinds = async (more) => { const s = stand(more); await s.write(); await s.beat(); return [s.sent().map(([kind]) => kind), s.words("cell-chat-refused"), seen(s.of(".cw-chat-turns") ?? s.hook("cell-chat-draft")), s.box().value]; }; const done = [{ state: "done", waitedSeconds: 9, answer: ANSWER }];
        return { member: (await kinds({ script: { ask: done } }))[0], onItsCard: (await kinds({ step: "on", running: true, script: { ask: done } }))[0], outside: (await kinds({ step: "", running: true }))[0],
          leftTheCard: (await kinds({ step: "", running: true, script: { straight: [gone], ask: done } })), switchedOff: (await kinds({ script: { send: [noQueue] } }))[0],
          neither: await kinds({ step: "", running: true, script: { straight: [gone], send: [noQueue] } }),
          offAndStands: await kinds({ meanwhile: "", script: { send: [refusal(409, "the on-demand group g1 is off")], straight: [refusal(409, "c2 is not running on m1: start it first")] } }),
          offAndBroken: (await kinds({ script: { send: [noQueue], straight: [refusal(502, "c2 gave no answer")] } }))[1] }; })()''',
     '''{"member": ["send"], "onItsCard": ["send"], "outside": ["straight"],
        "leftTheCard": [["straight", "send"], null, "2+2? Hello! I am Qwen3.8. waited 9 s in the queue \\u00b7 tokens: 31 \\u00b7 writing 96.4 t/s \\u00b7 reading 300.0 t/s \\u00b7 0.6 s", ""], "switchedOff": ["send", "straight"],
        "neither": [["straight", "send"], null, "2+2? c2 is not on its card now: the on-demand group g1 gives the card in turn.", ""],
        "offAndStands": [["send", "straight"], "The on-demand group was just switched off, or the assembly was taken out of it. Nobody puts the model on a card now. The text is in the field again.", "2+2?", "2+2?"],
        "offAndBroken": "The controller did not take the message: c2 gave no answer. The text is in the field again."}''',
     "ловушка 8: сборка включённой группы пишется в очередь и тогда, когда она на карте: уйдёт она с карты за эту секунду — сообщение подождёт. Страница отстала от"
     " контроллера — отказ одной ручки ведёт в другую, один раз; не взяла и другая — модель стоит, а группы у неё нет: сказано это, а не «модель не запущена»."
     " Т10: сборка вне группы пишется прежней ручкой, и отказ стоит в разговоре, как раньше"),

    ("nobody_puts_the_model_on_a_card", "",
     '''await both(async () => { const s = stand({ meanwhile: "", script: { send: [refusal(409, "the on-demand group g1 is off")], straight: [refusal(409, "c2 is not running on m1: start it first")] } });
        await s.write(); return [s.words("cell-chat-refused"), s.hook("cell-chat-refused")?.dataset.tState, s.box().value, s.hook("cell-chat-turn")]; })''',
     json.dumps({"ru": ["Группу по запросу только что выключили, или сборку убрали из неё. Поставить модель на карту сейчас некому. Текст снова в поле.", "nobody", "2+2?", None],
                 "en": ["The on-demand group was just switched off, or the assembly was taken out of it. Nobody puts the model on a card now. The text is in the field again.", "nobody", "2+2?", None]},
                ensure_ascii=False),
     "ловушка 4: у отказа ручек «группа выключена» и «модель не запущена» ключа нет, и на русской странице стояли английские слова контроллера: теперь говорит страница"),

    ("a_refusal_of_the_straight_door_in_the_page_s_language", "",
     '''await (async () => { try { await I.setLang("ru"); const s = stand({ step: "", running: true, script: { straight: [refusal(409, "c2 is not on its card", { key: "cellTalkNotOnCard", params: { cell: "c2", group: "g1" } })], send: [refusal(409, "x", { key: "cellTalkNotOnCard", params: { cell: "c2", group: "g1" } })] } });
        await s.write(); const ru = seen(s.of(".cw-turn.bad")); await I.setLang("en"); s.show(); return [ru, seen(s.of(".cw-turn.bad"))]; } finally { await I.setLang("en"); } })()''',
     json.dumps(["c2 сейчас не на карте: группа по запросу g1 даёт карту по очереди.", "c2 is not on its card now: the on-demand group g1 gives the card in turn."], ensure_ascii=False),
     "замечание 1 чтения сервера: отказ с ключом стоит словами страницы и в разговоре вне группы, и меняется с языком"),

    # ─────────────────────────────── правка 6 и ловушка 6: away from it
    ("another_assembly_on_the_same_page", "",
     '''await (async () => { const s = stand({ script: { ask: [{ state: "waiting", waitedSeconds: 5 }, { state: "waiting", waitedSeconds: 6 }, { state: "done", waitedSeconds: 7, answer: ANSWER }] } }); await s.write(); s.show("c1"); const other = [s.box(), s.hook("cell-chat-wait")];
        await s.beat(); const beacons = s.beacons.length; s.step = "noRoom"; s.low = 40; s.show("c2"); const back = [s.words("cell-chat-wait"), s.doc.brought.at(-1) === s.hook("cell-chat-wait")]; s.away(); await s.beat(2); const quiet = s.voice(); s.show("c2");
        const answered = [s.doc.querySelectorAll('[data-t="cell-chat-turn"]').map(seen), s.room().scrollTop], told = s.voice(); s.scroll(20); s.hook("cell-chat-status").textContent = ""; s.away(); s.show("c2");
        return { other, beacons, back, answered, quiet, told, later: [s.room().scrollTop, s.voice()] }; })()''',
     '''{"other": [{"value": "", "shut": false}, null], "beacons": 0, "back": ["The message waits its turn \\u00b7 5 s Cancel Swap on GPU 1 \\u00b7 after Qwen4 answers and 10 s of quiet slice of 2:00 over Qwen4 answers loading \\u224825 s", true],
        "answered": [["2+2?", "Hello! I am Qwen3.8. waited 7 s in the queue \\u00b7 tokens: 31 \\u00b7 writing 96.4 t/s \\u00b7 reading 300.0 t/s \\u00b7 0.6 s"], 640], "quiet": "",
        "told": "Hello! I am Qwen3.8.", "later": [20, ""]}''',
     "правка 6: открыл другую сборку — сообщение ждёт дальше; вернулся — видит ожидание и полосу; ответ пришёл без него — вернулся, видит ответ, блок прокручен к нему, и диктор"
     " его читает; второй раз — ни прокрутки, ни слов"),

    # ─────────────────────────────── ловушка 2 #676: the log open on the same card
    ("the_log_open_meanwhile", "",
     '''await both(async () => { const run = async (end, more = {}) => { const s = stand({ script: { ask: [end], straight: ["hang"] }, ...more }); s.chat.keep("c2", { attachments: [PICTURE] }); s.show(); await s.write(); s.away();
          if (more.step === "") { s.held.shift()(ANSWER); await settle(); } else await s.beat(); const off = s.voice(); s.show(); const back = { state: s.state(), box: s.box(), files: s.doc.querySelectorAll('[data-t="cell-chat-attach"]').length,
            why: s.words("cell-chat-refused"), told: [off, s.voice()], at: s.room().scrollTop }; s.hook("cell-chat-status").textContent = ""; s.show(); return { ...back, again: s.voice() }; };
        return { refused: await run({ state: "refused", reason: "off", error: "off" }), straight: await run(null, { step: "", running: true }) }; })''',
     json.dumps({code: {"refused": {"state": "idle", "box": {"value": "2+2?", "shut": False}, "files": 1, "why": why, "told": ["", why], "at": 640, "again": ""},
                        "straight": {"state": "idle", "box": {"value": "", "shut": False}, "files": 0, "why": None, "told": ["", answer], "at": 640, "again": ""}}
                 for code, why, answer in (
                     ("ru", "Группу по запросу выключили, и сообщение ушло из очереди. Текст и файлы снова в поле.", "Hello! I am Qwen3.8."),
                     ("en", "The on-demand group was switched off, and the message left the queue. The text and the files are in the field again.", "Hello! I am Qwen3.8."))}, ensure_ascii=False),
     "открыт «Журнал», сообщение кончилось без ответа или пришёл прямой ответ — вернулся на «Разговор» и видит правду: причина, текст и картинка в поле, или ответ; блок у"
     " новейшего, диктор говорит один раз и только по возвращении"),

    ("the_caret_when_come_back", "",
     '''(() => { const s = stand(); s.doc.type('[data-t="cell-chat-draft"]', "half a word"); const left = s.hook("cell-chat-draft"); left.setSelectionRange(2, 6, "backward"); s.doc.fire("focusout", { target: left }); s.doc.holds = null;
        s.away(); s.show("c1"); const other = s.hook("cell-chat-draft").selectionStart; s.show("c2"); const box = s.hook("cell-chat-draft");
        return { value: box.value, caret: [box.selectionStart, box.selectionEnd, box.selectionDirection], another: box !== left, keyboard: s.doc.activeElement.tag, other }; })()''',
     '''{"value": "half a word", "caret": [2, 6, "backward"], "another": true, "keyboard": "body", "other": 0}''',
     "сходил на «Журнал» и вернулся — в новом поле тот же текст и каретка там, где её оставили; клавиатуру поле не отнимает; negative: у другой сборки каретка своя"),

    ("the_page_given_back_by_the_browser", "",
     '''await (async () => { const s = stand({ script: { ask: [{ state: "cancelled", waitedSeconds: 4 }] } }); await s.write(); s.doc.defaultView.fire("pagehide", { persisted: true }); const left = s.beacons.map(([url]) => url);
        s.doc.defaultView.fire("pageshow", { persisted: true }); await settle(); return [left, s.words("cell-chat-refused"), s.box().value]; })()''',
     '''[["/api/cell-talk/message/cancel"], "The page was closed or asleep, and the message left the queue. The text is in the field again.", "2+2?"]''',
     "ловушка 6: страницу закрыли — сообщение отменено маяком; кнопка «Назад» вернула её — на ней правда о сообщении и текст в поле"),

    # ─────────────────────────────── the page's own drawings
    ("words_of_an_older_drawing", "",
     '''await (async () => { const s = stand({ script: { ask: [{ state: "waiting", waitedSeconds: 8 }] } }); const old = s.stale; await s.write(); await s.beat(); s.hook("cell-chat-cancel").focus(); const held = s.chat.page.held(s.doc); s.scroll(33); s.show("c2", old); s.chat.page.resume(s.doc.body, held);
        return [s.state(), s.words("cell-chat-wait").split(" Cancel")[0], s.doc.activeElement.getAttribute("data-t"), s.room().scrollTop, s.box().shut]; })()''',
     '["waiting", "The message waits its turn \\u00b7 8 s", "cell-chat-cancel", 33, true]',
     "страница написала блок словами прошлой отрисовки: разговор сразу приведён к настоящему, клавиатура и прокрутка на месте"),

    ("the_keyboard_kept_across_a_drawing", "",
     '''(() => { const s = stand(); s.chat.keep("c2", { attachments: [PICTURE, { ...PICTURE, name: "two.png" }] }); s.show(); s.doc.type('[data-t="cell-chat-draft"]', "half a word"); s.hook("cell-chat-draft").setSelectionRange(1, 4); const text = s.chat.page.held(s.doc); s.show(); s.chat.page.resume(s.doc.body, text);
        const box = s.hook("cell-chat-draft"); const field = [s.doc.activeElement === box, box.value, box.selectionStart, box.selectionEnd]; s.doc.querySelectorAll('[data-t="cell-chat-attach-remove"]')[1].focus(); const second = s.chat.page.held(s.doc); s.show(); s.chat.page.resume(s.doc.body, second);
        s.of("[data-elsewhere]").focus(); return { field, second: s.doc.querySelectorAll('[data-t="cell-chat-attach-remove"]').indexOf(s.doc.activeElement) >= 0 ? "kept" : second.at, none: s.chat.page.held(s.doc) }; })()''',
     '''{"field": [true, "half a word", 1, 4], "second": 1, "none": null}''',
     "полная отрисовка страницы возвращает клавиатуру тому же элементу разговора, с кареткой и выделением; вне разговора держать нечего"),

    ("send_stays_before_the_eyes_over_a_drawing", "",
     '''(() => { const drawn = (before, after, at) => { const s = stand(), draws = s.draws; let low = before; s.doc.placed = (el) => ({ top: 600, bottom: el.matches('[role="tablist"]') ? 600 : 900 + (el.matches("[data-cell-chat-send]") ? low : 0) });
          s.draws = (html) => { draws(html); low = after; }; s.of(at).focus(); s.drawn(); return s.doc.brought.map((el) => el === s.of("[data-cell-chat-send]")); };
        const field = "[data-cell-chat-draft]"; return { grown: drawn(0, 17, field), under: drawn(17, 17, field), elsewhere: drawn(0, 17, "[data-elsewhere]") }; })()''',
     '''{"grown": [true], "under": [], "elsewhere": []}''',
     "человек пишет, а шапка сборки выросла на строку: «Отправить» возвращается на экран; negative: он сам прокрутил её за край или пишет в другом месте — страницу не двигают"),

    ("the_path_moves_the_page_and_the_field_stays", "",
     '''await (async () => { // The page is scrolled for the path (room-scroll.js PathSight): `before` and `after` say how far «Send», or the row that waits, stands under the edge.
        const through = (s, { before = 0, after = 40, moved = true } = {}) => { s.low = before; const met = s.doc.brought.length; s.chat.page.through(s.doc, () => { s.low = after; return moved; });
          return s.doc.brought.slice(met).map((el) => el.getAttribute("data-t").slice(10)).join(" "); };
        const at = (sel) => { const s = stand(); s.of(sel).focus(); return s; }, sent = async () => { const s = stand(); await s.write(); return s; }, field = "[data-cell-chat-draft]", elsewhere = "[data-elsewhere]";
        const away = await sent(); away.of(elsewhere).focus(); away.low = 300; away.doc.fire("scroll", { target: away.doc });
        return { writes: through(at(field)), stood: through(at(field), { moved: false }), under: through(at(field), { before: 40 }), elsewhere: through(at(elsewhere)), waits: through(await sent()), away: through(away, { before: 300 }) }; })()''',
     '''{"writes": "send", "stood": "", "under": "", "elsewhere": "", "waits": "wait", "away": ""}''',
     "страница сдвинулась за путём, а человек пишет: «Отправить» под его полем возвращается на экран, так же и строка письма, которое ждёт; negative: страница не двигалась,"
     " «Отправить» и так было за краем, пишут в другом месте, от письма человек ушёл сам — разговор страницу не двигает"),

    ("what_was_not_written_again_is_not_touched", "",
     '''(() => { const s = stand(); s.doc.type('[data-t="cell-chat-draft"]', "half a wor"); const box = s.hook("cell-chat-draft"); const held = s.chat.page.held(s.doc); let touched = 0; box.focus = () => { touched += 1; }; box.setSelectionRange = () => { touched += 1; };
        s.chat.page.resume(s.doc.body, held); return [touched, s.doc.activeElement === box]; })()''',
     "[0, true]", "блок остался тем же: полю, где человек набирает слово через метод ввода, не ставят ни фокус, ни каретку"),

    ("where_a_conversation_opens", "",
     '''(() => { const at = (turns, more) => { const s = stand(more); s.chat.keep("c2", { turns }); s.away(); s.show(); return s.room().scrollTop; }; const talked = [{ role: "user", text: "q1" }, { role: "assistant", text: "a1" }];
        return { begun: at(talked), empty: at([]), stands: at(talked, { step: "" }) }; })()''',
     '''{"begun": 640, "empty": 0, "stands": 0}''',
     "начатый разговор открывается у новейшего сообщения и поля; пустой — с начала; negative: писать нельзя (модель стоит вне группы) — с начала, где причина и «Старт»"),

    ("each_conversation_stays_where_it_was_left", "",
     '''(() => { const s = stand(); s.chat.keep("c2", { turns: [{ role: "user", text: "q1" }, { role: "assistant", text: "a1" }] }); s.away(); s.show(); const opened = s.room().scrollTop, at = {};
        for (const [name, leave] of Object.entries({ drawn: () => s.show(), log: () => s.away(), other: () => { s.show("c1"); at.c1 = s.room().scrollTop; } })) { s.scroll(120); leave(); s.show(); at[name] = s.room().scrollTop; }
        s.scroll(340); s.away(); s.show(); return { opened, ...at, end: s.room().scrollTop }; })()''',
     '''{"opened": 640, "drawn": 120, "log": 120, "c1": 0, "other": 120, "end": 640}''',
     "место в разговоре своё у каждой сборки: перепись страницы, «Журнал» и другая сборка его не сбивают; стоял в конце — в конце, хотя разговор вырос"),

    ("the_same_picture_can_be_picked_again", "",
     '''await (async () => { const s = stand(); const pick = s.of("[data-cell-chat-file]"); globalThis.FileReader = class { readAsDataURL(file) { this.result = `data:${file.type};base64,QQ==`; this.onload(); } }; pick.files = [{ name: "a.png", type: "image/png", size: 1 }]; pick.value = "C:\\\\a.png";
        s.doc.fire("change", { target: pick }); await settle(); return [s.chat.of("c2").attachments.map((a) => a.name), pick.value, s.of("[data-cell-chat-file]") === pick]; })()''',
     '[["a.png"], "", true]', "выбор файла теперь остаётся на странице, поэтому его значение сбрасывается: ту же картинку можно приложить снова"),

    ("a_picture_picked_while_the_page_was_drawn", "",
     '''await (async () => { globalThis.FileReader = class { readAsDataURL(file) { this.result = `data:${file.type};base64,QQ==`; this.onload(); } }; const s = stand(); const input = () => s.of("[data-cell-chat-file]"), files = () => s.chat.of("c2").attachments.map((a) => a.name);
        const choose = async (pick, name) => { pick.files = [{ name, type: "image/png", size: 1 }]; s.doc.fire("change", { target: pick }); pick.onchange?.({ target: pick }); await settle(); return [pick === input(), files(), s.doc.querySelectorAll(".cw-attach-thumb").length]; };
        const pick = input(); s.doc.press("[data-cell-chat-file]"); s.doc.press("[data-cell-chat-file]"); s.drawn(); const under = await choose(pick, "a.png"); s.doc.press("[data-cell-chat-file]"); return [under, await choose(input(), "b.png")]; })()''',
     '[[false, ["a.png"], 1], [true, ["a.png", "b.png"], 2]]',
     "#772: пока открыто окно выбора файла, страница рисует разговор заново, и ответ окна приходит полю, которого на странице уже нет: картинка не прикладывалась, и страница молчала."
     " Теперь прикладывается, один раз, сколько бы раз окно ни открывали; negative: поле на месте — картинка тоже приложена один раз"),

    ("a_trial_waits_too", "",
     '''await both(async () => { const s = stand({ trial: true }); const over = s.words("cell-chat-over").split(".")[0]; const lead = seen(s.of(".cw-lead")) === I.t("cwChatTrial"); await s.write(); return [over, lead, s.of("[data-cell-chat-file]"), s.words("cell-chat-wait").split(" · ")[0], s.sent()[0][0]]; })''',
     json.dumps({"ru": ["Модель стоит", True, None, "Сообщение ждёт очереди", "send"], "en": ["The model is stopped", True, None, "The message waits its turn", "send"]}, ensure_ascii=False),
     "пробная строка запуска: прежние слова о пробе, та же очередь, картинок нет"),
]

if __name__ == "__main__":
    sys.exit(js_run("test_js_page_chat", "_probe_page_chat.mjs", PREAMBLE, PINS))
