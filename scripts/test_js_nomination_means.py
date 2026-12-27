#!/usr/bin/env python3
"""#779. The judges' mean in the rows of /benchmarks: under the name of the best one, in the column «Solved» and in «and N more» (nomination-words.js, nomination-list.js,
nomination-rows.js), and by which rule it is rounded (nomination-judges.js).

The controller orders the rows by the mean and tells it rounded; the page rounds what it counts itself by the same rule, and one table holds the two:
contract/judges_mean.json (its other half: rust/crates/admin/tests/contract.rs). The modules are loaded for real, with the words of the page; no browser, no controller. How the rows
look and what a hand does: test_js_nomination_judges_chrome.py.

Run: python3 scripts/test_js_nomination_means.py
"""
import json

from _contract import Contract
from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
const { NominationJudges } = await import("../static/js/nomination-judges.js");
const { NominationPeople } = await import("../static/js/nomination-people.js");
const { NominationRows } = await import("../static/js/nomination-rows.js");
const { setLang } = await import("../static/js/i18n.js");
await setLang("en");
const reset = () => {};
const strip = (html) => html.replace(/<[^>]*>/g, " ").replace(/&#39;/g, "'").replace(/\s+/g, " ").trim();
/** The number of the row, which stands beside the mark of the result, as markup, and its hint, none where it has none. */
const result = (html) => html.match(/<span>(?:<strong[^]*?<\/strong>)? (?:<b>)?([^]*?)(?:<\/b>|<\/span>)/)[1];
const number = (html) => strip(result(html));
const hint = (html) => result(html).match(/title="([^"]*)"/)?.[1].replace(/&#39;/g, "'") ?? null;
/** What the controller says of one participant of a row. Without a mean the field is not there. */
const score = (participant, solved, asked, mean, more = {}) => ({ participant, solved, asked, waiting: 0, stale: false, seconds: 5.5, state: !asked ? "none" : solved ? "yes" : "no", ...(mean === undefined ? {} : { mean }), ...more });
const row = (scores) => ({ total: 1, fresh: 0, need: 1, scored: ["t1"], scores, pairs: [{ plain: "amber", repeated: "birch", common: 1, delta: 0 }] });
/** The page over a category judges check («tale»), one with right answers («count») and the overall row, `scores` being the rows of each. */
const page = (scores, { mode = "all", open = "", check = "judges" } = {}) => {
  const people = ["amber", "birch", "cedar", "dune"], tasks = { t1: { id: "t1", nomination: "tale", text: "Tell of the lamp.", rule: "It is whole.", by: { user: "Tester" }, at: 100000 } };
  const data = { revision: 1, changes: [], sources: {}, builds: {}, models: {}, answers: { lock: "lock", kept: {}, texts: 0 }, results: {}, tasks, judging: {},
    nominations: { all: { id: "all", order: 0 }, tale: { id: "tale", order: 1, name: "Tales", check }, count: { id: "count", order: 2 } },
    participants: Object.fromEntries(people.map((id, at) => [id, { id, name: id, engine: "river", file: `${id}/${id}/Q4`, passes: at === 1 ? 2 : 0 }])),
    scores: { all: row(scores), tale: row(scores), count: row(scores) } };
  const page = { data, admin: true, user: "Tester", engines: [], mode, open, part: "results", task: "", mark: "", answers: { refused: () => "", kept: () => false, shut: () => "", open: () => undefined },
    unidentified: { html: () => "", explains: () => false } };
  page.rows = new NominationRows(page);
  return page;
};
const head = (made, id = "tale") => made.rows.leader(made.rows.list.row(id));
const column = (made, person, id = "tale") => made.rows.score(made.rows.list.row(id), made.data.scores[id].scores.find((one) => one.participant === person));
/** What `run` gives where the page is in language `code`. */
const told = async (code, run) => { await setLang(code); try { return run(); } finally { await setLang("en"); } };
const TRIAL = [score("amber", 1, 1, 8.7), score("birch", 1, 1, 8), score("cedar", 0, 1, 3), score("dune", 0, 1, 1)];
"""

#: Every form a language has for a number of points, by the figures the page writes them in.
POINTS = {
    "en": ["1 point", "3 points", "8 points", "8.7 points", "0 points", "0.5 points"],
    "zh": ["1 分", "3 分", "8 分", "8.7 分", "0 分", "0.5 分"],
    "es": ["1 punto", "3 puntos", "8 puntos", "8,7 puntos", "0 puntos", "0,5 puntos"],
    "de": ["1 Punkt", "3 Punkte", "8 Punkte", "8,7 Punkte", "0 Punkte", "0,5 Punkte"],
    "ru": ["1 балл", "3 балла", "8 баллов", "8,7 балла", "0 баллов", "0,5 балла"],
    "ar": ["1 درجة", "3 درجات", "8 درجات", "8.7 درجة", "0 درجة", "0.5 درجة"],
}
#: What the number says under the mouse: how many tasks are solved, and by what mean.
HINTS = {
    "en": "Tasks solved: 2 of 3. The judges’ mean: 8.7 of 10.",
    "zh": "已解决任务：2/3。评审平均分：8.7（满分 10）。",
    "es": "Tareas resueltas: 2 de 3. Media de los jueces: 8,7 de 10.",
    "de": "Gelöste Aufgaben: 2 von 3. Mittel der Juroren: 8,7 von 10.",
    "ru": "Решено заданий: 2 из 3. Среднее судей: 8,7 из 10.",
    "ar": "المهام المحلولة: 2 من 3. متوسط المحكّمين: 8.7 من 10.",
}

PINS = [
    ("rounded", "", f"{json.dumps([row['mean'] for row in Contract.table('judges_mean')['cases']])}.map(NominationJudges.shown)",
     json.dumps([row["shown"] for row in Contract.table("judges_mean")["cases"]]), "the page rounds a mean as the controller does: contract/judges_mean.json"),
    ("written", "", "[await told('ru', () => [26 / 3, 7, 6.96, 0.04, 10].map(NominationJudges.points)), [26 / 3, 6.96].map(NominationJudges.points)]", '[["8,7", "7", "7", "0", "10"], ["8.7", "7"]]',
     "a mean to one figure after the comma, and whole where what is shown is whole"),
    *((f"points_{code}", "", f"await told({code!r}, () => [1, 3, 8, 8.7, 0, 0.5].map((mean) => number(column(page([score('amber', 1, 1, mean)]), 'amber'))))",
       json.dumps(words, ensure_ascii=False), f"{code}: the number of points in its own forms") for code, words in POINTS.items()),
    *((f"hint_{code}", "const made = page([score('amber', 2, 3, 8.7)]);", f"await told({code!r}, () => [hint(column(made, 'amber')), hint(head(made))])",
       json.dumps([words] * 2, ensure_ascii=False), f"{code}: the hint of that number says both what is solved and the mean, in the column and in the head of the row") for code, words in HINTS.items()),
    ("rows", "const made = page(TRIAL);", "[strip(head(made)), strip(column(made, 'amber')), strip(column(made, 'cedar'))]",
     '["amber 8.7 points", "amber river · Q4 8.7 points passed 5.5 s", "cedar river · Q4 3 points failed 5.5 s"]',
     "where «1 of 1» stood there are points: under the name of the best one and in the column"),
    ("same", """const same = (...scores) => page(scores).rows.list.row("tale").same;""",
     "[same(...TRIAL), same(score('amber', 1, 1, 8), score('birch', 1, 1, 8), score('cedar', 1, 1, 7)), same(score('amber', 2, 3, 8), score('birch', 1, 3, 8)), same(score('amber', 0, 1), score('birch', 0, 1))]",
     "[0, 1, 0, 1]", "«and N more» are those who solved as many by the same mean"),
    ("more", """const tip = (mean) => head(page([score("amber", 1, 1, mean), score("birch", 1, 1, mean)])).match(/nm-more" title="([^"]*)"/)[1];""",
     "[tip(8), tip()]", '["As many tasks and points, more time", "Same score, more time"]', "whom «and N more» counts, under the mouse: in a category judges check the points are the same too"),
    ("others", """const made = page([score("amber", 2, 3)], { check: "answer" }), late = page([score("amber", 0, 1)]);""",
     "[...['count', 'all'].flatMap((id) => [head(made, id), column(made, 'amber', id)]), head(late), column(late, 'amber')].map((html) => [number(html), hint(html)])",
     '[["2 of 3", null], ["2 of 3", null], ["2 of 3", null], ["2 of 3", null], ["0 of 1", null], ["0 of 1", null]]',
     "a category with right answers, the overall row, and a participant no judge has scored say how many are solved"),
    ("compared", """const made = page(TRIAL, { mode: "pairs" }), { rows } = made, people = new NominationPeople({ words: rows.words, rows, page: made, button: (...told) => rows.button(...told) });
const said = (id) => [...rows.pairs(rows.list.row(id)).matchAll(/<span>([^<]*(?:<bdi[^>]*>[^<]*<\\/bdi>)?)<\\/span><\\/div>/g)].map(([, one]) => strip(one));
for (const id of ["all", "count"]) made.data.scores[id] = row(TRIAL.map(({ mean, ...one }) => one));""",
     "[said('tale'), said('count'), said('all'), strip(people.line(made.data.participants.amber, '', null))]",
     '[["8.7 points", "8 points"], ["1 of 1", "1 of 1"], ["1 of 1", "1 of 1"], "amber plain river · Q4 1 of 1"]',
     "the two of a pair have the judges' points as the rows have; the other categories, the overall row and the window of the participants count the solved"),
    ("loop", """const pair = (delta, amber, birch, id = "tale") => { const made = page(TRIAL, { mode: "pairs" }), marks = (means) => Object.fromEntries(means.map((mean, at) => ["t" + (at + 1), mean === null ? { mark: "skip" } : { mark: "no", mean }]));
  made.data.tasks.t2 = { ...made.data.tasks.t1, id: "t2" }; Object.assign(made.data.results, { amber: marks(amber), birch: marks(birch) }); Object.assign(made.data.scores[id], { scored: ["t1", "t2"], pairs: [{ plain: "amber", repeated: "birch", common: 2, delta }] });
  return [made.rows.pairSummary(made.rows.list.row(id)), made.rows.pairs(made.rows.list.row(id))].map((html) => { const [said, kind] = html.match(/<b class="nm-(yes|no|zero)"[^]*?<\\/b>/); return kind + ": " + strip(said); }); };""",
     "[pair(1, [3, 5], [19 / 3, 7]), pair(1, [6, 10], [7, 7]), pair(0, [3, 5], [19 / 3, 6]), pair(0, [19 / 3, 6], [3, 5]), pair(0, [3, 5], [5, 3]), pair(0, [3, null], [4, 9]), pair(0, [3, 5], [19 / 3, 6], 'count'), pair(0, [13 / 3, 13 / 3], [20 / 3, 20 / 3])]",
     '[["yes: loop +1", "yes: loop +1"], ["yes: loop +1", "yes: loop +1"], ["yes: loop +2.2 points", "yes: loop +2.2 points"], ["no: loop −2.2 points", "no: loop −2.2 points"], ["zero: tie", "zero: tie"], ["yes: loop +1 point", "yes: loop +1 point"], ["zero: tie", "zero: tie"], ["yes: loop +2.4 points", "yes: loop +2.4 points"]]',
     "what the loop changed: by the tasks solved, by the points over the tasks both were scored in where those are as many, and the tasks alone where nobody judges. The points are the difference of the two figures the rows show"),
    ("waits", """const two = (amber, birch, more = {}) => { const made = page([amber, birch].map((mark, at) => score(["amber", "birch"][at], 0, 0, undefined, { state: mark === "pending" ? "wait" : "none" })), { mode: "pairs" });
  made.data.tasks.t2 = { ...made.data.tasks.t1, id: "t2" }; made.data.scores.tale.scored = ["t1", "t2"];
  Object.assign(made.data.results, { amber: amber ? { t1: { mark: amber }, ...more } : {}, birch: birch ? { t1: { mark: birch } } : undefined }); made.data.scores.tale.pairs[0].delta = null;
  const r = made.rows.list.row("tale"); return [strip(made.rows.pairSummary(r)), strip(made.rows.pairs(r))]; };""",
     "[two('pending', 'pending'), two('pending', ''), two('', ''), two('skip', 'skip'), two('pending', 'pending', { t2: { mark: 'pending' } })]",
     json.dumps([["amber waiting for judges", "amber river · Q4 waiting for judges plain waiting for judges loop × 2 waiting for judges"],
                 ["amber no shared tasks", "amber river · Q4 no shared tasks plain waiting for judges loop × 2 Not tested yet"],
                 ["amber no shared tasks", "amber river · Q4 no shared tasks plain Not tested yet loop × 2 Not tested yet"],
                 ["amber no shared tasks", "amber river · Q4 no shared tasks plain Not tested yet loop × 2 Not tested yet"],
                 ["amber waiting for judges", "amber river · Q4 waiting for judges plain waiting for judges loop × 2 waiting for judges"]], ensure_ascii=False),
     "a pair with no marks yet says so in words: whose answers wait for the judges, and whom nobody has asked. One task both have answered is enough, a task passed over is no answer. «0 of 0» stands nowhere"),
]

if __name__ == "__main__":
    raise SystemExit(run("nomination means", "_js_nomination_means_probe.mjs", PREAMBLE, PINS))
