#!/usr/bin/env python3
"""#784. An opened row of /benchmarks: its two parts, «who solved what» and the tasks, and which of them a press opens (nomination-rows.js, nominations-page.js).

The modules are loaded for real over a made-up answer; no browser, no controller. Where the row stands on the screen and what the keys do:
test_js_nominations_chrome.py.

Run: python3 scripts/test_js_nomination_parts.py
"""
import json

from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
const { NominationRows } = await import("../static/js/nomination-rows.js");
const { NominationsPage } = await import("../static/js/nominations-page.js");
const { NominationWindow } = await import("../static/js/nomination-window.js");
const { NominationBrief } = await import("../static/js/nomination-brief.js");
const { setLang, t } = await import("../static/js/i18n.js");
const { Page } = await import("./_js_dom.mjs");
await setLang("en");
const reset = () => {};
const strip = (html) => html.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();
const presses = (html) => [...html.matchAll(/data-do="([^"]*)" data-value="([^"]*)"/g)].map((one) => one.slice(1).filter(Boolean).join(" "));
/** Whether one button stands inside another: a browser takes the outer one apart then. */
const nested = (html) => { let deep = 0; for (const [tag] of html.matchAll(/<\/?button\b/g)) { deep += tag === "<button" ? 1 : -1; if (deep > 1) return true; } return false; };
/** The scores as the controller counts them (`scores.rs`): of every task that stands, a hidden category's and one for judges too. */
const scored = ({ nominations, tasks, participants, results }) => Object.fromEntries(Object.keys(nominations).map((id) => {
  const people = Object.values(participants).filter((p) => !p.hidden), mark = (p, q) => results[p.id]?.[q.id]?.mark;
  const live = Object.values(tasks).filter((q) => !q.removed && (id === "all" || q.nomination === id)), asked = live.filter((q) => people.some((p) => mark(p, q)));
  const scores = people.map((p) => { const marks = asked.map((q) => mark(p, q)).filter(Boolean), told = marks.filter((one) => one !== "pending"), solved = told.filter((one) => one === "yes").length;
    return { participant: p.id, solved, asked: told.length, waiting: marks.length - told.length, stale: false, seconds: 2, state: !marks.length ? "none" : !told.length ? "wait" : solved === asked.length ? "yes" : "no" }; });
  scores.sort((a, b) => b.solved - a.solved);
  const pairs = asked.length ? [{ plain: "amber", repeated: "looped", common: 1, delta: -1 }] : [];
  return [id, { total: asked.length, fresh: live.length - asked.length, need: asked.length, scored: asked.map((q) => q.id), scores, pairs }];
}));
/** A page over six categories: `count` two have solved, `code` nobody was asked, `tale` waits for judges with every answer, `logic` is hidden, `front` has an outside site and
 *  no tasks. `last` is the last change of a category: {category: entry}. */
const page = ({ admin = true, mode = "all", last = {}, changes = [], check, judging, kept = {} } = {}) => {
  const task = (id, nomination, more = {}) => [id, { id, nomination, title: `Task ${id}`, text: `Text of ${id}`, answer: "7", fresh: false, asked: 0, solved: 0, waiting: 0, by: { user: "Tester" }, at: 100000, ...more }];
  const person = (id, more = {}) => [id, { id, name: id[0].toUpperCase() + id.slice(1), engine: "river", file: `${id}/${id}/Q4`, passes: 0, cell: `c-${id}`, ...more }];
  const mark = (word) => ({ mark: word, seconds: 2 });
  const data = { revision: 1, sources: { arena_webdev: { at: 100000, numbers: { amber: 53 }, order: ["amber"] } }, builds: {}, models: { amber: 1 }, answers: { lock: "lock", kept, texts: 0 }, check, judging, changes,
    nominations: Object.fromEntries([["all", { order: 0 }], ["tale", { order: 5, name: "Tales", check: "judges" }], ["count", { order: 1, emoji: "🧮" }], ["logic", { order: 2, hidden: true }], ["code", { order: 3 }],
      ["front", { order: 4, source: "arena_webdev" }]].map(([id, more]) => [id, { id, emoji: "", ...more, last: last[id] ?? null }])),
    participants: Object.fromEntries([person("amber"), person("looped", { passes: 3 }), person("birch")]),
    tasks: Object.fromEntries([task("n1", "count", { asked: 2, solved: 1 }), task("n2", "count", { asked: 2, solved: 2 }), task("n3", "count", { fresh: true }), task("n0", "count", { removed: true }),
      task("l1", "logic", { asked: 1, solved: 1 }), task("c1", "code", { fresh: true }), task("c2", "code", { fresh: true }), task("w1", "tale", { answer: undefined, rule: "It is whole.", waiting: 3 })]),
    results: { amber: { n1: mark("yes"), n2: mark("yes"), l1: mark("yes"), w1: mark("pending") }, looped: { n1: mark("no"), n2: mark("yes"), w1: mark("pending") }, birch: { w1: mark("pending") } } };
  data.scores = scored(data);
  const edits = [];
  const made = Object.assign(Object.create(NominationsPage.prototype), { data, admin, mode, user: "Tester", engines: [], open: "", part: "results", task: "", mark: "", edits,
    root: { querySelector: () => null }, editor: { open: (...asked) => { edits.push(asked); } }, unidentified: { explains: () => false, html: () => "" }, emoji: { painted() {} },
    answers: { refused: () => "", kept: (person, id) => Boolean(kept[person]?.includes(id)), shut: () => "", open: () => undefined, one: () => "", button: (label, id) => made.rows.button("answers", label, id) },
    reached: [], paint() { this.rows = new NominationRows(this); }, control({ do: action, value }) { return this.rows.list.rows.some((one) => one.id === value) ? { closest: () => null, focus: () => { this.keyboard = [action, value]; } } : null; }, reveal() { this.reached.push(this.open); } });
  made.paint();
  return made;
};
/** The row of category `id` as it stands on the page. */
const row = (made, id) => made.rows.row(made.rows.list.rows.find((one) => one.id === id));
const head = (made, id) => row(made, id).split('data-t="nom-detail"')[0];
/** What stands in the opened row, in its order: the words that name a thing, each once. */
const order = (html, ...words) => { const text = strip(html.slice(html.indexOf('data-t="nom-detail"'))); return words.filter((word) => text.includes(word)).sort((a, b) => text.indexOf(a) - text.indexOf(b)); };
/** The page after these presses: `open count`, `tasks count`, `part tasks`. A press answers with a promise, so what one threw is kept for the last of the pins. */
const failures = [];
const pressed = (made, ...keys) => { for (const key of keys) made.press(...key.split(" ")).catch((error) => failures.push(String(error.stack))); return made; };
/** The row of category `id` open on each of its parts in turn. */
const both = (made, id) => ["results", "tasks"].map((part) => { made.open = ""; return row(pressed(made, `open ${id}`, `part ${part}`), id); });
/** What is too easy among tasks that were `asked` of some of `people` participants ({task: [asked, solved]}), `hidden` more being hidden: the tasks that say so on the page, and what the window
 *  «Ask an agent…» offers to replace. */
const easy = (people, asked, { hidden = 0, filter = "all", ...more } = {}) => { const made = page(), one = made.data.participants.amber;
  made.data.participants = Object.fromEntries(Array.from({ length: people + hidden }, (_, at) => [`p${at}`, { ...one, id: `p${at}`, passes: at % 2 * 3, hidden: at >= people }]));
  made.data.tasks = Object.fromEntries(Object.entries(asked).map(([id, [asked, solved]]) => [id, { ...made.data.tasks.c1, id, fresh: false, asked, solved, ...more }]));
  made.data.results = {}; made.data.scores = scored(made.data); made.mode = filter; made.paint();
  const said = [...row(pressed(made, "tasks code"), "code").matchAll(/data-do="task" data-value="(\w+)".*?<small>(.*?)<\/small>/gs)].filter(([, , words]) => words.startsWith("too easy")).map(([, id]) => id);
  const brief = new NominationBrief({ rows: made.rows, button: (...args) => made.rows.button(...args) }, made.data.nominations.code);
  return [said.join(" "), strip(brief.body()).match(/Replace .*?\)/)?.[0] ?? "", brief.easy.join(" ")]; };
const at = ({ open, part, task, mark }) => [open, part, task, mark];
/** The two buttons of the opened row, the one that is pressed in brackets. */
const parts = (html) => [...html.matchAll(/data-do="part"[^>]*aria-pressed="(\w+)"[^>]*>([^<]*)</g)].map(([, on, label]) => on === "true" ? `[${label}]` : label);
/** The page `made` after the window of `action` over it: «Save» in its form, or «Show» of a hidden category. The caravan has saved category `id`, and the page reads it anew.
 *  `keyboard` is what has the keyboard then: «Show» stands on the page itself, and a window gives the keyboard away as it goes. */
const windowed = async (made, action, id) => {
  const field = { value: "Name", reportValidity: () => true };
  const box = { querySelector: (one) => /name="(name|meaning|threshold)"/.test(one) ? field : null, close() { if (action !== "show") made.keyboard = [editor.action, editor.id]; } };
  const edit = { save: async () => id, send: async () => { made.data.nominations[id].hidden = false; } };
  made.load = async () => { made.paint(); };
  const editor = Object.assign(Object.create(NominationWindow.prototype), { page: made, action, id, box, edit, added: [], removed: new Set() });
  await (action === "show" ? editor.write(action, id) : editor.save());
  return made;
};
/** The page `made` drawn for real, in a window 600 px high with the bar of the site over its first 80. A line is as high as HIGH says, and whatever has no height of its own is as high as what
 *  stands in it. As in a browser, a page goes by whole points and no higher than its beginning. */
const HIGH = [[".nm-progress", 52.3], [".nm-head", 60.4], [".nm-question > button", 39.2], [".nm-score", 48.2], [".nm-duo", 41.3], [".nm-site", 30.1], [".nm-note", 120.6]];
const laid = (made) => {
  const doc = new Page('<div class="topbar"></div><main></main>'), root = doc.hit("main"), sum = (list) => list.reduce((all, one) => all + tall(one), 0);
  const tall = (one) => HIGH.find(([is]) => one.matches(is))?.[1] ?? sum(one.children);
  const from = (one) => { const { parent } = one; return one === root ? 80 + (parseFloat(root.style.paddingTop) || 0) : from(parent) + sum(parent.children.slice(0, parent.children.indexOf(one))); };
  doc.placed = (one) => { const top = from(one) - scrollY; return { top, bottom: top + tall(one) }; };
  doc.hit(".topbar").offsetHeight = 80;
  const scrollTo = (_, y) => { globalThis.scrollY = Math.max(0, Math.round(y)); };
  Object.assign(globalThis, { scrollY: 0, innerHeight: 600, scrollTo, scrollBy: (_, y) => scrollTo(0, scrollY + y), getComputedStyle: () => ({ position: "sticky" }) });
  for (const stub of ["paint", "control", "reveal"]) delete made[stub];
  Object.assign(made, { doc, root, observer: { disconnect() {}, observe() {} } }).paint();
  return made;
};
/** Where the line of the button `key` stands on that page, `task n1`, `mark amber/n1` or `open count`; and the page scrolled until it stands at `y`. */
const stands = (made, key) => { const [name, id] = key.split(" "); return made.root.querySelector(`[data-do="${name}"][data-value="${id}"]`).closest(".nm-question,.nm-score,.nm-duo,.nm-head").getBoundingClientRect().top; };
const put = (made, key, y) => { scrollTo(0, scrollY + stands(made, key) - y); return made; };
/** How much is left blank over the rows of that page, in whole points. */
const blank = (made) => Math.round(parseFloat(made.root.style.paddingTop) || 0);
/** The page draws itself after each of these changes of the caravan's data: which of the lines of `keys` stood in their places all the while. */
const stood = (made, keys, ...changes) => {
  const was = keys.map((key) => stands(made, key)), left = new Set();
  for (const alter of changes) {
    alter(made.data); made.data.scores = scored(made.data); made.paint();
    keys.forEach((key, i) => { if (Math.abs(stands(made, key) - was[i]) > .5) left.add(key); });
  }
  return keys.filter((key) => !left.has(key));
};
/** What the caravan says next: `person` has answered these tasks, these were taken off, or category `id` has `n` tasks more. */
const removed = (...tasks) => (data) => { for (const id of tasks) data.tasks[id].removed = true; };
const answered = (person, word, ...tasks) => (data) => { for (const id of tasks) { data.results[person][id] = { mark: word, seconds: 2 }; data.tasks[id].fresh = false; } };
const added = (id, n) => (data) => { for (let i = 1; i <= n; i++) data.tasks[`m${i}`] = { ...data.tasks.c1, id: `m${i}`, nomination: id, fresh: true }; };
/** Category `code` with fourteen tasks nobody was asked, one of them open. */
const fresh = (id) => { const made = page(); added("code", 12)(made.data); return pressed(laid(made), "open code", `task ${id}`); };
/** A check at work: it has a strip over the rows. */
const working = () => ({ state: "running", offers: {}, due: { people: 0, seconds: 0 }, left: { people: 1, seconds: 45 }, done: 0, skipped: 0, total: 1 });
const finished = (data) => { data.check.state = "done"; };
/** The tasks of the open row in their order, each with its number: `3 m1`. */
const numbered = (made) => made.root.querySelectorAll(".nm-question > button").map((one) => `${one.children[0].textContent} ${one.dataset.value}`);
/** Where the head of the open row stands once its beginning was asked for: it stood at `top`, and the window ends `low` px under that. */
const brought = (made, low, top = 120) => { const head = `open ${made.open}`; put(made, head, top); globalThis.innerHeight = stands(made, head) + low; made.reveal(); return Math.round(stands(made, head)); };
const by = { user: "Tester" };
const change = (action, more = {}) => ({ id: 9, action, by, at: 100000, added: 1, removed: 0, categories: ["count"], count: 2, participant: "amber", ...more });
/** Where the line of the last change stands in the open row: over the two buttons, in the tasks or in the table of the scores. */
const place = (entry, changes = [entry]) => ["results", "tasks"].map((part) => {
  const html = row(pressed(page({ last: { count: entry }, changes }), "open count", `part ${part}`), "count");
  const line = html.indexOf("nm-history"), buttons = html.indexOf('data-do="part"');
  return line < 0 ? "" : line < buttons ? "over" : part; }).filter((where, i, all) => where && all.indexOf(where) === i);
/** The page after a change of `action` and the presses «Undo» or «Restore» on it, `times` of them, written down as the controller does it (`Change::undo`): an undo has the numbers of the
 *  change it took back the other way round, and no count of the marks. The first `forgotten` of the changes are in the list no more. */
const undone = (action, times, { forgotten = 0, more = {} } = {}) => {
  const changes = [change(action, { id: 9, added: 5, removed: 1, count: 4, ...more })];
  for (let i = 0; i < times; i++) { const { id, added, removed, participant, categories } = changes.at(-1); changes.push({ id: id + 1, action: "undo", by, at: 100000, added: removed, removed: added, participant, categories, undone: id }); }
  return page({ last: { count: changes.at(-1) }, changes: changes.slice(forgotten) });
};
/** What the line of the last change says, and its button. The date is left out: in Arabic it holds marks of its direction. */
const line = (made) => { const html = both(made, "count").find((one) => one.includes("nm-history"));
  return strip(html.slice(html.indexOf("nm-history") + 12).split("</div>")[0]).replace(/ · [\d./\u200f]+ · /, " · "); };
"""

PINS = [
    ("head", "const made = page();", "[nested(head(made, 'count')), /<button[^>]*nm-head/.test(head(made, 'count')), presses(head(made, 'count')), strip(head(made, 'count'))]",
     '[false, false, ["emoji count", "open count", "tasks count"], "🧮 Arithmetic 2 tasks + 1 new Amber 2 of 2 1 of 2 passed"]',
     "the head of a row is no button: one in it opens the row, the other its tasks, and no button stands in a button"),
    ("head_names", "", """[...head(page(), 'count').matchAll(/<button[^>]*data-t="([^"]*)"[^>]*>([^<]*)</g)].map((one) => [one[1], one[2]])""",
     '[["nom-emoji", ""], ["nom-open", "Arithmetic"], ["nom-tasks", "2 tasks + 1 new"]]', "the one that opens the row is named by the category, the one after it by the number of its tasks"),
    ("no_tasks", "const made = pressed(page(), 'open front');", "[presses(head(made, 'front')), parts(row(made, 'front')), order(row(made, 'front'), 'There are no local tasks', 'External scores'), presses(row(made, 'front')).slice(-2)]",
     '[["emoji front", "open front"], [], ["There are no local tasks", "External scores"], ["ask front", "addTask front"]]', "with no tasks there is nothing to choose between: no link and no buttons, the row is as it was"),
    ("opens_results", "", "at(pressed(page(), 'open count'))", '["count", "results", "", ""]', "a press on the row opens «who solved what»"),
    ("opens_tasks", "", "at(pressed(page(), 'open code'))", '["code", "tasks", "", ""]', "where nobody has solved anything the row opens on its tasks"),
    ("closes", "", "at(pressed(page(), 'open count', 'open count'))[0]", '""', "a second press on the row shuts it"),
    ("link_shut", "", "at(pressed(page(), 'tasks count'))", '["count", "tasks", "", ""]', "the number of the tasks opens a shut row on its tasks"),
    ("link_open", "", "[at(pressed(page(), 'open count', 'mark amber/n1', 'tasks count')), at(pressed(page(), 'open count', 'tasks count', 'task n1', 'tasks count'))]",
     '[["count", "tasks", "", "amber/n1"], ["count", "tasks", "n1", ""]]', "and an open one too: a second press shuts nothing, neither the row nor its open task"),
    ("link_other", "", "at(pressed(page(), 'tasks count', 'task n1', 'tasks code'))", '["code", "tasks", "", ""]', "in another row nothing of the first one stays open"),
    ("part", "", "[at(pressed(page(), 'open count', 'part tasks')), at(pressed(page(), 'open count', 'part tasks', 'task n2', 'part results', 'part tasks'))]",
     '[["count", "tasks", "", ""], ["count", "tasks", "n2", ""]]', "the two buttons change the part, and what was open in it stays open"),
    ("made_now", "const made = await windowed(pressed(page(), 'open count'), 'create', 'code');", "[at(made), parts(row(made, 'code'))]",
     '[["code", "tasks", "", ""], ["Results by participant · 0", "[Tasks · 2]"]]', "a category made in the window opens on its tasks: nobody has solved it yet"),
    ("shown_again", "const shown = async (id) => { const made = page(); made.data.nominations[id].hidden = true; made.paint(); return at(await windowed(pressed(made, 'tasks count', 'task n1'), 'show', id)); };"
     " const said = [await shown('logic'), await shown('code')];", "said", '[["logic", "results", "", ""], ["code", "tasks", "", ""]]', "a hidden one that is shown again opens as a press on its row does"),
    ("edited", "const after = async (part, action) => at(await windowed(pressed(page(), 'open count', `part ${part}`), action, 'count')); const said = [await after('results', 'edit'), await after('tasks', 'addTask')];", "said",
     '[["count", "results", "", ""], ["count", "tasks", "", ""]]', "a change of the open one leaves its part as it was"),
    ("arrives", "const went = async (action, id, made = pressed(page(), 'open count')) => { made.data.nominations[id].hidden = action === 'show'; made.paint(); await windowed(made, action, id); return [made.reached, made.keyboard]; };",
     "[await went('create', 'code'), await went('show', 'logic'), await went('edit', 'count')]",
     '[[["code"], ["open", "code"]], [["logic"], ["open", "logic"]], [[], ["edit", "count"]]]', "the row the window has opened comes on the screen and gets the keyboard, one that was open stays where it is"),
    ("arrives_nowhere", "const made = page({ mode: 'pairs' }); made.data.nominations.front.hidden = true; made.paint(); await windowed(made, 'show', 'front'); const lost = page(); await windowed(lost, 'create', 'not-read-yet');",
     "[made.reached, made.keyboard ?? null, lost.reached, lost.keyboard]", '[[], null, [], ["create", "not-read-yet"]]',
     "a row this view leaves out is not looked for, nor one the page could not read"),
    ("reveals", "const open = (id, part, more = () => {}) => { const made = page(); more(made.data); return pressed(laid(made), `open ${id}`, `part ${part}`); }, either = (made, end) => [end - 1, end + 1].map((low) => brought(made, low));",
     "[either(open('count', 'tasks'), 60.4 + 39.2), either(open('count', 'results'), 60.4 + 48.2 * 2), either(open('front', 'results', (data) => { data.sources.arena_webdev.numbers.birch = 48; data.sources.arena_webdev.order.push('birch'); data.models.birch = 2; }), 60.4 + 30.1),"
     " either(open('front', 'results', (data) => { data.nominations.front.source = null; }), 60.4), brought(open('count', 'tasks'), 300, 40)]",
     "[[80, 120], [80, 120], [80, 120], [80, 120], 80]",
     "the head goes up to the bar of the site where the first task has no room, or the first line of the scores, the first from outside, a row that has none of them; what is seen stays, but for a head under the bar"),
    ("stands_pressed", "const made = put(pressed(laid(page()), 'tasks count', 'task n1'), 'open code', 90), was = stands(made, 'open code'); pressed(made, 'open code');",
     "[at(made), Math.abs(stands(made, 'open code') - was) < .6]", '[["code", "tasks", "", ""], true]', "the row that is pressed stays where it is when a longer one has shut over it"),
    ("stands_pressed_task", "const near = (made, key, press) => { const was = stands(made, key); pressed(made, press); return Math.abs(stands(made, key) - was) < .6; };"
     "const other = put(fresh('c1'), 'task m5', 300), said = [near(other, 'task m5', 'task m5'), at(other)[2]], shut = put(fresh('m3'), 'task m3', 300); stood(shut, [], answered('amber', 'yes', 'c1', 'm3'));",
     "[...said, near(shut, 'task m3', 'task m3'), numbered(shut).at(-1)]", '[true, "m5", true, "14 m3"]',
     "and so is a task: another one was open over it, or it is shut and goes to the end of the list"),
    ("brings", "const heads = ['open code', 'tasks code'].map((press) => { const made = laid(page()); globalThis.innerHeight = stands(made, 'open code') + 90; pressed(made, press); return Math.round(stands(made, 'open code')); });",
     "heads", "[201, 80]", "the number brings the beginning of its list, and a press on the row itself scrolls nothing"),
    ("keeps_order", "const made = fresh('m3'), was = numbered(made), ids = was.map((one) => one.split(' ')[1]), kept = ids.map((id) => { stood(made, [], answered('amber', 'yes', id)); return String(numbered(made)) === String(was); });",
     "[was.length, was.slice(0, 3), kept.every(Boolean)]", '[14, ["1 c1", "2 c2", "3 m1"], true]',
     "while a task is open the list stands as it did when that was opened: a check goes through all of them, and none changes its place or its number"),
    ("keeps_order_for_another", "const made = fresh('m3'), was = numbered(made); stood(made, [], answered('amber', 'yes', 'c1')); pressed(made, 'task m5'); stood(made, [], answered('amber', 'yes', 'c2'));",
     "[at(made)[2], String(numbered(made)) === String(was)]", '["m5", true]', "and another one that is opened before that is shut changes nothing in it"),
    ("forgets_order", "const after = (...keys) => { const made = fresh('m3'); stood(made, [], answered('amber', 'yes', 'c1')); return numbered(pressed(made, ...keys)); };",
     "[['task m3'], ['open code', 'tasks code'], ['open count', 'tasks code'], ['part results', 'part tasks'], ['filter plain']].map((keys) => { const now = after(...keys); return [now[0], now.at(-1)]; })",
     "[" + ", ".join(['["1 c2", "14 c1"]'] * 5) + "]", "the task shut, the row shut, another one opened, the other part or another view: the new ones are the first again"),
    ("keeps_order_anew", "const made = fresh('m3'); stood(made, [], answered('amber', 'yes', 'c1')); pressed(made, 'part results', 'part tasks'); const was = numbered(made); stood(made, [], answered('amber', 'yes', 'c2'));",
     "[at(made)[2], String(numbered(made)) === String(was)]", '["m3", true]', "a task that is still open when somebody comes back to the tasks holds the list as it stands from then on"),
    ("adds_at_the_end", "const made = put(pressed(laid(page()), 'tasks count', 'task n1'), 'task n1', 200), stay = stood(made, ['open count', 'task n1', 'task n2'], added('count', 2));",
     "[stay, numbered(made), parts(made.root.innerHTML)[1]]", '[["open count", "task n1", "task n2"], ["1 n3", "2 n1", "3 n2", "4 m1", "5 m2"], "[Tasks · 5]"]',
     "a task an agent adds meanwhile is the last one, and the number on the button is the new one at once"),
    ("removes_from_order", "const made = put(fresh('m3'), 'task m3', 200); stood(made, [], answered('amber', 'yes', 'c1')); const stay = stood(made, ['open code', 'task m3', 'task m4'], removed('c2')), then = numbered(made); stood(made, [], removed('m3'));",
     "[stay, then.slice(0, 4), then.length, numbered(made)[0], numbered(made).at(-1)]", '[["task m3", "task m4"], ["1 c1", "2 m1", "3 m2", "4 m3"], 13, "1 m1", "12 c1"]',
     "one that is taken off leaves the rest in their order and the open one in its place; the open one itself takes the order with it"),
    ("holds_without_drift", "const made = put(fresh('m10'), 'task m10', 300);", "stood(made, ['task m10'], ...['c1', 'c2', 'm1', 'm2', 'm3', 'm4', 'm5'].map((id) => removed(id)))", '["task m10"]',
     "seven that are taken off above it one after another carry it nowhere: a line is not a whole number of points high, and a browser goes by whole ones"),
    ("keeps_order_overall", "const made = pressed(laid(page()), 'tasks all', 'task c2'), was = numbered(made); stood(made, [], answered('amber', 'yes', 'n3', 'c1'));", "[was, String(numbered(made)) === String(was)]",
     '[["1 n3", "2 n1", "3 n2", "1 l1", "1 c1", "2 c2", "1 w1"], true]', "the overall row keeps the order within each category"),
    ("holds_a_mark", "const made = put(pressed(laid(page()), 'open count', 'mark looped/n1'), 'mark looped/n1', 100), first = () => stands(made, 'mark looped/n1') < stands(made, 'mark amber/n1'), was = first();",
     "[was, stood(made, ['mark amber/n1', 'mark looped/n1'], answered('amber', 'no', 'n1', 'n2')), first()]", '[false, ["mark looped/n1"], true]',
     "and so does the participant whose answer is open, when it goes over a neighbour in the table"),
    ("holds_a_pair", "const made = put(pressed(laid(page({ mode: 'pairs' })), 'open count', 'mark looped/n2'), 'open count', 90);", "stood(made, ['open count', 'mark looped/n2'], (data) => { data.nominations.count.last = change('results'); })",
     '["mark looped/n2"]', "or one of a pair, when a line comes over them"),
    ("holds_what_is_seen", "const next = removed('c1'), held = (y) => stood(put(fresh('m12'), 'task m12', y), ['open code', 'task m12', 'open front'], next)[0];"
     " const marked = (low) => { const made = pressed(laid(page()), 'open count', 'mark looped/n1'); globalThis.innerHeight = low; return stood(made, ['open count', 'mark looped/n1'], (data) => { data.nominations.count.last = change('results'); })[0]; };"
     " const line = stands(pressed(laid(page()), 'open count', 'mark looped/n1'), 'mark looped/n1') + 48.2;",
     "[[599, 601, -79, -81].map(held), [line + 1, line - 1].map(marked)]", '[["task m12", "open code", "task m12", "task m12"], ["mark looped/n1", "open count"]]',
     "what is open and has gone off the screen leaves the place to the head of the row, and a row that has gone under the bar of the site with all it holds leaves it to the next one"),
    ("holds_the_row_under_the_open_one", "const after = (key, y, keys, ...changes) => stood(put(pressed(laid(page()), 'open code', 'part tasks'), key, y), keys, ...changes), works = (data) => { data.check = working(); };"
     " const last = 'task c2', gone = 80 - 39.2;",
     "[after(last, gone - 1, ['open code', 'open front'], removed('c1')), after(last, gone + 1, ['open code', 'open front'], removed('c1')), after(last, gone - 1, ['open front'], works),"
     " after('open code', 601, ['open count', 'open code'], added('count', 0), works)]",
     '[["open front"], ["open code"], ["open front"], ["open count", "open code"]]',
     "with the open row above the screen the one under it stands, whatever goes in the open one or comes over them; with one line of the open row still on the screen its head does"),
    ("holds_the_head", "const made = put(pressed(laid(page({ check: working() })), 'open code', 'task c1'), 'open code', 100);",
     "[!!made.root.querySelector('.nm-progress'), stood(made, ['open code'], (data) => { finished(data); data.tasks.c1.removed = true; }), !!made.root.querySelector('.nm-progress')]", '[true, ["open code"], false]',
     "and so does a task that is no more on the page"),
    ("holds_the_first_seen", "const made = put(laid(page()), 'open code', -10);", "stood(made, ['open all', 'open code'], (data) => { data.nominations.logic.hidden = false; })", '["open code"]',
     "with nothing open the first row on the screen stands, when another one comes over it"),
    ("holds_at_its_own", "const made = fresh('m10'), ids = ['m1', 'm4', 'm7', 'm12'];", "ids.filter((id) => { put(made, `task ${id}`, 100); made.task = id; return stood(made, [`task ${id}`], () => {})[0]; })", '["m1", "m4", "m7", "m12"]',
     "each stands at its own place and not at the one the task before it had, a part of a point from there"),
    ("blank_over_it", "const made = pressed(laid(page({ check: working() })), 'tasks code', 'task c2'), stay = stood(made, ['open code', 'task c2'], finished, () => {});",
     "[stay, scrollY, blank(made)]", '[["open code", "task c2"], 0, 52]', "at the very top of the page nothing can be scrolled above: what has gone from over the open task is left blank there"),
    ("blank_and_presses", "const made = pressed(laid(page({ check: working() })), 'tasks code', 'task c2'); stood(made, [], finished);"
     " const near = (key) => { const was = stands(made, key); pressed(made, key); return `${Math.abs(stands(made, key) - was) < .6} ${blank(made)}`; };",
     "[...['task c2', 'task c1', 'open code', 'tasks count', 'task n1', 'open count'].map(near), stood(made, ['open all', 'open code'], () => {}, () => {}), blank(made), scrollTo(0, 30) ?? near('tasks count'), scrollY]",
     "[" + '"true 52", ' * 6 + '["open all", "open code"], 52, "true 22", 0]',
     "a press takes nothing from it: the line that is pressed stays under the hand, and so do the rows once all of them are shut; where the page was scrolled over a part of it the rest is left"),
    ("blank_grows_no_more", "const made = pressed(laid(page({ check: working() })), 'tasks count', 'task n1'); stood(made, [], finished); const was = blank(made); pressed(made, 'open code');", "[was, blank(made), scrollY]", "[52, 52, 0]",
     "but a press leaves no more blank than there was, whatever has shut over the line that is pressed"),
    ("blank_over_the_head", "const made = pressed(laid(page({ check: working() })), 'tasks code');", "[stood(made, ['open code'], finished), blank(made), scrollY]", '[["open code"], 52, 0]',
     "and so it is over a row with nothing open in it"),
    ("strip_comes", "const made = laid(page()); stood(made, [], (data) => { data.check = working(); });", "[!!made.root.querySelector('.nm-progress'), scrollY, blank(made)]", "[true, 0, 0]",
     "with nothing open at the very top the rows give way to what comes over them, or nobody would see the strip of a check"),
    ("blank_scrolled", "const made = pressed(laid(page({ check: working() })), 'tasks code', 'task c2'); stood(made, [], finished); scrollTo(0, 30); const some = stood(made, ['task c2'], () => {}), left = blank(made), at0 = scrollY; scrollTo(0, 60);",
     "[some, left, at0, stood(made, ['task c2'], () => {}), made.root.style.paddingTop, scrollY]", '[["task c2"], 22, 0, ["task c2"], "", 38]',
     "a page that is scrolled needs less of it, and then none"),
    ("holds_nothing_new", "const made = pressed(laid(page()), 'open front', 'filter pairs'), there = () => made.rows.list.rows.some((one) => one.id === 'front'), was = there(); scrollTo(0, 70); stood(made, [], added('front', 1));",
     "[was, there(), scrollY]", "[false, true, 70]", "a row that was not on the page has no place there: it comes back open and the page stays where it is"),
    ("no_key", "const made = page(); Object.assign(made.data.tasks.c1, { answer: null, rule: null });", "strip(row(pressed(made, 'tasks code', 'task c1'), 'code')).match(/1 Task c1.*Task c2/)?.[0].includes(t('nomNoKey'))", "true",
     "a task with neither an answer nor a rule is in the list and says so"),
    ("another_view", "", "['plain', 'repeat', 'all'].map((mode) => at(pressed(page(), 'tasks count', 'task n1', `filter ${mode}`)))", "[" + ", ".join(['["count", "tasks", "", ""]'] * 3) + "]",
     "another view leaves the row open on the part that was there"),
    ("keyboard_of_what_is_gone", "const made = fresh('m3'), key = () => { const { do: action, value } = made.doc.activeElement.dataset; return `${action} ${value}`; }; made.control({ do: 'task', value: 'm3' }).focus(); const was = key(); stood(made, [], removed('m3'));",
     "[was, key()]", '["task m3", "open code"]', "a button that is gone gives the keyboard to the head of the open row, and not to the beginning of the page"),
    ("results", "const html = row(pressed(page(), 'open count'), 'count');", "[parts(html), order(html, 'Task n1', 'Participant', 'Not tested yet', 'Birch'), presses(html).filter((one) => /^(ask|addTask|task)\\b/.test(one))]",
     '[["[Results by participant · 2]", "Tasks · 3"], ["Participant", "Not tested yet", "Birch"], []]', "«who solved what» is the table and whoever was not asked, with no task in it"),
    ("tasks", "const html = row(pressed(page(), 'tasks count'), 'count');",
     "[parts(html), order(html, 'Participant', 'Not tested yet', 'New tasks count', 'Task n3', 'Task n1', 'Task n2', 'Removed', 'Task n0'), presses(html).filter((one) => /^(ask|addTask|task)\\b/.test(one))]",
     '[["Results by participant · 2", "[Tasks · 3]"], ["New tasks count", "Task n3", "Task n1", "Task n2", "Removed", "Task n0"], ["ask count", "addTask count", "task n3", "task n1", "task n2"]]',
     "the tasks are the list alone, the new ones first, with what makes more of them beside the buttons"),
    ("nobody", "const html = row(pressed(page(), 'open code', 'part results'), 'code');", "[parts(html), order(html, 'Not tested yet', 'Amber', 'Task c1')]",
     '[["[Results by participant · 0]", "Tasks · 2"], ["Not tested yet", "Amber"]]', "where nobody has solved anything both buttons stand, and the first says whom to ask"),
    ("all_wait", "const made = pressed(page({ judging: { of: { tale: { waiting: 3 } } }, kept: { amber: ['w1'], birch: ['w1'] } }), 'open tale', 'task w1'), tasks = row(made, 'tale'); made.press('part', 'results'); const results = row(made, 'tale');",
     "[parts(tasks), presses(tasks).filter((one) => one.startsWith('answer')), order(results, 'waiting for judges', 'Results by participant', 'No results yet')]",
     '[["Results by participant · 0", "[Tasks · 1]"], [], ["waiting for judges", "Results by participant", "No results yet"]]',
     "while every answer waits for judges there is no answer to show, and the empty part says that it has no marks"),
    ("over_buttons", "const html = row(pressed(page({ judging: { of: { tale: { waiting: 3 } } } }), 'open tale'), 'tale');", "order(html, 'Task w1', 'Tasks · 1', 'waiting for judges', 'judges’ mean is 7')",
     '["judges’ mean is 7", "waiting for judges", "Tasks · 1", "Task w1"]', "the condition and the judges stand over the two buttons"),
    ("site", "const made = page(); made.data.nominations.count.source = 'arena_webdev'; made.paint();", "both(made, 'count').map((html) => html.includes('nom-site'))",
     "[true, false]", "an outside site stands under «who solved what»"),
    ("pairs", "const html = row(pressed(page({ mode: 'pairs' }), 'open count'), 'count');", "[parts(html), order(html, 'Not tested yet', 'Participant', 'loop −1')]",
     '[["[Plain vs loop · 1]", "Tasks · 3"], ["loop −1"]]', "in the view of the pairs the first button has the name of their table"),
    ("viewer", "", "['open count', 'tasks count'].map((key) => presses(row(pressed(page({ admin: false }), key), 'count')).filter((one) => !/^(open|tasks|part|mark|task)\\b/.test(one)))",
     "[[], []]", "a viewer opens both parts and changes nothing"),
    ("change_places", "", "Object.fromEntries(['save', 'tasks', 'delete', 'results', 'judged', 'unanswered'].map((action) => [action, place(change(action))]))",
     '{"save": ["over"], "tasks": ["tasks"], "delete": ["tasks"], "results": ["results"], "judged": ["results"], "unanswered": ["results"]}',
     "the line of the last change stands with what was changed, and one of the category itself over the two buttons"),
    ("undo_places", "const undo = (id, undone) => change('undo', { id, undone });",
     "[place(undo(10, 9), [change('results'), undo(10, 9)]), place(undo(11, 10), [change('tasks'), undo(10, 9), undo(11, 10)]), place(undo(10, 9), [change('save'), undo(10, 9)]), place(undo(10, 9), [undo(10, 9)])]",
     '[["results"], ["tasks"], ["over"], ["over"]]', "an undo stands where the change it has undone stood, by the chain of them, and over the buttons once that one is forgotten"),
    ("undo_results", "", "[0, 1, 2, 3].map((times) => line(undone('results', times)))",
     '["Tester · Results recorded · Amber · tasks 4 Undo", "Tester · Results undone · Amber · tasks 4 Restore", "Tester · Results restored · Amber · tasks 4 Undo", "Tester · Results undone · Amber · tasks 4 Restore"]',
     "an undo of results names them, with whose they are and how many, and so do the ones after it"),
    ("undo_tasks", "", "[0, 1, 2, 3].map((times) => line(undone('tasks', times)))",
     '["Tester · Added 5, removed 1 Undo", "Tester · Change of tasks undone: added 5, removed 1 Restore", "Tester · Change of tasks restored: added 5, removed 1 Undo", "Tester · Change of tasks undone: added 5, removed 1 Restore"]',
     "an undo of tasks says the numbers of the change itself, not its own, which stand the other way round"),
    ("undo_save", "", "[0, 1, 2, 3].map((times) => line(undone('save', times)))",
     '["Tester · Category saved Undo", "Tester · Change of the category undone Restore", "Tester · Change of the category restored Undo", "Tester · Change of the category undone Restore"]',
     "and an undo of the category's own words says so"),
    ("undo_forgotten", "", "[line(undone('results', 1, { forgotten: 1 })), line(undone('results', 2, { forgotten: 1 })), line(undone('results', 2, { forgotten: 2 }))]",
     '["Tester · Earlier change undone Restore", "Tester · Earlier change restored Undo", "Tester · Earlier change undone Restore"]',
     "a change the caravan has forgotten is an earlier one, with no number"),
    ("undo_many", "const several = (times, more) => line(undone('results', times, { more: { participant: undefined, count: 8, ...more } }));",
     "[...[0, 1, 2].map((times) => several(times, { people: 8, tasks: 1 })), ...[0, 1, 2].map((times) => several(times))]",
     '["Tester · Results recorded · participants 8 · tasks 1 Undo", "Tester · Results undone · participants 8 · tasks 1 Restore", "Tester · Results restored · participants 8 · tasks 1 Undo",'
     ' "Tester · Results recorded · 8 in all Undo", "Tester · Results undone · 8 in all Restore", "Tester · Results restored · 8 in all Undo"]',
     "a check of several models says how many took part and how many tasks they had, and eight models at one task are not eight tasks; an entry from before the caravan counted them says how many results there are"),
    ("undo_unknown", "", "line(undone('results', 0, { more: { participant: 'gone' } }))", '"Tester · Results recorded · Participant · tasks 4 Undo"', "one the page does not know is a participant, and its tasks are its own"),
    ("undo_many_words", "const said = {}; for (const lang of ['ru', 'de', 'es', 'zh', 'ar']) { await setLang(lang); said[lang] = [{ people: 8, tasks: 1 }, {}].map((more) => line(undone('results', 0, { more: { participant: undefined, count: 8, ...more } })).split(' · ').slice(1).join(' · ')); } await setLang('en');",
     "said", json.dumps({"ru": ["Записаны результаты · участников 8 · заданий 1 Отменить", "Записаны результаты · всего 8 Отменить"],
                         "de": ["Ergebnisse gespeichert · Teilnehmer 8 · Aufgaben 1 Rückgängig", "Ergebnisse gespeichert · insgesamt 8 Rückgängig"],
                         "es": ["Resultados guardados · participantes 8 · tareas 1 Deshacer", "Resultados guardados · 8 en total Deshacer"],
                         "zh": ["已记录成绩 · 8 个参评模型 · 1 道题 撤销", "已记录成绩 · 共 8 项 撤销"],
                         "ar": ["سُجلت النتائج · المشاركون 8 · المهام 1 تراجع", "سُجلت النتائج · المجموع 8 تراجع"]}, ensure_ascii=False), "the same in every language"),
    ("undo_apart", "const html = both(undone('tasks', 1), 'count')[1];", "[...html.slice(html.indexOf('nm-history')).matchAll(/<bdi>([^<]*)<\\/bdi>/g)].slice(0, 3).map((one) => one[1].replace(/^[\\d.\\/]+$/, 'the date'))",
     '["Tester", "the date", "Change of tasks undone: added 5, removed 1"]', "the name, the date and the phrase are each read their own way: in Arabic the figures of a date mix with the numbers beside it otherwise"),
    ("undo_viewer", "const made = undone('tasks', 1); made.admin = false; made.paint();", "line(made)", '"Tester · Change of tasks undone: added 5, removed 1"', "a viewer reads it and has nothing to press"),
    ("undo_languages", "const said = []; for (const lang of ['ru', 'de', 'es', 'zh', 'ar']) { await setLang(lang); for (const [action, times, forgotten] of [['results', 1, 0], ['results', 2, 0], ['tasks', 1, 0], ['tasks', 2, 0],"
     " ['save', 1, 0], ['save', 2, 0], ['save', 1, 1], ['save', 2, 1]]) said.push(line(undone(action, times, { forgotten }))); } await setLang('en');",
     "[said.slice(0, 8), new Set(said).size, said.some((one) => /nom[A-Z]|[{}]|undefined/.test(one))]",
     '[["Tester · Отменены результаты · Amber · заданий 4 Вернуть", "Tester · Возвращены результаты · Amber · заданий 4 Отменить", "Tester · Отменена правка заданий: добавлено 5, убрано 1 Вернуть",'
     ' "Tester · Возвращена правка заданий: добавлено 5, убрано 1 Отменить", "Tester · Отменена правка номинации Вернуть", "Tester · Возвращена правка номинации Отменить", "Tester · Отменена прежняя правка Вернуть",'
     ' "Tester · Возвращена прежняя правка Отменить"], 40, false]', "in every language each of the eight has words of its own"),
    ("change_no_tasks", "", "['save', 'tasks'].map((action) => row(pressed(page({ last: { front: change(action) } }), 'open front'), 'front').includes('nm-history'))", "[true, true]",
     "with no tasks there are no parts, and the last change is said all the same"),
    ("overall", "const made = pressed(page(), 'tasks all'), html = row(made, 'all');",
     "[parts(html), [...html.matchAll(/<h3>([^<]*)<\\/h3>/g)].map((one) => one[1]), [...html.matchAll(/<span>(\\d+)<\\/span><span>([^<]*)</g)].map((one) => one.slice(1).join(' ')), presses(html).filter((one) => /^(ask|addTask)\\b/.test(one))]",
     '[["Results by participant · 2", "[Tasks · 7]"], ["Arithmetic · 3", "Logic · 1", "Code · 2", "Tales · 1"],'
     ' ["1 Task n3", "2 Task n1", "3 Task n2", "1 Task l1", "1 Task c1", "2 Task c2", "1 Task w1"], []]',
     "«Smartest overall» lists every task by its category, in the order of the page and numbered in each, a hidden category's and one for judges too"),
    ("overall_sum", "const made = pressed(page(), 'tasks all'), html = row(made, 'all'), { total, fresh } = made.data.scores.all;",
     "[[...html.matchAll(/<h3>[^<]* · (\\d+)<\\/h3>/g)].reduce((sum, one) => sum + Number(one[1]), 0), (html.match(/data-t=\"nom-task\"/g) || []).length, total + fresh, strip(html).includes('4 tasks + 3 new')]",
     "[7, 7, 7, true]", "the categories add up to the number under the name, which the controller counts"),
    ("overall_task", "const open = (id) => { const html = row(pressed(page({ check: { state: 'idle', offers: {}, due: { people: 0, seconds: 0 } } }), `tasks ${id}`, 'task n1'), id), note = html.slice(html.indexOf('nm-note')).split('<div class=\"nm-question\">')[0]; return [strip(note), presses(note)]; };"
     " const [all, own] = ['all', 'count'].map(open);",
     "[/Text of n1.*Correct answer · 7.*Did not solve it Looped/.test(all[0]), own[0] === `${all[0]} Remove`, all[1], own[1]]", '[true, true, ["check n1"], ["check n1", "remove n1"]]',
     "a task opens there as it does in its own category, and is taken off there alone: the overall row has no list of the removed to bring it back from"),
    # The last one: in the other order it is the first, and nothing was pressed yet.
    ("easy", "", "[easy(22, { six: [6, 6], ten: [10, 10], half: [11, 11], missed: [12, 11] }), easy(8, { four: [4, 4], five: [5, 5] }), easy(9, { four: [4, 4], five: [5, 5] }), easy(11, { five: [5, 5], six: [6, 6] })]",
     json.dumps([[one, "Replace easy tasks (1)", one] for one in ("half", "five", "five", "six")]),
     "a task is too easy where everybody asked has solved it, and they are five at least and half of the participants at least; the window offers to replace those very tasks"),
    ("easy_all", "", "easy(6, { all: [6, 6], five: [5, 5], one: [6, 5] })", '["all five", "Replace easy tasks (2)", "all five"]', "the window says how many there are"),
    ("easy_hidden", "", "easy(10, { five: [5, 5] }, { hidden: 2 })", '["five", "Replace easy tasks (1)", "five"]', "whoever is hidden is no participant of the half: nobody asks them, and nobody counts their answers"),
    ("easy_removed", "", "easy(8, { gone: [8, 8] }, { removed: true })", '["", "", ""]', "a task that was taken off is not replaced"),
    ("easy_none", "", "easy(22, { six: [6, 6], ten: [10, 10], missed: [22, 21] })", '["", "", ""]', "where none is too easy the window does not speak of it"),
    ("easy_views", "", "['all', 'plain', 'repeat'].map((filter) => easy(22, { ten: [10, 10], half: [11, 11] }, { filter })[0])", '["half", "half", "half"]',
     "the half is of all the participants, whichever of them the page shows: so many were asked"),
    ("presses", "await null; await null;", "failures", "[]", "no press of those above threw"),
]

if __name__ == "__main__":
    raise SystemExit(run("the parts of an opened nomination", "._nomination_parts.mjs", PREAMBLE, [(name, setup, expr, json.dumps(json.loads(want)), said) for name, setup, expr, want, said in PINS]))
