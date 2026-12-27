#!/usr/bin/env python3
"""#779. What /benchmarks says of the blind judges and what it offers to press (nomination-judges.js, nomination-jury.js, nomination-verdicts.js).

The modules are loaded for real, with the words of the page; no browser, no controller. How the windows look and what a hand does in them:
test_js_nomination_judges_chrome.py.

Run: python3 scripts/test_js_nomination_judges.py
"""
import json

from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
const { NominationJudges } = await import("../static/js/nomination-judges.js");
const { NominationJury } = await import("../static/js/nomination-jury.js");
const { NominationVerdicts } = await import("../static/js/nomination-verdicts.js");
const { NominationPeople } = await import("../static/js/nomination-people.js");
const { NominationRows } = await import("../static/js/nomination-rows.js");
const { NominationsPage } = await import("../static/js/nominations-page.js");
const { NominationWindow } = await import("../static/js/nomination-window.js");
const { NominationAnswers } = await import("../static/js/nomination-answers.js");
const { setLang, errorWords } = await import("../static/js/i18n.js");
await setLang("en");
globalThis.__fields = {};
const reset = () => {};
const strip = (html) => html.replace(/<[^>]*>/g, " ").replace(/&#39;/g, "'").replace(/\s+/g, " ").trim();
const presses = (html) => [...html.matchAll(/data-do="([^"]*)"/g)].map((one) => one[1]);
/** A page over one category of two tasks, `told` being what the controller says of its judges, `said` the scores: {participant: {task: [lines]}}. */
const page = (told, { admin = true, said = {}, refused = null } = {}) => {
  const people = ["amber", "birch"], tasks = ["t1", "t2"];
  const mark = (lines) => {
    if (!lines) return { mark: "pending", seconds: null };
    const scores = lines.filter((line) => line.counts).map((line) => line.score), mean = scores.reduce((a, b) => a + b, 0) / scores.length;
    return { mark: mean >= 7 ? "yes" : "no", mean, apart: Math.max(...scores) - Math.min(...scores) >= 4, said: lines, seconds: 3 };
  };
  const data = { revision: 1, changes: [], sources: {}, builds: {}, models: {}, answers: { lock: "lock", kept: {}, texts: 0 },
    nominations: { all: { id: "all", order: 0 }, tale: { id: "tale", order: 1, name: "Tales", check: "judges" } },
    participants: Object.fromEntries(people.map((id) => [id, { id, name: id, engine: "river", file: `${id}/${id}/Q4`, passes: 0 }])),
    tasks: Object.fromEntries(tasks.map((id) => [id, { id, nomination: "tale", text: `Tell of ${id}.`, rule: "It is whole.", by: { user: "Tester" }, at: 100000 }])),
    results: Object.fromEntries(people.map((id) => [id, Object.fromEntries(tasks.map((task) => [task, mark(said[id]?.[task])]))])),
    judging: refused ? { refused } : told === undefined ? undefined : { of: { tale: told } } };
  const scores = people.map((participant) => ({ participant, solved: 0, asked: 0, waiting: 2, state: "wait", seconds: null }));
  data.scores = { all: { total: 0, fresh: 0, need: 0, scored: [], scores: [], pairs: [] }, tale: { total: 2, fresh: 0, need: 2, scored: tasks, scores, pairs: [] } };
  const page = { data, admin, user: "Tester", engines: [], mode: "all", open: "", task: "", mark: "", answers: { refused: () => "", kept: () => false, shut: () => "", open: () => undefined, html: ({ text }) => `<i>${text}</i>` } };
  page.rows = new NominationRows(page);
  return page;
};
const judges = (...of) => page(...of).rows.judges;
const DEALS = { waiting: { answers: 4, spoiled: 2 } };
const seat = (name, scored, more = {}) => ({ name, model: `${name} 5`, scored, done: scored === 6, ...more });
const round = (more = {}) => ({ state: "on", kind: "waiting", done: 1, until: 1766786400, of: 6, judges: [seat("Ada", 6), seat("Ben", 2)], ...more });
const line = (agent, score, more = {}) => ({ agent, model: `${agent} 5`, score, counts: true, round: 1, ...more });
/** What stands in the row and in the panel of the category, and what may be pressed there. */
const seen = (one) => [one.line("tale"), strip(one.panel("tale")), presses(one.panel("tale")), presses(one.summary())];
const names = (told, more) => { const made = page(undefined, more); for (const id of more?.removed ?? []) made.data.tasks[id].removed = true; const editor = { page: made, rows: made.rows, words: made.rows.words, id: "tale", button: (...args) => made.rows.button(...args),
  show: (title, body) => { editor.title = title; editor.body = body; } }; const part = new NominationVerdicts(editor); part.told = { broken: [], ...told }; part.draw(); return editor; };
const jury = (texts, copied = []) => { const made = page(undefined); const foot = { querySelector: () => ({ focus() {} }), scrollIntoView() {} };
  const part = new NominationJury({ page: made, words: made.rows.words, id: "tale", action: "judge", button: (...args) => made.rows.button(...args), box: { querySelector: () => foot } });
  part.texts = texts; copied.forEach((at) => part.copied.add(at)); return { part, foot }; };
/** What stands in the window that chooses the judges of a round of `action`, where every kind of round would deal `deal`. */
const chooser = (action, deal) => { const made = page({ opened: true, deals: { waiting: deal, again: deal, more: deal } }); let body = "";
  const field = { value: "", addEventListener() {} }, box = { contains: () => false, querySelector: () => ({}), querySelectorAll: () => [] };
  new NominationJury({ page: made, words: made.rows.words, id: "tale", action, button: (...args) => made.rows.button(...args), box, field: () => field, show: (title, html) => { body = html; } }).show();
  return strip(body); };
/** What the window of the texts says of the keys, where the page had offered 6 answers and the controller has dealt `of`. */
const dealt = async (of) => { const made = page({ deals: DEALS }); let body = ""; Object.assign(made, { load: async () => {} }); made.answers.password = { ready: async () => true, open: (give) => give("made up") };
  const part = new NominationJury({ page: made, words: made.rows.words, id: "tale", action: "judge", button: (...args) => made.rows.button(...args), field: () => ({ value: "", addEventListener() {} }),
    box: { contains: () => false, querySelector: () => ({ focus() {} }), querySelectorAll: () => [] }, show: (title, html) => { body = html; }, post: async () => ({ ok: true, of, texts: [{ name: "Ada", text: "a" }] }) });
  part.show(); part.seats.set("Ada", 1); await part.deal(); return strip(body).match(/The key .*? answers?\./)[0]; };
/** The window right after «Make the texts» where the caravan gives `texts`: whether it takes a press, and what was done by then, while the page behind it still reads itself and once that is
 *  over (`revision`, none where the caravan did not answer). `shut`: the window was shut by then. */
const meanwhile = async (texts, revision, shut) => { const made = page({ deals: DEALS }), did = []; let read;
  made.load = () => new Promise((done) => { did.push("reads"); read = done; }); made.answers.password = { ready: async () => true, open: (give) => give("made up") };
  const box = { contains: () => false, querySelector: () => ({ focus() {} }), querySelectorAll: () => [] };
  const editor = Object.assign(Object.create(NominationWindow.prototype), { page: made, id: "tale", action: "judge", box, field: () => ({ value: "", addEventListener() {} }),
    post: async () => ({ ok: true, of: 4, texts }), show: () => { did.push("texts"); }, turn: (action) => { did.push(action); } });
  const part = editor.part = new NominationJury(editor); part.show(); did.length = 0;
  const deal = editor.attempt(() => part.press("deal")), told = () => [editor.busy ? "busy" : "free", ...did.toSorted()];
  for (let turn = 0; turn < 50; turn++) await null; const before = told(); if (shut) editor.part = null; read(revision); await deal; return [before, told()]; };
/** The page in the middle of a round over the task `t1`, with the texts it keeps: both of amber's and none of birch's. `marks` are put meanwhile: {participant: {task: mark}}. */
const amid = (marks = {}) => { const made = page({ waiting: 2, round: round() }), { data } = made;
  Object.assign(data.answers, { kept: { amber: ["t1", "t2"] }, texts: 2 }); data.judging.closed = ["t1"];
  for (const [person, own] of Object.entries(marks)) for (const [task, mark] of Object.entries(own)) data.results[person][task] = { mark, seconds: 3 };
  made.answers = Object.assign(Object.create(NominationAnswers.prototype), { page: made, opened: new Map(), password: { memory: { password: "made up" } } });
  return made; };
/** When the page reads itself again, and what it does then: `[in ms, what it did]`, nothing where it does not. `then` is what has changed by that time, `check` what the
 *  controller says of the check of the models. */
const later = (state, { loading = false, then = () => {}, check } = {}) => {
  const did = [], timers = [], usual = globalThis.setTimeout;
  const one = Object.assign(Object.create(NominationsPage.prototype), { data: { sources: { hub: { loading } }, check }, unidentified: { wait: () => 0 }, doc: { hidden: false, querySelector: () => null },
    rows: judges(state && { round: round({ state }) }).page.rows, load: (itself) => { did.push(["reads", itself]); } });
  globalThis.setTimeout = (run, ms) => { timers.push([run, ms]); return timers.length; };
  try { one.later(); then(one); const [run, ms] = timers[0] ?? []; run?.(); return ms === undefined ? [] : [ms, ...did, timers.length - 1]; } finally { globalThis.setTimeout = usual; }
};
/** The page with a check of the models on it as well (#778), `check` being what the controller says of it. */
const checking = (check, ...of) => { const made = page(...of); made.data.check = { state: "idle", enabled: false, offers: {}, answersReady: true, number: 1, ...check };
  made.rows = new NominationRows(made); return made; };
/** The window of «Finish without the rest» or «Revoke the keys». The page reads each of `rounds` in turn, the last one ever after; the caravan answers each request with the next of `said`: it
 *  takes it at null, and refuses by a key. `times` the red button of the question is pressed. Told are the questions, what was sent, the words of a refusal, under the question or over
 *  the page where no question stands, and whether one does. */
const ending = async (action, rounds, said = [], times = 0) => { const made = page({ round: rounds[0] }), asked = [], sent = [], area = { textContent: "", scrollIntoView() {} }; let read = 0;
  made.load = async () => { read = Math.min(read + 1, rounds.length - 1); if (!rounds[read]) return; made.data.judging.of.tale = { round: rounds[read] }; made.rows = new NominationRows(made); return 1; };
  const box = { open: false, showModal() { this.open = true; }, close() { this.open = false; }, querySelector: () => area, set innerHTML(html) { asked.push(strip(html)); area.textContent = ""; } };
  const window = Object.assign(Object.create(NominationWindow.prototype), { page: made, box, post: async (op, body) => { sent.push([op, body.nomination, body.done, body.until]);
    const key = said.shift(); if (key) throw Object.assign(new Error(key), { status: 409, data: { error: key, key } }); } });
  const toast = globalThis.__fields.toast = { textContent: "", classList: { add() {}, remove() {} } };
  await window.open(action, "tale"); while (times--) await window.attempt(() => window.press(action, "tale")); return [asked, sent, box.open ? area.textContent : toast.textContent, box.open]; };
/** What the window says of a refusal: the words, `data` being the answer the refusal came with. */
const refusal = async (data, action = "judge") => { const made = page({}), area = { scrollIntoView() {} }; made.data.changes = [{ by: { user: "Tester" }, at: 100000 }];
  made.data.nominations.logic = { id: "logic", order: 2 };
  const window = Object.assign(Object.create(NominationWindow.prototype), { page: made, action, edit: {}, box: { open: true, querySelector: () => area } });
  await window.attempt(() => { throw Object.assign(new Error(data.error), { status: 409, data }); }); return area.textContent; };
"""

#: What the page says of a round that is not there to be ended.
OVER, BEGUN = "No judging is under way here: it is over, or its keys were revoked.", "New judging has begun here meanwhile. Nothing was changed."
#: What the window says before everything is judged anew, and why some answers lose their scores by it.
ANEW, GONE = "The names close again. The old scores are replaced once the new judges are done.", "the text is gone, or the participant is hidden."

PINS = [
    ("nothing", "", "[seen(judges({})), seen(judges(undefined))]", '[["", "", [], []], ["", "", [], []]]',
     "a category nobody judges says nothing, and so does a page the controller tells nothing of judges"),
    ("waits", "", "seen(judges({ waiting: 4, deals: DEALS }))",
     '["4 answers are waiting for judges", "4 answers are waiting for judges. Nobody learns whose answer it is until all judges are done. Choose judges…", ["judge"], ["judge"]]',
     "answers that wait: how many, why nobody sees whose they are, and the one press"),
    ("waits_viewer", "", "seen(judges({ waiting: 4 }, { admin: false }))",
     '["4 answers are waiting for judges", "4 answers are waiting for judges. Nobody learns whose answer it is until all judges are done.", [], []]',
     "a viewer reads the same and has nothing to press"),
    ("lost", "", "seen(judges({ lost: 1 }))", '["", "1 answer has no text. Judges cannot get them: the model has to be asked again.", [], []]',
     "an answer whose text is gone goes to no judge: the page says what to do, and offers no press that would deal nothing"),
    ("on", "", "seen(judges({ waiting: 4, deals: DEALS, round: round() }))",
     '["Judges at work, 1 of 2 done", "Judges at work, 1 of 2 done. Names and scores stay closed until all of them are done. Ada Ada 5 6 of 6 Ben Ben 5 2 of 6 The keys expire: Dec 26, 10:00 PM. Finish without the rest Revoke the keys", ["finish", "revoke"], []]',
     "judges at work: how far each is, when the keys go out, and no press that opens a name"),
    ("nobody_done", "", "presses(judges({ round: round({ done: 0, judges: [seat('Ada', 0), seat('Ben', 2)] }) }).panel('tale'))", '["revoke"]',
     "until one judge is done there is nothing to finish with"),
    ("unsaid", "", "strip(judges({ round: round({ judges: [{ name: 'Ada', scored: 0, done: false }, seat('Ben', 1, { model: null }), seat('Tester', 0, { own: true, model: undefined })] }) }).panel('tale')).match(/Ada.*of 6 The/)[0]",
     '"Ada 0 of 6 Ben model not named 1 of 6 Myself 0 of 6 The"',
     "an agent that has not begun names no model yet, one that said it does not know its model is written so, and the owner is «Myself»"),
    ("own_turn", """const own = (more) => presses(judges({ round: round({ judges: [seat("Ada", 6), seat("Tester", 1, { own: true, ...more })] }) }).panel("tale"));""",
     "[own({}), own({ scored: 6, done: true }), own({ name: 'Another admin' })]", '[["seat", "finish", "revoke"], ["finish", "revoke"], ["finish", "revoke"]]',
     "«My turn…» is there for the administrator whose seat it is, until the last score"),
    ("on_viewer", "", "seen(judges({ waiting: 4, round: { state: 'on', kind: 'waiting', judges: 3, done: 1 } }, { admin: false }))",
     '["Judges at work, 1 of 3 done", "Judges at work, 1 of 3 done. Names and scores stay closed until all of them are done.", [], []]',
     "a viewer is told how many judges are done, and not who they are"),
    ("ended", "", "seen(judges({ waiting: 4, round: round({ state: 'ended', done: 1, judges: [seat('Ada', 6), seat('Ben', 0, { out: true })] }) }))",
     '["The judges are done", "The judges are done. Names and scores are still closed. Ada Ada 5 6 of 6 Ben Ben 5 not finished Open the names…", ["names"], ["names"]]',
     "the round is over: who did not come to the end, and the press that opens the names"),
    ("ended_viewer", "", "seen(judges({ waiting: 4, round: { state: 'ended', kind: 'waiting', judges: 2, done: 2 } }, { admin: false }))",
     '["The judges are done", "The judges are done. Names and scores are still closed.", [], []]', "a viewer reads that the judges are done, and opens nothing"),
    ("other_admin", "", "[judges({}).name({ own: true, name: 'Tester' }), judges({}).name({ own: true, name: 'Another admin' }), judges({}).name({ agent: 'Tester' })]",
     '["Myself", "Another admin", "Tester"]', "«Myself» is the reader's own seat alone: another administrator is named, and so is an agent of the reader's name"),
    ("void", "", "seen(judges({ waiting: 4, deals: DEALS, round: round({ state: 'void', done: 0 }) }))",
     '["4 answers are waiting for judges", "The keys are over, and no judge was done. 4 answers are waiting for judges. Nobody learns whose answer it is until all judges are done. Choose judges…", ["judge"], ["judge"]]',
     "nobody was done: it is said, and judges may be chosen again"),
    ("anew", """const one = (kind) => judges({ opened: true, deals: { again: DEALS.waiting, more: DEALS.waiting }, round: round({ kind }) });""",
     "[one('again').opened('tale'), one('more').opened('tale'), strip(one('again').panel('tale')).split('. ')[1], strip(one('more').panel('tale')).split('. ')[1], presses(one('again').menu('tale'))]",
     '[false, true, "Names and scores stay closed until all of them are done", "The scores of the new judges stay closed until all of them are done", []]',
     "judges who score everything anew close the names again, one judge more leaves them open, and a third round is not offered meanwhile"),
    ("menu", """const deals = { again: DEALS.waiting, more: DEALS.waiting }; const one = (told, more) => judges(told, more);""",
     "[presses(one({ opened: true, deals }).menu('tale')), presses(one({ opened: true, deals }).reasons('tale')), presses(one({ opened: true }, { admin: false }).reasons('tale')), presses(one({ deals: DEALS }).menu('tale')), presses(one({ deals: DEALS }).reasons('tale'))]",
     '[["addjudge", "rejudge"], ["names"], [], [], []]',
     "once the names are open: one judge more, everything anew, and the reasons, which a viewer is not offered"),
    ("lost_password", "", "[judges({}).lost(), judges({ waiting: 4 }).lost(), judges({ waiting: 4, round: round() }).lost(), judges({ waiting: 4, opened: true, round: round({ kind: 'again' }) }).lost(), judges({ round: round({ state: 'void' }) }).lost()].map((one) => one.length)",
     "[0, 1, 2, 1, 0]", "whoever forgets the password reads what else goes: the judges' work while there is a round, and the answers nobody has scored, but not those judged anew"),
    ("refused", """const one = judges(undefined, { refused: { error: "no", key: "answersUnread", params: { file: "rounds.json", why: "it ends early" } } });""",
     "[strip(one.summary()).includes('rounds.json: it ends early'), one.line('tale'), one.panel('tale')]", '[true, "", ""]',
     "a file of the rounds that does not read is said over the rows, with its name and the reason"),
    ("refused_once", """const one = judges(undefined, { refused: { error: "no", key: "answersUnread", params: { file: "answers.json", why: "it ends early" } } }); one.page.answers.refused = () => "said";""",
     "one.summary()", '""', "a file of the answers that does not read is said by the answers, and not a second time by the judges"),
    ("under", """const one = judges({ opened: true }, { said: {
          amber: { t1: [line("Ada", 9), line("Ben", 5), line("Cyd", 1, { counts: false })], t2: [line("Ada", 8), line("Ben", 8)] },
          birch: { t1: [line("Ada", 7), line("Tester", 6, { own: true, model: null })] } } });
        const row = { id: "tale", scored: ["t1", "t2"] };""",
     "[strip(one.under(row, 'amber')), strip(one.under(row, 'birch')), one.under({ ...row, id: 'all' }, 'amber'), strip(one.scores(one.page.data.results.amber.t1))]",
     '["Ada Ada 5 8.5 Ben Ben 5 6.5 judges disagree", "Ada Ada 5 7 Myself 6", "", "Ada Ada 5 9 Ben Ben 5 5 Cyd Cyd 5 1 not counted judges disagree"]',
     "under a participant stands each judge's mean over its answers, of those who count; under one answer every judge, and who does not count is marked"),
    ("verdict", """const one = judges({ opened: true }, { said: { amber: { t1: [line("Ada", 9), line("Ben", 8), line("Cyd", 9)] }, birch: { t1: [line("Ada", 6)] } } }), { results } = one.page.data;""",
     "[one.verdict(results.amber.t1), one.verdict(results.birch.t1), one.verdict(results.birch.t2), one.verdict({ mark: 'yes' }), one.verdict(undefined)]",
     '["passed, mean 8.7 of 10", "not passed, mean 6 of 10", "waiting for judges", "correct", "not asked"]',
     "what an answer came to: by the judges' mean where they scored it, by its mark everywhere else"),
    ("verdicts", """const said = (...lines) => lines.map((one) => ({ ...one, why: "Because." }));
        const marks = { amber: { t1: [line("Ada", 5), line("Ben", 9)] }, birch: { t1: [line("Ada", 9), line("Ben", 8)] } };
        const told = { tasks: { t1: { answers: { amber: { answer: { text: "one" }, said: said(...marks.amber.t1) }, birch: { answer: { text: "two" }, said: said(...marks.birch.t1) }, gone: { answer: null, said: said(line("Ada", 1)) } },
          spoiled: [{ mean: 2.5, mark: "no", apart: false, answer: { text: "bad" }, said: said(line("Ada", 3), line("Ben", 2)) }] } }, broken: ["Cyd"] };
        const window = names(told, { said: marks });""",
     "[window.title, [...window.body.matchAll(/nm-end\">([^<]*)</g)].map((one) => one[1]), strip(window.body).startsWith('The mean of 2 judges, from 0 to 10. An answer passes with 7 or more. Scores that do not read: Cyd.'), window.body.includes('Because.')]",
     '["Tales: the names are open", ["8.5", "7", "2.5"], true, false]',
     "the names: the best first, the spoiled answers apart, whose scores do not read, a participant the page does not know left out, and no reason before a press"),
    ("names_order", """const order = (...rows) => { const each = (value) => Object.fromEntries(rows.map((row) => [row[0], value(...row)]));
        const page = { data: { participants: each(() => ({})), results: each((_, mean, seconds) => ({ t1: { mark: "yes", mean, seconds } })) } };
        const part = Object.assign(Object.create(NominationVerdicts.prototype), { page, editor: { words: { person: () => "" } }, told: { tasks: { t1: { answers: each(() => ({ said: [] })) } } } });
        return part.answers("t1").map((row) => row.key.slice(3)); };""",
     "[order(['slow', 8, 19], ['fast', 8, 8]), order(['tenth', 8.7, 5], ['third', 26 / 3, 2]), order(['untimed', 8, null], ['slow', 8, 19]), order(['waits', undefined, 1], ['zero', 0, 2], ['untimed', 0, null])]",
     '[["fast", "slow"], ["third", "tenth"], ["slow", "untimed"], ["zero", "untimed", "waits"]]',
     "the answers stand as the rows over them do: by the mean as it is read, those that read alike by their time, one without a time after them, and one without a mean last"),
    ("spoiled_names", """const spoiled = [{ text: "one", what: "Two <b>words</b> of another tale" }, { text: "two" }, null].map((answer) => ({ mean: 2, mark: "no", apart: false, answer, said: [line("Ada", 2)] }));
        const window = names({ tasks: { t1: { answers: { amber: { answer: { text: "one" }, said: [line("Ada", 9)] } }, spoiled } } }, { said: { amber: { t1: [line("Ada", 9)] } } });""",
     "[...window.body.split('Check of the judges')[1].matchAll(/<\\/span><span>(<b.*?<\\/b>)<\\/span>/g)].map((one) => one[1])",
     '["<b dir=\\"auto\\">Two &lt;b&gt;words&lt;/b&gt; of another tale</b>", "<b>Spoiled answer 2</b>", "<b>Spoiled answer 3</b>"]',
     "an answer spoiled on purpose has the name of what was done to it, as the agent said it; one nobody said it of, and one whose text is gone, have a number"),
    ("one_judge", """const marks = { amber: { t1: [line("Ada", 9)] } };
        const window = names({ tasks: { t1: { answers: { amber: { answer: { text: "one" }, said: marks.amber.t1 } }, spoiled: [] } } }, { said: marks });""",
     "[strip(window.body).startsWith('Judge: Ada Ada 5 . An answer passes with 7 or more.'), window.body.includes('Check of the judges')]", "[true, false]",
     "one judge is named, and with no spoiled answer nothing is said of a check"),
    ("names_anew", """const spoiled = [{ mean: 2, mark: "no", apart: false, answer: { text: "bad" }, said: [line("Ada", 2)] }];
        const window = names({ tasks: { t1: { answers: {}, spoiled } } });""",
     "[window.title, strip(window.body)]", '["Tales: the names are open", "The models have answered again. The new answers are waiting for judges. Done"]',
     "no score has come to an answer, for the models have answered again: that is said, and no mean of nobody"),
    ("dealt", "", "[await dealt(6), await dealt(8), await dealt(1)]",
     json.dumps([f"The key in the text opens only {n}." for n in ("6 answers", "8 answers", "1 answer")]),
     "the texts name so many answers as were dealt: more of them may have come since the window was opened"),
    ("behind", "const text = [{ name: 'Ada', text: 'a' }];", "[await meanwhile(text, 2), await meanwhile(text), await meanwhile([], 2), await meanwhile([], 2, true)]",
     '[[["free", "reads", "texts"], ["free", "reads", "texts"]], [["free", "reads", "texts"], ["free", "reads", "texts"]], [["busy", "reads"], ["free", "reads", "seat"]], [["busy", "reads"], ["free", "reads"]]]',
     "a window with the texts takes a press while the page behind it reads itself, and stands whatever comes of that: only the owner's own seat waits for the page, and it comes into no window that is shut"),
    ("closed_mark", """const made = amid({ amber: { t1: "timeout", t2: "timeout" }, birch: { t1: "no", t2: "no" } }), one = (person, task) => { made.mark = `${person}/${task}`;
          const said = made.rows.mark({ scored: ["t1", "t2"] }, made.data.participants[person]); return [strip(said).split(" · ").slice(1).join(" · "), presses(said)]; };""",
     "[one('amber', 't1'), one('birch', 't1'), one('amber', 't2'), one('birch', 't2')]",
     '[["timed out · 3 s × Locked until the judges are done", ["dismiss"]], ["incorrect · 3 s × Locked until the judges are done", ["dismiss"]], ["timed out · 3 s × Show the answer…", ["dismiss", "answer"]], ["incorrect · 3 s ×", ["dismiss"]]]',
     "under a mark of a task of the round stand words in place of the button, whoever it is of and whether a text is kept; another task has its button"),
    ("closed_waiting", """const made = amid(); made.mark = "amber/t1"; const said = made.rows.mark({ scored: ["t1"] }, made.data.participants.amber);""",
     "[strip(said), presses(said)]", '["Tell of t1. · Locked until the judges are done ×", ["dismiss"]]', "an answer that waits says it once"),
    ("closed_task", """const made = amid({ amber: { t1: "timeout", t2: "timeout" } }), { tasks, participants } = made.data;
        const list = (task, who) => { const said = made.rows.unsolved(tasks[task], who.map((id) => participants[id])); return [strip(said), presses(said)]; };""",
     "[list('t1', ['amber']), list('t2', ['amber']), list('t1', [])]",
     '[["Did not solve it amber · timed out Locked until the judges are done", []], ["Did not solve it amber · timed out Show the answers…", ["answers"]], ["", []]]',
     "under a task of the round the one button that opens them all gives way to the same words, and nothing is said where everybody solved it"),
    ("closed_open", """const made = amid({ amber: { t1: "timeout", t2: "timeout" } }), { answers, data } = made; delete data.judging.closed; answers.read(data);
        for (const task of ["t1", "t2"]) answers.opened.set(`amber/${task}`, { text: `Told of ${task}.` }); answers.read(data); const before = [...answers.opened.keys()]; data.judging.closed = ["t1"]; answers.read(data);""",
     "[before, [...answers.opened.keys()]]", '[["amber/t1", "amber/t2"], ["amber/t2"]]', "a text that was open goes when a round closes its task, and no other"),
    ("labels", """const { part } = jury([{ name: "Ada", text: "a" }, { name: "Ben", text: "b" }, { name: "Ada", text: "c" }]);""", "part.texts.map((_, at) => part.label(at))", '["Ada · 1", "Ben", "Ada · 2"]',
     "one agent on two models has two texts, and they are told apart"),
    ("holds", """const none = jury([]), all = jury([{ name: "Ada", text: "a" }], [0]), one = jury([{ name: "Ada", text: "a" }, { name: "Ben", text: "b" }], [0]);""",
     "[none.part.holds, all.part.holds, one.part.holds, (one.part.ask(), strip(one.foot.innerHTML)), one.part.holds, (one.part.left = true, one.part.holds)]",
     '[false, false, true, "Texts not copied: Ben. The page will not show them a second time. Go back Close anyway", true, false]',
     "a window holds the texts nobody copied: it asks before it goes, as often as it has to, and lets go where the person said so"),
    ("another", """const own = async (user) => { globalThis.__fetchReply["/api/auth/me"] = { user };
        const { part } = jury([{ name: "Ada", text: "a" }]), editor = Object.assign(Object.create(NominationWindow.prototype), { part }), went = [];
        const one = Object.assign(Object.create(NominationsPage.prototype), { user: "Tester", editor, doc: { defaultView: { location: { reload: () => went.push(editor.holds) } } } });
        return [await one.own(), went, editor.holds]; };""",
     "[await own('Tester'), await own('Another')]", "[[true, [], true], [false, [false], false]]",
     "a window that asks before it goes keeps the page of its own account, and not of another one"),
    ("stripped", """const deal = { answers: 4, spoiled: 2 }, note = (action, stripped) => chooser(action, { ...deal, stripped }).split("once more. ")[1].replace(" Cancel", "");""",
     "[note('rejudge', 3), note('rejudge', 1), note('rejudge'), note('addjudge', 3)]",
     json.dumps([f"{ANEW} 3 more answers lose their scores: {GONE}", f"{ANEW} 1 more answer loses its scores: {GONE}", ANEW, "The names stay open. The mean is counted anew once the new judges are done."]),
     "judging everything anew takes scores nobody gives again: their number is said before the press, and nothing where there is none"),
    ("working", "", "['on', 'ended', 'void', null].map((state) => judges(state ? { round: round({ state }) } : { waiting: 4 }).working)", "[true, false, false, false]",
     "judges are at work in a round that is not over"),
    ("later", """const shut = (one) => { one.doc.querySelector = () => ({}); }, away = (one) => { one.doc.hidden = true; };""",
     "[later('on'), later('ended'), later(null), later(null, { loading: true }), later('on', { then: away }), later('on', { then: shut }), later('on', { loading: true, then: shut })]",
     '[[15000, ["reads", true], 0], [], [], [2500, ["reads", true], 0], [15000, 1], [15000, 1], [2500, ["reads", true], 0]]',
     "the page reads itself every 15 s while judges are at work, not behind a window and not out of sight; an outer source is waited for as before"),
    ("paces", """const run = { state: "running" }, night = { state: "scheduled" }, on = { state: "done", enabled: true }, off = { state: "done", enabled: false }, shut = (one) => { one.doc.querySelector = () => ({}); };""",
     "[later(null, { check: run }), later(null, { check: { state: 'stopping' }, then: shut }), later(null, { check: night }), later(null, { check: on }), later(null, { check: on, then: shut }), later(null, { check: off }), later('on', { check: run }), later('on', { check: on })]",
     '[[2500, ["reads", true], 0], [2500, ["reads", true], 0], [30000, ["reads", true], 0], [30000, ["reads", true], 0], [30000, 1], [], [2500, ["reads", true], 0], [15000, ["reads", true], 0]]',
     "one timer for a check of the models and for the judges: the soonest of the two sets the pace, and a slow reading waits behind a window"),
    ("away", """const reads = async (hidden) => { let paces = 0; globalThis.__fetchReply["/api/nominations"] = { revision: 4, sources: {}, check: { state: "running" } };
        const one = Object.assign(Object.create(NominationsPage.prototype), { serial: 0, doc: { hidden }, unidentified: { read() {} }, answers: { read() {} }, paint() {}, later() { paces++; } }); return [await one.load(), paces]; };""",
     "[await reads(false), await reads(true)]", "[[4, 1], [4, 0]]", "a tab nobody looks at sets no timer, whatever is at work"),
    ("not_solved", """const made = page({ waiting: 2 }), { t1 } = made.data.tasks; made.task = "t1"; made.data.results.birch.t1 = { mark: "format", seconds: 2 }; Object.assign(t1, { asked: 1, solved: 0, waiting: 1 });""",
     "[strip(made.rows.task(t1, 0)), [...made.rows.strip({ scored: ['t1'], total: 1 }, { participant: 'amber', solved: 0 }, true).matchAll(/nm-tick nm-(\\w+)/g)].map((one) => one[1])]",
     '["1 Tell of t1. 0 of 1 solved it · waiting for judges Tell of t1. What is worth a 10 · It is whole. Did not solve it birch · wrong answer format Tester · 1/2/1970 Remove", ["pending"]]',
     "an answer that waits for judges is not among those who did not solve the task, and one in a wrong form is"),
    ("two_checks", """const { rows } = checking({}), window = Object.assign(Object.create(NominationWindow.prototype), { page: { rows } });""",
     "[strip(rows.check.start()), strip(window.checks())]", '["Check…", "How an answer is checked By the correct answer By judges"]',
     "the button that checks the models and the question how an answer is checked have words of their own"),
    ("never_asked", """const { rows, data } = checking({ offers: { amber: { cell: "a", seconds: 1 }, birch: { cell: "b", seconds: 1 } } });
        data.scores.all.scores = [{ participant: "amber", asked: 0, waiting: 2, state: "wait" }, { participant: "birch", asked: 0, waiting: 0, state: "none" }];
        rows.check.show({ show() {}, box: { querySelectorAll: () => [], querySelector: () => ({}) } }, {});""",
     "rows.check.picks.new", '["birch"]', "a participant whose answers wait for judges was asked: the check of the models does not offer it among those nobody asked"),
    ("people", """const { data, rows } = page(undefined), people = new NominationPeople({ page: { data }, rows, words: rows.words, button: (...args) => rows.button(...args) });
        data.participants.cedar = { ...data.participants.birch, id: "cedar" };
        data.scores.all.scores = [{ participant: "amber", solved: 0, asked: 0, waiting: 2 }, { participant: "birch", solved: 0, asked: 0, waiting: 0 }, { participant: "cedar", solved: 1, asked: 2, waiting: 1 }];""",
     "Object.values(data.participants).map((person) => people.line(person, '', null).match(/<small>([^<]*)<\\/small><\\/div>$/)[1])",
     '["waiting for judges", "Not tested yet", "1 of 2"]', "in the window of the participants too: one whose every answer waits for judges was asked"),
    ("overall", """const row = (...states) => { const made = page(undefined); made.data.scores.all.total = 2;
        made.data.scores.all.scores = states.map((state, at) => ({ participant: ["amber", "birch"][at], solved: Number(state === "yes"), asked: Number(state === "yes"), waiting: Number(state === "wait"), state }));
        return made.rows.row(made.rows.list.row("all")).match(/nom-passed">([^<]*)</)[1]; };""",
     "[row('none', 'none'), row('wait', 'none'), row('yes', 'wait')]", '["Not tested yet", "waiting for judges", "1 of 1 passed"]',
     "the row of all the categories says that the answers wait, and not that nobody was tested"),
    ("removed_task", """const lines = [line("Ada", 7)], told = { answers: { amber: { said: lines } }, spoiled: [{ mean: 3, said: lines }] };
        const heads = (tasks, removed) => { const said = Object.fromEntries(tasks.map((task) => [task, lines]));
          const { body } = names({ tasks: Object.fromEntries(tasks.map((task) => [task, told])) }, { removed, said: { amber: said } }); return [...body.matchAll(/<h4[^>]*>([^<]*)/g)].map(([, head]) => head); };""",
     "[heads(['t1']), heads(['t1'], ['t1']), heads(['t1', 't2'], ['t2']), heads(['t1', 't2'])]",
     json.dumps([[], ["Task removed"] * 2, ["Tell of t1.", "Tell of t2. · Task removed"] * 2, ["Tell of t1.", "Tell of t2."] * 2], ensure_ascii=False),
     "a task that was taken off since says so over its answers and over the spoiled ones, alone or among others: its scores count no more"),
    ("finish_asks", """const two = round({ judges: [seat("Ada", 6), seat("Ben", 2), { name: "Cyd", scored: 0, done: false }, seat("Tester", 1, { own: true, model: undefined }), seat("Dot", 3, { out: true })] });""",
     "[await ending('finish', [round()]), (await ending('finish', [two]))[0]]",
     json.dumps([[["Finish without the rest? × This judge is not done yet, and its scores will be lost. Ben Ben 5 2 scores Finish without the rest Cancel"], [], "", True],
                 ["Finish without the rest? × These judges are not done yet, and their scores will be lost. Ben Ben 5 2 scores Cyd 0 scores Myself 1 score Finish without the rest Cancel"]]),
     "the round ends by a question: who is not done, and how many scores of each go with it; one that is out already is not among them"),
    ("finish_sends", "", "[await ending('finish', [round()], [null], 1), await ending('revoke', [round()], [null], 1)]",
     json.dumps([[["Finish without the rest? × This judge is not done yet, and its scores will be lost. Ben Ben 5 2 scores Finish without the rest Cancel"], [["judges/finish", "tale", 1, 1766786400]], "", False],
                 [["Revoke the keys? × 1 judge is done already. Those scores will be lost, and the answers will wait for judges again. Revoke the keys Cancel"], [["judges/revoke", "tale", 1, 1766786400]], "", False]]),
     "what is sent says how many judges the question spoke of"),
    ("finish_since", """const three = (ben, cyd) => round({ done: 1 + Number(ben === 6), judges: [seat("Ada", 6), seat("Ben", ben), seat("Cyd", cyd)] });""",
     "await ending('finish', [three(5, 1), three(5, 1), three(6, 2)], ['judgesSince', null], 1)",
     json.dumps([["Finish without the rest? × These judges are not done yet, and their scores will be lost. Ben Ben 5 5 scores Cyd Cyd 5 1 score Finish without the rest Cancel",
                  "Finish without the rest? × This judge is not done yet, and its scores will be lost. Cyd Cyd 5 2 scores Finish without the rest Cancel"], [["judges/finish", "tale", 1, 1766786400]],
                 "One more judge was done meanwhile. Nothing was changed, and the scores are safe.", True]),
     "a judge that was done under the open window: nothing is done, and the question stands anew with who is left"),
    ("finish_since_again", """const three = (ben, cyd) => round({ done: 1 + Number(ben === 6), judges: [seat("Ada", 6), seat("Ben", ben), seat("Cyd", cyd)] });""",
     "(await ending('finish', [three(5, 1), three(5, 1), three(6, 2)], ['judgesSince', null], 2)).slice(1)", '[[["judges/finish", "tale", 1, 1766786400], ["judges/finish", "tale", 2, 1766786400]], "", false]',
     "and a second word goes with the new number"),
    ("finish_over", """const over = round({ state: "ended" }), done = round({ state: "ended", done: 2, judges: [seat("Ada", 6), seat("Ben", 6)] }), none = { state: "void" };
        const said = async (action, rounds, ...more) => { const [asked, sent, ...rest] = await ending(action, rounds, ...more); return [asked.length, sent.length, ...rest]; };""",
     "[await said('finish', [round(), round(), over], [], 1), await said('revoke', [round(), round(), over], [], 1), await said('revoke', [round(), round(), none], [], 1),"
     " await said('finish', [round(), round(), round(), over], ['judgesSeat'], 1), await said('finish', [round(), over]), await said('revoke', [round(), done])]",
     json.dumps([[1, 0, OVER, False]] * 3 + [[1, 1, OVER, False]] + [[0, 0, OVER, False]] * 2),
     "the keys are over under the open question, or in the very moment of the press, or were as the button was pressed: the page says so at once, no question stands, and no score goes"),
    ("finish_anew", """const anew = round({ until: 1766872800, done: 1, judges: [seat("Dot", 1), seat("Eve", 6)] });""",
     "[await ending('finish', [round(), round(), anew], [], 1), await ending('revoke', [round(), round(), anew], [], 1), await ending('revoke', [round(), round(), round(), anew], ['judgesAnew'], 1),"
     " await ending('finish', [round(), anew]), await ending('revoke', [round(), anew])].map(([asked, sent, ...rest]) => [asked.length, sent, ...rest])",
     json.dumps([[1, [], BEGUN, False]] * 2 + [[1, [["judges/revoke", "tale", 1, 1766786400]], BEGUN, False]] + [[0, [], BEGUN, False]] * 2),
     "another window has given a new round: a question asked about the former one ends nothing of it, and neither does a button of a page that has not read it yet"),
    ("unread", "", "[await ending('finish', [round(), null], [null], 0), await ending('revoke', [round(), null], [null], 0), await ending('revoke', [round({ done: 0 }), null], [null], 0)]",
     json.dumps([[[], [], "", False]] * 3), "where the caravan does not answer the page cannot tell whose scores go: it neither asks nor ends the round"),
    ("unread_agreed", "", "(await ending('revoke', [round(), round(), null], ['no answer'], 1)).slice(1)", '[[["judges/revoke", "tale", 1, 1766786400]], "no answer", false]',
     "and once the owner has agreed it says why the round was not ended"),
    ("finish_viewer", "", "await ending('finish', [round(), { state: 'on', kind: 'waiting', judges: 2, done: 1 }], ['judgesSeat'])",
     json.dumps([[], [["judges/finish", "tale", 1, 1766786400]], "No judging is under way here: it is over, or its keys were revoked.", False]),
     "an account that is a viewer's by now is told a number in the place of the judges: the page leaves the refusal to the caravan and does not break over it"),
    ("finish_words", "const said = {}; for (const lang of ['ru', 'de', 'es', 'zh', 'ar']) { await setLang(lang); said[lang] = (await ending('finish', [round({ judges: [seat('Ada', 6), seat('Ben', 0), seat('Cyd', 1), seat('Dot', 3), seat('Eve', 5)] })]))[0][0]; } await setLang('en');",
     "said", json.dumps({
         "ru": "Закончить без остальных? × Эти судьи ещё не закончили, и их оценки пропадут. Ben Ben 5 0 оценок Cyd Cyd 5 1 оценка Dot Dot 5 3 оценки Eve Eve 5 5 оценок Закончить без остальных Отмена",
         "de": "Ohne die übrigen abschließen? × Diese Juroren sind noch nicht fertig, und ihre Noten gehen verloren. Ben Ben 5 0 Noten Cyd Cyd 5 1 Note Dot Dot 5 3 Noten Eve Eve 5 5 Noten Ohne die übrigen abschließen Abbrechen",
         "es": "¿Terminar sin los demás? × Estos jueces aún no han terminado y sus notas se perderán. Ben Ben 5 0 notas Cyd Cyd 5 1 nota Dot Dot 5 3 notas Eve Eve 5 5 notas Terminar sin los demás Cancelar",
         "zh": "不等其余评审，直接结束？ × 这些评审尚未完成，他们的分数会丢失。 Ben Ben 5 0 个分数 Cyd Cyd 5 1 个分数 Dot Dot 5 3 个分数 Eve Eve 5 5 个分数 不等其余评审，直接结束 取消",
         "ar": "الإنهاء دون الباقين؟ × لم ينتهِ هؤلاء المحكّمون بعد، وستضيع درجاتهم. Ben Ben 5 0 درجة Cyd Cyd 5 درجة واحدة Dot Dot 5 3 درجات Eve Eve 5 5 درجات الإنهاء دون الباقين إلغاء"}, ensure_ascii=False),
     "the question in every language, with the forms of its numbers"),
    ("check_changed", "", "await refusal({ error: 'other', key: 'nomCheckChanged' }, 'check')", '"The model check has changed meanwhile. The page shows its state."',
     "a check that another window has begun or stopped is no change of the categories, and nobody is named as the author of one"),
    ("whose_change", "", "[await refusal({ error: 'old', key: 'nominationStale' }), await refusal({ error: 'old' }), await refusal({ error: 'no', key: 'judgesSeat' })]",
     json.dumps(["Tester · 1/2/1970 just changed the categories. Review your edit and retry.", "old", "No judging is under way here: it is over, or its keys were revoked."]),
     "an old revision names who changed the page, and a refusal of the judges says its own words"),
    ("undo_waits", "", "[await refusal({ error: 'no', key: 'judgesWorking', params: { nomination: 'tale' } }), await refusal({ error: 'no', key: 'judgesDone', params: { nomination: 'logic' } })]",
     json.dumps(["Judges are scoring the category “Tales” now, so this cannot be undone. Revoke their keys, and then it can.",
                 "The judges of the category “Logic” are done, and its names are still closed. While they are closed, this cannot be undone."], ensure_ascii=False),
     "an undo that waits for judges names their category as the page writes it: by its own name, or by the words of a built-in one"),
    ("former", """const { part } = jury([]); part.page.data.results = { amber: { t1: { said: [line("Ada", 5), line("Tester", 6, { own: true })] } }, birch: { t1: { said: [line("Ben", 5)] }, t2: { mark: "pending" } } };""",
     "part.former()", '["Ada", "Ben"]', "the agents that judged before are offered again, a person's own seat is not one of them"),
]

if __name__ == "__main__":
    raise SystemExit(run("nomination judges", "_js_nomination_judges_probe.mjs", PREAMBLE, PINS))
