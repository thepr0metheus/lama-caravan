#!/usr/bin/env python3
"""What /benchmarks says of the models nobody has identified yet, and when it reads itself again (#783).

A model's scores on the outside sites are found by its page on Hugging Face. While that page is read, or did not come, the scores are missing for a
reason of their own: the row says it, and the page asks again at the time the caravan named. Here is what is said and when, over a made-up answer and
timers in the test's hand. How it looks and what a browser does with a hidden tab: test_js_nomination_unidentified_chrome.py.

Run: python3 scripts/test_js_nomination_unidentified.py
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import ROOT, run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const module = name => import(pathToFileURL(process.env.JS_ROOT + "/" + name + ".js").href);
globalThis.ResizeObserver = class { observe() {} disconnect() {} };
globalThis.scrollTo = () => {};
globalThis.scrollY = 0;
globalThis.__fields = { toast: { textContent: "", classList: { add() {}, remove() {} } } };
const { NominationsPage } = await module("nominations-page");
const { setLang } = await module("i18n");
await setLang("ru");

// 15:53 of the first day of 1970, by the clock of a reader in London.
const AGAIN = 15 * 3600 + 53 * 60;
const PATH = "/api/nominations";
const people = {
  a: { id: "a", name: "Otter-7B", engine: "river", file: "Otter-7B/packer/one.gguf", passes: 0 },
  a2: { id: "a2", name: "Otter-7B", engine: "lake", file: "Otter-7B/packer/two.gguf", passes: 0 },
  b: { id: "b", name: "Heron-9B", engine: "river", file: "Heron-9B/packer/one.gguf", passes: 0 },
  c: { id: "c", name: "<Crane>", engine: "river", file: "Crane/packer/one.gguf", passes: 0 },
  hidden: { id: "hidden", name: "Whale-3B", engine: "river", file: "Whale-3B/packer/one.gguf", passes: 0, hidden: true },
  known: { id: "known", name: "Finch-2B", engine: "river", file: "Finch-2B/acme/one.gguf", passes: 0 },
  looped: { id: "looped", name: "Finch-2B", engine: "river", file: "Finch-2B/acme/one.gguf", passes: 2 },
};
const none = { total: 0, fresh: 0, need: 0, scored: [], scores: [], pairs: [] };
const answer = (participants, { again = AGAIN, site = {}, check } = {}) => ({
  ok: true, revision: 0, participants: people, tasks: {}, results: {}, builds: {}, changes: [], models: { known: 1 },
  nominations: { code: { id: "code", order: 0, source: "livebench_coding" } }, scores: { code: none },
  sources: { livebench_coding: { source: "livebench", at: 1000, error: null, loading: false, numbers: {}, ...site } },
  unidentified: { participants, again }, check,
});
const failed = { error: "read_failed" };
const silent = (...ids) => Object.fromEntries(ids.map(id => [id, "no_answer"]));
/** The hub answered: it has no page of these, or keeps it closed (#787). */
const closed = (...ids) => Object.fromEntries(ids.map(id => [id, "no_page"]));
/** What the caravan says of its own check of the models (#778). */
const checking = (state, enabled = false) => ({ state, enabled, done: 1, skipped: 0, total: 3, offers: {}, newCount: 0, due: { people: 0, seconds: 0 }, left: { people: 1, seconds: 90 } });

// The page over a document of the test's own: its listeners are called by hand, and its timers are kept and not run.
let timers, listeners, doc, root, edits;
const timing = { set: globalThis.setTimeout, clear: globalThis.clearTimeout, now: Date.now };
const made = () => {
  timers = new Map(); listeners = {}; edits = [];
  globalThis.setTimeout = (act, after) => { const id = Symbol(); timers.set(id, { act, after }); return id; };
  globalThis.clearTimeout = id => timers.delete(id);
  Date.now = () => (AGAIN - 420) * 1000;
  root = { innerHTML: "", style: {}, addEventListener() {}, querySelector: () => null, querySelectorAll: () => [], contains: () => false };
  doc = { hidden: false, activeElement: null, defaultView: { location: { reload() {} }, addEventListener() {} }, querySelector: () => null,
          getElementById: () => root, addEventListener: (name, act) => { (listeners[name] ||= []).push(act); } };
  const page = new NominationsPage(doc);
  // The administrator's window is not looked at here: what is sent to it is written down.
  page.editor = { box: { open: false }, open: (...asked) => { edits.push(asked); } };
  return page;
};
const reset = () => { Object.assign(globalThis, { setTimeout: timing.set, clearTimeout: timing.clear }); Date.now = timing.now; globalThis.__fetchCalls.length = 0; };
const waits = () => [...timers.values()].map(timer => timer.after);
/** So many seconds after the page was opened. */
const clock = seconds => { Date.now = () => (AGAIN - 420 + seconds) * 1000; };
/** The page's timer runs out, and the caravan says `data` then. */
const timeComes = async data => { globalThis.__fetchReply[PATH] = data; for (const { act } of [...timers.values()]) act(); await settled(); };
const reads = () => globalThis.__fetchCalls.filter(call => call.path === PATH).length;
const settled = async () => { for (let i = 0; i < 50; i++) await Promise.resolve(); await new Promise(done => setImmediate(done)); };
/** The page that opened on `data`, with nothing under way. */
const opened = async data => {
  const page = made();
  globalThis.__fetchReply[PATH] = data;
  globalThis.__fetchReply["/api/auth/me"] = { enabled: false };
  globalThis.__fetchReply["/api/engine-catalog"] = { engines: [] };
  await page.start();
  await settled();
  return page;
};
const look = async (to) => { doc.hidden = to === "hidden"; for (const act of listeners.visibilitychange) act(); await settled(); };
const text = html => html.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();
/** The words under the site's name in the opened row. */
const under = () => text((root.innerHTML.match(/<div data-t="nom-unidentified">([^]*?)<\/div>/) || ["", ""])[1]);
const shut = () => (root.innerHTML.match(/<span class="nm-muted">([^<]*)<\/span>/) || [])[1];
const button = () => (root.innerHTML.match(/<button[^>]*data-do="whichModels"[^>]*>/) || [""])[0];
"""

HF = "Hugging Face не ответил. Спросим снова в 15:53."
CLOSED = "страницы на Hugging Face нет, или она закрыта."

# How long the caravan leaves alone what did not answer, in seconds.
PAUSE = int(re.search(r"pub const PAUSE: f64 = (\d+)\.0;", (ROOT / "rust/crates/admin/src/benchmarks/attempt.rs").read_text(encoding="utf-8"))[1])

PINS = [
    ("one_silent", "const page = await opened(answer(silent('b'))); page.press('open', 'code');", "under()",
     json.dumps(f"Ещё не узнали 1 модель: {HF} Какие модели"), "одна неузнанная модель: причина и время, когда спросим снова"),
    ("builds_of_one_model", "const page = await opened(answer(silent('a', 'a2', 'b', 'c'))); page.press('open', 'code');", "under()",
     json.dumps(f"Ещё не узнали 3 модели: {HF} Какие модели"), "две сборки одной модели — одна модель"),
    ("five", "const five = Object.fromEntries([1,2,3,4,5].map(n => ['m' + n, { ...people.b, id: 'm' + n, name: 'Heron-' + n }]));"
             "const data = answer(silent(...Object.keys(five))); data.participants = five; const page = await opened(data); page.press('open', 'code');",
     "under()", json.dumps(f"Ещё не узнали 5 моделей: {HF} Какие модели"), "пять моделей — своя форма числа"),
    ("reading", "const page = await opened(answer({ a: 'reading', b: 'no_answer' }, { site: { loading: true } })); page.press('open', 'code');", "under()",
     '"Узнаём модели на Hugging Face… Какие модели"', "идёт чтение — об отказе пока ни слова"),
    ("no_page", "const page = await opened(answer(closed('a', 'a2', 'b'), { again: null })); const lead = shut(); page.press('open', 'code');",
     "[lead, under(), waits()]", json.dumps(["пока нет данных", f"Не узнали 2 модели: {CLOSED} Какие модели", []]),
     "сайт ответил, что страницы нет или она закрыта: времени нового вопроса нет, строка не обещает оценок, и страница ничего не ждёт"),
    ("silent_and_no_page", "const page = await opened(answer({ ...silent('a', 'b'), ...closed('c') })); const lead = shut(); page.press('open', 'code'); const before = under();"
                           "page.press('whichModels', '');",
     "[lead, before, under(), waits()]",
     json.dumps(["оценки ещё читаются", f"Ещё не узнали 2 модели: {HF} Не узнали 1 модель: {CLOSED} Какие модели",
                 f"Ещё не узнали 2 модели: {HF} Не узнали 1 модель: {CLOSED} Какие модели Otter-7B, Heron-9B &lt;Crane&gt;", [421000]]),
     "сайт об одних промолчал, о другой ответил — у каждых своя фраза, своё число и свои имена, а срок — тех, о ком спросим снова"),
    ("reading_and_no_page", "const page = await opened(answer({ a: 'reading', ...closed('b') }, { again: null, site: { loading: true } })); page.press('open', 'code'); page.press('whichModels', '');",
     "under()", '"Узнаём модели на Hugging Face… Какие модели Otter-7B, Heron-9B"', "пока читаем, ни о чьей странице приговора нет, и имена — одним списком"),
    ("nobody", "const page = await opened(answer({})); page.press('open', 'code');", "[under(), button()]", '["",""]', "все узнаны — строки нет"),
    ("unseen", "const page = await opened(answer(silent('hidden', 'b'))); page.press('open', 'code'); const all = under(); page.press('filter', 'repeat');"
               "page.press('open', 'code');", "[all, under()]", json.dumps([f"Ещё не узнали 1 модель: {HF} Какие модели", ""]),
     "выключенный участник не в счёт, и модель, которой нет в выбранном списке, тоже"),
    ("names", "const page = await opened(answer(silent('a', 'a2', 'b', 'c'))); page.press('open', 'code'); const before = [button().includes('aria-expanded=\"false\"'), root.innerHTML.includes('Heron-9B')];"
              "page.press('whichModels', '');",
     "[before, button().includes('aria-expanded=\"true\"'), under(), root.innerHTML.includes('<Crane>'), edits]",
     json.dumps([[True, False], True, f"Ещё не узнали 3 модели: {HF} Какие модели Otter-7B, Heron-9B, &lt;Crane&gt;", False, []]),
     "имена открываются по нажатию, каждое один раз, и экранированы"),
    ("names_stay", "const page = await opened(answer(silent('b'))); page.press('open', 'code'); page.press('whichModels', ''); const open = under(); await page.load(); const again = under(); page.press('whichModels', '');",
     "[open === again, open.endsWith('Heron-9B'), under().endsWith('Какие модели')]", "[true,true,true]",
     "открытые имена переживают новое чтение страницы и закрываются вторым нажатием"),
    ("no_word", "const data = answer({}); delete data.unidentified; const page = await opened(data); const closed = shut(); page.press('open', 'code');",
     "[closed, under(), waits()]", '["пока нет данных","",[]]', "прежний выпуск Каравана об этом не говорит (страница открыта, а его вернули) — она работает как раньше"),
    ("shut_waits", "const page = await opened(answer(silent('b')));", "shut()", '"оценки ещё читаются"', "закрытая строка: оценок нет, потому что модель не узнана"),
    ("shut_truly_empty", "await opened(answer({}));", "shut()", '"пока нет данных"', "все узнаны, а чисел нет — прежние слова"),
    ("shut_not_seen", "const page = await opened(answer(silent('hidden')));", "shut()", '"пока нет данных"', "не узнан только выключенный — прежние слова"),
    ("shut_never_read", "const page = await opened(answer(silent('b'), { site: { at: null, error: 'read_failed' } }));", "shut()", '"пока нет данных"',
     "сайт ещё ни разу не прочитан — причина в нём, а не в модели"),
    ("shut_old_table", "const page = await opened(answer(silent('b'), { site: { error: 'read_failed' } }));", "shut()", '"оценки ещё читаются"',
     "последнее чтение сайта не удалось, но таблица есть — причина в модели"),
    ("shut_no_column", "const said = []; for (const error of ['missing_column', 'missing_baseline']) { await opened(answer(silent('b'), { site: { error } })); said.push(shut()); }", "said",
     '["пока нет данных","пока нет данных"]', "на сайте нет самого показателя — узнанная модель его не даст"),
    ("shut_loading", "const page = await opened(answer({ b: 'reading' }, { site: { loading: true } }));", "shut()", '"читаются…"', "сайт читается сейчас — прежнее слово"),
    ("at_the_named_time", "const page = await opened(answer(silent('b')));", "[waits(), reads()]", "[[421000],1]",
     "страница перечитает себя через секунду после названного времени, и таймер один"),
    ("asks_once", "const page = await opened(answer(silent('b'))); await timeComes(answer({}, { again: null }));",
     "[reads(), waits()]", "[2,[]]", "в названное время — одно чтение; узнали всех — ждать больше нечего"),
    ("while_reading", "const page = await opened(answer({ b: 'reading' }, { again: null, site: { loading: true } }));", "waits()", "[2500]", "идёт чтение — срок прежний"),
    ("nothing_to_wait_for", "const page = await opened(answer({}, { again: null }));", "waits()", "[]", "ждать нечего — таймера нет"),
    ("time_is_behind", "const page = await opened(answer(silent('b'), { again: AGAIN - 421 }));", "waits()", "[30000]",
     "названное время позади — не чаще раза в полминуты"),
    ("far_clock", "const page = await opened(answer(silent('b'), { again: AGAIN + 90 * 86400 }));", "waits()", "[601000]",
     "часы браузера отстали — ждём не дольше паузы Каравана"),
    ("site_failed", "await opened(answer({}, { again: null, site: failed })); const said = [waits()];"
                    "clock(602); await timeComes(answer({}, { again: null, site: { ...failed, loading: true } })); said.push(waits());"
                    "clock(614); await timeComes(answer({}, { again: null, site: failed })); said.push(waits());"
                    "clock(1216); await timeComes(answer({}, { again: null })); said.push(waits());",
     "[said, reads()]", "[[[601000],[2500],[601000],[]],4]",
     "все модели узнаны, а сайт не ответил — страница прочтёт себя через 10 минут и 1 с, и так после каждого отказа; сайт ответил — ждать нечего"),
    ("site_and_models", "await opened(answer(silent('b'), { site: failed })); const said = [waits()];"
                        "clock(421); await timeComes(answer({ b: 'reading' }, { again: null, site: { ...failed, loading: true } })); said.push(waits());"
                        "clock(424); await timeComes(answer(silent('b'), { again: AGAIN + 601, site: failed })); said.push(waits());"
                        "clock(601); await timeComes(answer(silent('b'), { again: AGAIN + 3600, site: failed })); said.push(waits());",
     "said", "[[421000],[2500],[177000],[601000]]",
     "не ответили и сайт, и Hugging Face — срок ближайший: чтение ради моделей не отодвигает срок сайта, и час ожидания моделей его не закрывает"),
    ("two_sites", "const both = (one, other) => { const data = answer({}, { again: null, site: one }); data.sources.arena_webdev = { ...data.sources.livebench_coding, error: null, loading: false, ...other }; return data; };"
                  "await opened(both(failed, {})); const said = [waits()];"
                  "clock(300); await timeComes(both(failed, failed)); said.push(waits());"
                  "clock(601); await timeComes(both({ ...failed, loading: true }, failed)); said.push(waits());"
                  "clock(604); await timeComes(both({}, failed)); said.push(waits());",
     "said", "[[601000],[301000],[2500],[297000]]", "два сайта не ответили в разное время — у каждого свои 10 минут: ответ первого не отодвигает срок второго"),
    ("site_and_check", "const said = []; for (const state of ['running', 'scheduled', 'done']) { await opened(answer({}, { again: null, site: failed, check: checking(state) })); said.push(waits()); }",
     "said", "[[2500],[30000],[601000]]", "сайт не ответил, а проверка моделей идёт или назначена — сроки проверки короче, и таймер один"),
    ("site_without_measure", "const said = []; for (const error of ['missing_column', 'missing_baseline']) { await opened(answer({}, { again: null, site: { error } })); said.push(waits()); }",
     "said", "[[],[]]", "сайт ответил, но такого показателя на нём нет — ждать нечего"),
    ("site_and_clock", "const page = await opened(answer({}, { again: null, site: failed })); clock(-7200); await page.load();", "waits()", "[601000]",
     "часы браузера перевели назад — сайта ждём не дольше паузы Каравана"),
    ("site_unheard", "const page = await opened(answer({}, { again: null, site: failed })); clock(601); globalThis.__fetchReply[PATH] = { __status: 503, error: 'later' }; await page.load();",
     "waits()", "[3200,30000]", "Караван не ответил, когда пора спросить о сайте, — страница спросит через полминуты, а не через 10 минут"),
    ("site_looked_twice", "const page = await opened(answer({}, { again: null, site: failed })); clock(700); clearTimeout(page.timer); page.later();", "waits()", "[30000]",
     "срок сайта ставит новый ответ: таймер, посчитанный без ответа, его не отодвигает"),
    ("one_pause", "const { NominationUnidentified } = await module('nomination-unidentified');", "NominationUnidentified.PAUSE", str(PAUSE * 1000),
     "пауза страницы — пауза Каравана из attempt.rs"),
    ("check_runs", "const page = await opened(answer(silent('b'), { again: AGAIN + 3600, check: checking('running') })); const during = waits();"
                   "await timeComes(answer(silent('b'), { again: AGAIN + 3600, check: checking('done') }));",
     "[during, waits(), reads()]", "[[2500],[601000],2]",
     "идёт проверка моделей, а Hugging Face спросят через час — чтение каждые 2,5 с; проверка кончилась — остался срок Hugging Face, таймер всё время один"),
    ("check_to_come", "const said = []; for (const [again, check] of [[AGAIN, checking('scheduled')], [AGAIN, checking('idle', true)], [AGAIN - 410, checking('idle', true)],"
                      "[AGAIN, checking('stopped')]]) { await opened(answer(silent('b'), { again, check })); said.push(waits()); }",
     "said", "[[30000],[30000],[11000],[421000]]", "проверка назначена или включена каждую ночь — раз в полминуты, а что наступит раньше, то и берём; проверки не будет — срок Hugging Face"),
    ("hidden_tab", "const page = await opened(answer(silent('b'))); await look('hidden'); const away = [waits(), reads()]; await page.load(); const late = waits(); await look('visible');",
     "[away, late, reads(), waits()]", "[[[],1],[],3,[421000]]",
     "вкладку скрыли — таймера нет, и ответ, пришедший потом, его не заводит; вернулись — чтение сразу"),
    ("no_answer_at_all", "const page = await opened(answer(silent('b'))); globalThis.__fetchReply[PATH] = { __status: 503, error: 'later' }; Date.now = () => (AGAIN + 1) * 1000; await page.load();",
     "waits()", "[3200,30000]", "Караван не ответил в названное время — страница спросит ещё раз; второй таймер прячет слова отказа"),
]


if __name__ == "__main__":
    sys.exit(run("js nomination-unidentified", ".probe_js_nomination_unidentified.tmp.mjs", PREAMBLE, PINS))
