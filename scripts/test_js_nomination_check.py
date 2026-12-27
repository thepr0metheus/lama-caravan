#!/usr/bin/env python3
"""#784. The bar of a check on /benchmarks and the window «Check models» (nomination-check.js): what the bar says in each state of the check, and what the window has chosen by the
button that opened it.

The modules are loaded for real over a made-up answer; no browser, no controller. How they look, and the way of a check from its start to its end: test_js_nominations_chrome.py.

Run: python3 scripts/test_js_nomination_check.py
"""
import json

from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
const { NominationRows } = await import("../static/js/nomination-rows.js");
const { NominationsPage } = await import("../static/js/nominations-page.js");
const { NominationWindow } = await import("../static/js/nomination-window.js");
const { setLang, t } = await import("../static/js/i18n.js");
await setLang("en");
const reset = () => {};
const strip = (html) => html.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();
const presses = (html) => [...html.matchAll(/data-do="([^"]*)" data-value="([^"]*)"/g)].map((one) => one.slice(1).filter(Boolean).join(" "));
/** A page over six participants, in the order the caravan keeps them: `elm` was asked and cannot be now, `amber` was asked, `birch` was asked on an engine's version before, nobody
 *  asked `cedar`, nor `dahlia`, whose group is off, nor `looped`. Three categories have tasks of the caravan's own, `logic` is hidden, `plain` has a task nobody can check. */
const page = ({ admin = true, mode = "all", status = {}, gone = [], ready = async () => true, answer = async () => ({}) } = {}) => {
  const person = (id, more = {}) => [id, { id, name: id[0].toUpperCase() + id.slice(1), engine: "river", version: "2", file: `${id}/${id}/Q4`, passes: 0, cell: `c-${id}`, ...more }];
  const task = (id, nomination, more = {}) => [id, { id, nomination, title: `Task ${id}`, text: `Text of ${id}`, answer: "7", fresh: false, asked: 3, solved: 3, waiting: 0, by: { user: "Tester" }, at: 100000, ...more }];
  const asked = { elm: "2", amber: "2", birch: "1" };
  const tasks = Object.fromEntries([task("n1", "count"), task("n2", "count"), task("n3", "count", { removed: true }), task("c1", "code"), task("w1", "tale", { answer: undefined, rule: "It is whole." }),
    task("l1", "logic"), task("p1", "plain", { answer: undefined })].filter(([id]) => !gone.includes(id)));
  const nominations = Object.fromEntries([["all", 0], ["count", 1], ["code", 2], ["tale", 3], ["logic", 4], ["plain", 5], ["front", 6]].map(([id, order]) =>
    [id, { id, order, hidden: id === "logic", last: null, ...(["tale", "plain"].includes(id) && { name: id[0].toUpperCase() + id.slice(1) }), ...(id === "front" && { source: "arena_webdev" }) }]));
  const participants = Object.fromEntries([person("elm"), person("amber"), person("birch"), person("cedar"), person("dahlia"), person("looped", { passes: 3 })].filter(([id]) => !gone.includes(id)));
  const offer = (cell, seconds, more = {}) => ({ cell, cards: ["Toy card"], seconds, estimated: seconds === 45, newCount: 1, ...more });
  const data = { revision: 7, sources: { arena_webdev: { at: 100000, numbers: {} } }, builds: {}, models: {}, answers: { lock: "lock", kept: {}, texts: 0 }, changes: [], nominations, participants, tasks,
    results: Object.fromEntries(Object.entries(asked).map(([id, version]) => [id, Object.fromEntries(Object.keys(tasks).map((key) => [key, { mark: "yes", seconds: 9, version }]))])),
    check: { state: "idle", enabled: true, number: 4, done: 0, skipped: 0, total: null, waiting: false, error: null, answersReady: true, newCount: 7, due: { people: 2, seconds: 225 },
      offers: { elm: { reason: "variant", seconds: 12, estimated: false, newCount: 0 }, amber: offer("c-amber", 12, { startSeconds: 40 }), birch: offer("c-birch", 20), cedar: offer("c-cedar", 45),
        dahlia: { ...offer("c-dahlia", 45), reason: "off", newCount: 0 }, looped: offer("c-looped", 45) }, ...status } };
  data.scores = Object.fromEntries(Object.keys(nominations).map((id) => {
    const live = Object.values(tasks).filter((q) => !q.removed && (id === "all" || q.nomination === id)), n = live.length;
    return [id, { total: n, fresh: 0, need: n, scored: live.map((q) => q.id), pairs: [], scores: Object.keys(participants).map((participant) => { const did = n && asked[participant];
      return { participant, solved: did ? n : 0, asked: did ? n : 0, waiting: 0, stale: Boolean(did && did !== "2"), seconds: did ? 9 : null, state: did ? "yes" : "none" }; }) }];
  }));
  const made = Object.assign(Object.create(NominationsPage.prototype), { data, admin, mode, user: "Tester", engines: [], open: "", part: "results", task: "", mark: "",
    root: { querySelector: () => null }, unidentified: { explains: () => false, html: () => "" },
    answers: { refused: () => "", kept: () => false, shut: () => "", open: () => undefined, one: () => "", button: () => "", password: { ready: () => ready(made) } },
    paint() { this.rows = new NominationRows(this); }, async load() { this.paint(); }, focus() {} });
  const parts = {}, sent = [];
  made.editor = Object.assign(Object.create(NominationWindow.prototype), { page: made, sent,
    box: { open: false, innerHTML: "", showModal() { this.open = true; }, close() { this.open = false; }, querySelectorAll: () => [], querySelector: (key) => (parts[key] ??= {}) },
    async post(op, body) { sent.push(body); return answer(made, body); } });
  made.paint();
  return made;
};
/** The strip of a check: its words, what is pressed in it, and how far it has come. */
const strip_of = (status, more) => {
  const html = page({ status, ...more }).rows.check.bar(), at = html.indexOf("nm-progress");
  if (at < 0) return "";
  const own = html.slice(html.lastIndexOf("<div", at)), [, total, done] = own.match(/<progress max="(\d+)" value="(\d+)"/) ?? [];
  return [strip(own), presses(own), total ? `${done} of ${total}` : "no strip"];
};
/** In the middle of a check: thirteen of sixty are behind, and the third of the eleven tasks of its category is being asked. */
const middle = { state: "running", participant: "amber", nomination: "count", task: "n1", step: { at: 3, of: 11 }, done: 12, skipped: 1, total: 60, left: { people: 2, seconds: 2100 } };
const over = (state, more) => strip_of({ state, done: 11, skipped: 0, total: 11, ...more });
const row = (made, id) => { made.open = id; return made.rows.row(made.rows.list.rows.find((one) => one.id === id)); };
/** The buttons that start a check, wherever they stand in this piece of the page. */
const doors = (html) => presses(html).filter((one) => one.startsWith("check"));
/** Who stands under «Not tested yet» of row `id`: a button, or a name and the hint over it. */
const names = (made, id) => { const html = row(made, id), own = html.slice(html.indexOf("Not tested yet")).split("</p>")[0];
  return [...own.matchAll(/<(button|span) (?:[^>]* )?title="([^"]*)"[^>]*>(.*?)<\/\1>(?!<\/span>)/g)].map(([, kind, hint, name]) => [kind, strip(name), hint]); };
/** What the window has chosen: whom, on what, when, and the one task it is about. */
const chosen = ({ editor: { part } }) => [[...part.who], [...part.what], part.when, part.task ?? ""];
const estimate = (made) => made.editor.box.querySelector(".nm-estimate").textContent;
/** The window by button `action` with `value` in the open row `id`. */
const opened = async (action, value = "", { open = "", ...more } = {}) => { const made = page(more); made.open = open; await made.press(action, value); return made; };
"""

PINS = [
    # The bar.
    ("idle", "", "[strip_of({}), strip_of({ state: 'idle' }, { admin: false })]", '["", ""]', "with no check there is no bar"),
    ("scheduled", "", "strip_of({ ...middle, state: 'scheduled', done: 0, skipped: 0, left: { people: 2, seconds: 3000 } })",
     '["Check scheduled for 02:00: 2 participants, about 50 min Stop", ["halt 4"], "no strip"]', "a check to come says whom it will ask and how long that takes: no task and no strip, for nobody is asked yet"),
    ("scheduled_empty", "", "strip_of({ state: 'scheduled', left: { people: 0, seconds: 0 }, total: 9, done: 2 })",
     '["Scheduled for 02:00 · No new tasks Stop", ["halt 4"], "no strip"]', "a nightly one that broke off may have nothing left to ask, and it is stopped as any other"),
    ("scheduled_nobody", "", "strip_of({ ...middle, state: 'scheduled', done: 0, skipped: 0, left: { people: 0, seconds: 0 } })[0]", '"Scheduled for 02:00 · Nobody to ask Stop"',
     "one whose chosen participants are all hidden by now has its tasks, and nobody to give them to"),
    ("resuming", "const back = { ...middle, resuming: true };", "[strip_of(back), strip_of(back, { admin: false }), strip_of({ ...back, state: 'stopping' })[0]]",
     '[["The caravan was updated. The check will go on in a moment. Stop", ["halt 4"], "13 of 60"], ["The caravan was updated. The check will go on in a moment.", [], "13 of 60"], "Stopping…"]',
     "after an update the check waits for the first word of its machine, says so, and keeps its place in the strip (#790)"),
    ("running", "", "strip_of(middle)", '["Checking Amber Arithmetic, task 3 of 11 · 14 of 60 in all · about 35 min left Stop", ["halt 4"], "13 of 60"]',
     "a check at work names the model, the category, the task in it, how many in all and the time that is left"),
    ("left", "", "[59, 60, 61, 3600, 5400].map((seconds) => strip_of({ ...middle, left: { people: 1, seconds } })[0].split(' in all · ')[1])",
     '["less than a minute left Stop", "about 1 min left Stop", "about 2 min left Stop", "about 1 h left Stop", "about 1 h 30 min left Stop"]', "the last seconds are less than a minute, and never none"),
    ("waiting", "", "strip_of({ ...middle, waiting: true })", '["Waiting for the card Amber Arithmetic, task 3 of 11 · 14 of 60 in all Stop", ["halt 4"], "13 of 60"]',
     "while it waits for the card nobody knows how long that takes, and no time is said"),
    ("last_answer", "", "strip_of({ state: 'running', done: 59, skipped: 1, total: 60, left: { people: 0, seconds: 0 } })", '["Checking 60 of 60 in all Stop", ["halt 4"], "60 of 60"]',
     "between the last answer and the end nobody is asked"),
    ("nameless", "", "strip_of(middle, { gone: ['amber'] })[0]", '"Checking Arithmetic, task 3 of 11 · 14 of 60 in all · about 35 min left Stop"', "a participant that has left the page has no name to say"),
    ("stopping", "", "strip_of({ ...middle, state: 'stopping', left: undefined })", '["Stopping…", [], "13 of 60"]', "a check that stops has nothing to stop any more"),
    ("over_quiet", "", "[over('done'), over('stopped', { done: 4 })]", '["", ""]', "a check that came to its end leaves no bar, and so does one a person stopped"),
    ("over_missed", "const missed = { skipped: 2, done: 9, offers: { amber: { seconds: 12, missed: { model: 2 } } } };", "[over('done', missed), over('stopped', missed)]",
     '[["Check complete · 9 of 11 Amber · 2 tasks · Model did not respond", [], "no strip"], ["Check stopped · 9 of 11 Amber · 2 tasks · Model did not respond", [], "no strip"]]',
     "what was passed over keeps the bar, with the reasons of each"),
    ("over_text", "", "over('done', { offers: { birch: { seconds: 12, refused: 'full' } } })[0].split(' · ').slice(0, 3)", '["Check complete", "11 of 11 Birch", "There is no more room for the texts of the answers. Permanently delete the tasks you do not need."]',
     "and so does a text that was not kept"),
    ("departed", "const skips = { state: 'done', skipped: 4, offers: { lost: { missed: { group: 4 } } } }, made = page({ status: skips });"
     " made.data.builds = { c1: { id: 'other', name: 'Other' }, c2: { id: 'lost', name: 'Lost', passes: 3, auto: false } }; made.paint();",
     "[strip(made.rows.check.missed()), strip_of(skips)[0]]",
     '["Lost loop × 3 · 4 tasks · No assembly in an on-demand group", "Check complete 4 tasks · No assembly in an on-demand group"]',
     "whoever left the page is named by its build, and where the build is deleted too the reason still stands"),
    ("gone_during_password", """globalThis.__fields = {}; globalThis.__fields.toast = { textContent: "", classList: { add() {}, remove() {} } };
        const made = await opened("check", "c1", {ready: async p => { delete p.data.tasks.c1; p.paint(); return true; }});""",
     "[made.editor.box.open, globalThis.__fields.toast.textContent]", '[false, "Task removed"]', "the chosen task was erased while the password was asked for"),
    ("visible_head", """const made = page(); made.open = "count"; Object.defineProperty(made,"covered",{value:20});
        window.scrollY = 100; window.innerHeight = 600; made.line = () => null;
        made.root.querySelectorAll = () => [12,80].map((bottom,i) => ({ dataset:{tId:["count","code"][i]}, querySelector: () => null, getBoundingClientRect: () => ({top:bottom-40,bottom}) }));""",
     "made.held()[0].value", '"code"', "a category above the sticky bar cannot keep the visible one in place"),
    ("over_gone", "", "over('done', { skipped: 2, done: 9 })", '["Check complete · 9 of 11", [], "no strip"]', "tasks passed over with nobody left to name them for keep it too"),
    ("over_error", "", "[over('done', { error: 'hand' })[0].replace(t('nomHandStop'), 'BY HAND'), over('failed', { error: 'worker', done: 0 })[0], over('restarted', { done: 3 })[0]]",
     '["Check complete · 11 of 11 BY HAND", "Check interrupted by an error · 0 of 11 Could not start the check", "The caravan restarted. The check stopped and completed marks were saved. · 3 of 11"]',
     "an error and a restart of the caravan are always told"),
    ("viewer", "", "[strip_of(middle, { admin: false }), page({ status: middle, admin: false }).rows.check.bar().includes('nm-night')]",
     '[["Checking Amber Arithmetic, task 3 of 11 · 14 of 60 in all · about 35 min left", [], "13 of 60"], false]', "a viewer sees the bar and none of its buttons"),
    ("night", "const line = (status) => strip(page({ status }).rows.check.bar());", "[line({}), line({ newCount: 0, due: { people: 0, seconds: 0 } })]",
     '["Check new tasks every night from 02:00 New work · 2 participants, 7 tasks, about 4 min", "Check new tasks every night from 02:00 No new tasks"]',
     "the line of the nightly switch says the numbers of the controller: it counts the pauses and the starts too"),
    ("languages", "const said = []; for (const lang of ['ru', 'de', 'es', 'zh', 'ar']) { await setLang(lang); for (const status of [{ ...middle, state: 'scheduled' }, middle, { ...middle, left: { people: 1, seconds: 9 } },"
     " { ...middle, waiting: true }, { ...middle, state: 'stopping' }, { ...middle, state: 'restarted' }, { ...middle, resuming: true }]) said.push(strip_of(status)[0]); } await setLang('en');",
     "[said.slice(0, 3), new Set(said).size, said.some((one) => /nom[A-Z]|[{}]|undefined/.test(one))]",
     '[["Проверка назначена на 02:00: 2 участника, примерно 35 мин Остановить", "Проверяется Amber Счёт, задание 3 из 11 · всего 14 из 60 · осталось около 35 мин Остановить",'
     ' "Проверяется Amber Счёт, задание 3 из 11 · всего 14 из 60 · осталось меньше минуты Остановить"], 35, false]', "each language has words of its own for them"),
    # The doors of the window.
    ("doors", "const made = page(), html = made.rows.html();", "[doors(html), doors(row(made, 'count')), strip(html).match(/Tested.*?…/)?.[0]]",
     '[["check", "checkAgain"], ["checkCategory count", "checkPerson cedar", "checkPerson looped"], "Tested 3 of 6 · 1 outdated after updating river Check again…"]',
     "the window opens from the toolbar, from the number of the outdated, from an opened category and from a name nobody asked"),
    ("names", "", "names(page(), 'count')", '[["button", "Cedar", "Check this model"], ["span", "Dahlia", "Group switched off"], ["button", "Looped loop × 3", "Check this model"]]',
     "whoever cannot be asked is a name, and the hint says why"),
    ("doors_viewer", "const made = page({ admin: false });", "[doors(made.rows.html()), doors(row(made, 'count')), names(made, 'count')]", "[[], [], []]", "a viewer has names alone"),
    ("doors_busy", "", "['scheduled', 'running', 'stopping'].map((state) => { const made = page({ status: { ...middle, state } }); return doors(made.rows.html() + row(made, 'count')); })", "[[], [], []]",
     "one check goes at a time: while there is one nothing starts another"),
    ("doors_over", "", "['stopped', 'restarted', 'done', 'failed'].map((state) => doors(row(page({ status: { state, left: undefined } }), 'count')).length)", "[3, 3, 3, 3]", "and after it they are back"),
    ("doors_idle_row", "const made = page();", "[doors(row(made, 'plain')), names(made, 'plain'), doors(row(made, 'front')), doors(row(made, 'all'))]",
     '[[], [], [], ["checkCategory all", "checkPerson cedar", "checkPerson looped"]]', "a category with no task the caravan can give opens no window, and the overall row has everybody's"),
    ("again_free", "const made = page(); made.data.check.offers.birch.reason = 'off'; made.paint();", "doors(made.rows.html())", '["check"]', "where none of the outdated can be asked there is nothing to press"),
    ("again_shown", "", "['plain', 'repeat'].map((mode) => doors(page({ mode }).rows.html()))", '[["check", "checkAgain"], ["check"]]', "the button goes with the number, and that is of whoever is on the page"),
    # What is chosen in it.
    ("from_toolbar", "const made = await opened('check');", "chosen(made)", '[[], ["count", "code", "tale"], "night", ""]', "with nothing named every category with our tasks is chosen, and nobody of the participants"),
    ("from_category", "const made = await opened('checkCategory', 'code', { open: 'code' });", "chosen(made)", '[[], ["code"], "night", ""]', "from a category it alone is chosen"),
    ("from_person", "const made = await opened('checkPerson', 'cedar', { open: 'count' });", "chosen(made)", '[["cedar"], ["count"], "night", ""]', "from a name, its category and that model"),
    ("from_person_all", "const made = await opened('checkPerson', 'cedar', { open: 'all' });", "chosen(made)", '[["cedar"], ["count", "code", "tale"], "night", ""]', "in the overall row, that model and every category"),
    ("from_outdated", "const made = await opened('checkAgain');", "chosen(made)", '[["birch"], ["count", "code", "tale"], "night", ""]', "from the number of the outdated, they and every category"),
    ("from_outdated_free", "const made = page(); made.data.scores.all.scores.find((one) => one.participant === 'elm').stale = true; made.paint(); await made.press('checkAgain', '');",
     "[/\\d outdated/.exec(strip(made.rows.html()))[0], chosen(made)[0]]", '["2 outdated", ["birch"]]', "one of them who cannot be asked now is counted there and not chosen"),
    ("from_task", "const made = await opened('check', 'c1');", "[chosen(made), made.editor.part.selected().map((q) => q.id)]", '[[[], ["count", "code", "tale"], "night", "c1"], ["c1"]]', "from a task, that task alone"),
    ("order", "const made = await opened('check');", "made.editor.part.people.map((p) => p.id)", '["cedar", "looped", "birch", "amber", "elm", "dahlia"]',
     "first whoever nobody asked, then the outdated, then the rest, and those who cannot be asked at the end"),
    ("order_chosen", "const of = async (...way) => (await opened(...way)).editor.part.people.map((p) => p.id);", "[await of('checkPerson', 'looped', { open: 'count' }), await of('checkAgain')]",
     '[["looped", "cedar", "birch", "amber", "elm", "dahlia"], ["birch", "cedar", "looped", "amber", "elm", "dahlia"]]', "whoever the way to the window has chosen is the first, and the rest stand as ever"),
    ("order_stays", "const made = await opened('checkAgain'), { part, box } = made.editor, html = box.innerHTML, order = part.people.map((p) => p.id).join();",
     "[['who', 'birch'], ['who', 'amber'], ['select', 'new'], ['select', 'stale'], ['select', 'all'], ['what', 'code'], ['when', 'now']]"
     ".map(([action, value]) => { part.press(action, value); return [...part.who].length + (box.innerHTML === html && made.editor.part === part && part.people.map((p) => p.id).join() === order ? '' : ' moved'); })",
     '["0", "1", "2", "1", "4", "4", "4"]', "the order is made once, as the window opens: no press moves a row under the hand"),
    ("time", "const made = await opened('checkCategory', 'count', { open: 'count' }); const said = (...who) => { made.editor.part.who = new Set(who); made.editor.part.update(); return estimate(made).split('.')[0]; };",
     "[said('amber'), said('birch'), said('amber', 'birch'), said('cedar'), said()]",
     '["1 participant × 2 tasks, about 2\u00a0min", "1 participant × 2 tasks, about 1\u00a0min", "2 participants × 2 tasks, about 2\u00a0min", "1 participant × 2 tasks, about 2\u00a0min", "Select participants and tasks"]',
     "the window counts a start where one was measured, and each task with its pause, by the numbers of the controller"),
    # The way to it.
    ("password", "let go; const made = page({ ready: () => new Promise((done) => { go = done; }) }); made.open = 'count'; const way = made.press('checkPerson', 'cedar');"
     " const before = made.editor.box.open; made.data = JSON.parse(JSON.stringify(made.data)); made.open = 'code'; made.paint(); go(true); await way;",
     "[before, chosen(made)]", '[false, [["cedar"], ["count"], "night", ""]]', "a password is made up on the way: what was chosen stays, though the page was drawn anew and another row opened"),
    ("password_no", "const made = await opened('checkAgain', '', { ready: async () => false });", "[made.editor.box.open, made.editor.part ?? null]", "[false, null]", "with no password made up there is no window"),
    ("refused", "const made = await opened('checkCategory', 'count', { open: 'count', answer: async (made) => { made.data.revision = 8; throw Object.assign(new Error('changed'), { status: 409, data: {} }); } });"
     " const { part } = made.editor; part.press('who', 'amber'); part.press('who', 'cedar'); part.press('what', 'code'); part.press('when', 'now'); await part.press('begin').catch(() => {});",
     "[chosen(made), made.editor.part !== part, made.editor.sent]",
     '[[["amber", "cedar"], ["count", "code"], "now", ""], true, [{"action": "start", "revision": 7, "participants": ["amber", "cedar"], "when": "now", "nominations": ["count", "code"]}]]',
     "a refusal because the page is old keeps the choice, and the time of it too"),
    ("refused_task", "const made = await opened('check', 'c1', { answer: async (made) => { made.data.tasks.c1.removed = true; throw Object.assign(new Error('changed'), { status: 409, data: {} }); } });"
     " made.editor.part.press('who', 'amber'); await made.editor.part.press('begin').catch(() => {});", "[made.editor.box.open, made.editor.sent[0].task]", '[false, "c1"]', "a task that is gone by then shuts its window"),
    ("viewer_press", "const made = await opened('checkPerson', 'cedar', { open: 'count', admin: false });", "made.editor.box.open", "false", "a viewer opens no window, whatever is pressed"),
]

if __name__ == "__main__":
    raise SystemExit(run("the bar and the window of a check", "._nomination_check.mjs", PREAMBLE, [(name, setup, expr, json.dumps(json.loads(want)), said) for name, setup, expr, want, said in PINS]))
