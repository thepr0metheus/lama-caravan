#!/usr/bin/env python3
"""#792. The emoji before the name of a category on /benchmarks and the choice a press on it opens (nomination-emoji.js), and the places 1–3 of its participants.

The modules are loaded for real over a made-up answer and a page small enough to read (_js_dom.mjs); no browser, no controller. How it looks, where the choice stands
in a window and what the real keys do: test_js_nomination_emoji_chrome.py.

Run: python3 scripts/test_js_nomination_emoji.py
"""
import json
import re
from pathlib import Path

from _js_pins import run

# The emoji the controller gives the first twelve categories, as its table has them (`Book::START`).
FIRST = re.findall(r'\("\w+", "\w+", "([^"]+)", "', (Path(__file__).resolve().parents[1] / "rust/crates/admin/src/nominations/mod.rs").read_text(encoding="utf-8"))

PREAMBLE = r"""
import "./_js_globals.mjs";
const { NominationsPage } = await import("../static/js/nominations-page.js");
const { NominationEmoji } = await import("../static/js/nomination-emoji.js");
const { setLang, t } = await import("../static/js/i18n.js");
const { Page, seen } = await import("./_js_dom.mjs");
await setLang("en");
Object.assign(globalThis, { scrollX: 0, scrollY: 0, innerHeight: 800, getComputedStyle: () => ({ position: "static" }), scrollTo: () => {}, scrollBy: () => {} });
const reset = () => {};
const later = () => new Promise((done) => setImmediate(done));
const FIRST = { all: "🧠", count: "🧮", logic: "🧩", code: "💻", n5: "" };
/** What the caravan says: `logic` is hidden, `n5` is a person's own category without an emoji. */
const book = (revision, emoji = {}, more = {}) => ({ revision, sources: {}, builds: {}, models: {}, participants: {}, tasks: {}, results: {}, changes: [], answers: { lock: "lock", kept: {}, texts: 0 },
  nominations: Object.fromEntries(Object.entries({ ...FIRST, ...emoji }).map(([id, one], order) => [id, { id, order, source: id, emoji: one, last: null, ...(id === "n5" ? { name: "Sewing <b>" } : {}), ...(id === "logic" ? { hidden: true } : {}) }])),
  scores: Object.fromEntries(Object.keys({ ...FIRST, ...emoji }).map((id) => [id, { total: 0, fresh: 0, scored: [], scores: [], pairs: [] }])), ...more });
/** The page over a caravan that answers the requests one after another: `answers` has what it says to each write, an error where it refuses; `books` what it says of
 *  the whole page then. `asked` has every write as it came. */
const page = ({ admin = true, answers = [], books = [], more = {} } = {}) => {
  const doc = new Page('<div class="topbar"></div><main></main><aside></aside>'), root = doc.hit("main"), asked = [], toasts = [];
  doc.hit(".topbar").offsetHeight = 0;
  const made = Object.assign(Object.create(NominationsPage.prototype), { doc, root, admin, mode: "all", user: "Tester", engines: [], open: "", part: "results", task: "", mark: "", asked, toasts, edits: [],
    data: book(3, {}, more), observer: { disconnect() {}, observe() {} }, unidentified: { explains: () => false, html: () => "" },
    answers: { refused: () => "", kept: () => false, shut: () => "", open: () => undefined, one: () => "", button: () => "" },
    async load() { made.data = books.shift() ?? made.data; made.paint(); return made.data.revision; } });
  made.editor = { open: (...args) => { made.edits.push(args); }, async post(op, body) { asked.push([op, body]); await later(); const said = answers.shift() ?? { ok: true, revision: body.revision + 1 }; if (said instanceof Error) throw said; return said; } };
  made.emoji = new NominationEmoji(made);
  made.paint();
  return made;
};
const refusal = (status, data) => Object.assign(new Error(data.error), { status, data });
const press = (made, id) => made.press("emoji", id);
const choice = (made) => made.doc.querySelector(".nm-emoji-choice");
/** A press on what the choice drew, and everything that follows it. */
const put = async (made, selector) => { made.doc.fire("click", { target: choice(made).hit(selector) }); for (let i = 0; i < 6; i++) await later(); };
const own = async (made, text, key = "Enter") => { made.doc.type(".nm-emoji-choice input", text); if (key) made.doc.key(key); for (let i = 0; i < 6; i++) await later(); };
const button = (made, id) => made.root.querySelector(`[data-do="emoji"][data-value="${id}"]`);
const ready = (made) => choice(made).querySelectorAll(".nm-emoji-grid button");
const shut = (made) => ready(made).filter((one) => one.getAttribute("aria-disabled") === "true").map((one) => `${one.dataset.emoji} ${one.getAttribute("title")}`);
const said = (made) => choice(made)?.querySelector("[role=\"alert\"]").textContent ?? "";
/** What stands open: the category of the choice, none where it is shut, and whether its button says so. */
const open = (made) => [made.emoji.id, !!choice(made), ...["all", "count", "code", "n5"].filter((id) => button(made, id)?.getAttribute("aria-expanded") === "true")];
/** Five who were asked the one task of `count`, `elm` with a loop, and the `places` the caravan gave them; two of them have the numbers of a site too. */
const solved = (places = { fir: 1, oak: 2, elm: 3 }) => {
  const people = { fir: 0, oak: 0, elm: 3, ash: 0, yew: 0 }, by = { user: "Tester" };
  const scores = Object.keys(people).map((participant) => ({ participant, solved: 1, asked: 1, waiting: 0, stale: false, seconds: 3, state: "yes", ...(places[participant] ? { place: places[participant] } : {}) }));
  return { tasks: { q: { id: "q", nomination: "count", title: "Task", text: "Text", answer: "7", asked: 5, solved: 5, by, at: 1798000000 } },
    participants: Object.fromEntries(Object.entries(people).map(([id, passes]) => [id, { id, name: id, cell: id, engine: "river", file: "", passes, thinking: null, version: "2" }])),
    results: Object.fromEntries(Object.keys(people).map((id) => [id, { q: { mark: "yes", seconds: 3, version: "2" } }])),
    sources: { count: { source: "example", at: 1798000000, numbers: { oak: 61, fir: 55 }, order: ["oak", "fir"] } },
    scores: Object.fromEntries(Object.keys(FIRST).map((id) => [id, id === "count" ? { total: 1, fresh: 0, scored: ["q"], need: 1, passed: 5, tried: 5, scores, pairs: [{ plain: "ash", repeated: "elm", delta: 0 }] }
      : { total: 0, fresh: 0, scored: [], scores: [], pairs: [] }])) };
};
/** The names in the open row under `mode`, each after its place: «_» where the room of a place is kept empty before it. */
const people = (made, mode = "all", of = "nom-score") => { Object.assign(made, { mode, open: "count" }); made.paint();
  return made.root.querySelectorAll(`[data-t="${of}"], .nm-pair`).map((row) => { const place = row.querySelector(".nm-place"); return `${place ? place.textContent || "_" : ""} ${row.querySelectorAll("b, span").map((one) => one.textContent).find((text) => ["fir", "oak", "elm", "ash", "yew"].includes(text))}`.trim(); }); };
const keyboard = (made) => { const one = made.doc.activeElement; return [one.tag, one.dataset.do ?? one.dataset.emoji ?? "", one.dataset.value ?? ""].join(" ").trim(); };
"""

PINS = [
    # ---- the ready ones
    ("ready", "const all = NominationEmoji.READY, whole = /^(?:\\p{Emoji_Presentation}|\\p{Emoji}\\uFE0F)$/u;", "[all.length, new Set(all).size, all.filter((one) => !whole.test(one)), all.slice(0, 12)]",
     [32, 32, [], FIRST], "the ready ones are four full rows, each one there once and as the controller writes it, and the first are those of the first twelve categories"),
    # ---- the row
    ("row", "const made = page();", "['all', 'code', 'n5'].map((id) => [button(made, id).textContent, button(made, id).getAttribute('title'), button(made, id).getAttribute('aria-label')])",
     [["🧠", "Change the emoji", "Overall intelligence 🧠 · Change the emoji"], ["💻", "Change the emoji", "Code 💻 · Change the emoji"], ["+", "Add an emoji", "Sewing <b> · Add an emoji"]],
     "each category has its emoji before its name, and one without shows a «+»"),
    ("row_order", "const made = page();", "[...made.root.innerHTML.matchAll(/data-do=\"(emoji|open)\" data-value=\"(\\w+)\"/g)].map((one) => one[1] + ' ' + one[2]).slice(0, 4)",
     ["emoji all", "open all", "emoji count", "open count"], "the emoji stands before the button that opens the row"),
    ("viewer", "const made = page({ admin: false }); await press(made, 'code');",
     "[made.root.querySelectorAll('[data-do=\"emoji\"]').length, made.root.querySelectorAll('.nm-emoji').map((one) => one.textContent), made.root.querySelectorAll('.nm-emoji')[0].getAttribute('aria-hidden'), open(made)]",
     [0, ["🧠", "🧮", "💻", ""], "true", ["", False]], "who may only read sees the emoji and has nothing to press"),
    # ---- the choice
    ("opens", "const made = page(); await press(made, 'code');",
     "[open(made), choice(made).getAttribute('aria-label'), choice(made).getAttribute('role'), seen(choice(made).children[0]), ready(made).length, ready(made).filter((one) => one.getAttribute('aria-pressed') === 'true').map((one) => one.dataset.emoji), keyboard(made), made.edits]",
     [["code", True, "code"], "Code: emoji", "dialog", "Code: emoji", 32, ["💻"], "button 💻", []], "a press opens the choice of that category, its own one pressed, and the keyboard goes there"),
    ("taken", "const made = page({ more: {} }); await press(made, 'code');", "shut(made)",
     ["🧠 Taken: Overall intelligence", "🧮 Taken: Arithmetic", "🧩 Taken: Logic"], "what another category has is pale and says whose it is, a hidden one's too"),
    ("overall", "const made = page(); await press(made, 'all');", "[open(made), shut(made).length, ready(made).find((one) => one.dataset.emoji === '🧠').getAttribute('aria-pressed')]",
     [["all", True, "all"], 3, "true"], "the overall row has the same choice"),
    ("none", "const made = page(); await press(made, 'n5');", "[open(made), ready(made).filter((one) => one.getAttribute('aria-pressed') === 'true').length, choice(made).hit('.nm-emoji-own button').disabled, keyboard(made), choice(made).children[0].textContent]",
     [["n5", True, "n5"], 0, True, "button 🧠", "Sewing <b>: emoji"], "a category without one has none pressed and nothing to take away"),
    ("again", "const made = page(); await press(made, 'code'); const first = open(made); await press(made, 'code'); const second = open(made); await press(made, 'code'); await press(made, 'all');", "[first, second, open(made)]",
     [["code", True, "code"], ["", False], ["all", True, "all"]], "a second press shuts it, and a press on another category moves it there"),
    # ---- what is chosen
    ("choose", "const made = page({ books: [book(4, { code: '🚀' })] }); await press(made, 'code'); await put(made, '[data-emoji=\"🚀\"]');",
     "[made.asked, open(made), button(made, 'code').textContent, keyboard(made)]",
     [[["save", {"revision": 3, "id": "code", "emoji": "🚀"}]], ["", False], "🚀", "button emoji code"], "a ready one is saved, the page is read anew, and the keyboard is back on the button"),
    ("remove", "const made = page({ books: [book(4, { code: '' })] }); await press(made, 'code'); await put(made, '.nm-emoji-own button');", "[made.asked, open(made), button(made, 'code').textContent]",
     [[["save", {"revision": 3, "id": "code", "emoji": ""}]], ["", False], "+"], "«Remove» takes it away"),
    ("same", "const made = page(); await press(made, 'code'); await put(made, '[data-emoji=\"💻\"]');", "[made.asked, open(made)]", [[], ["", False]], "its own one changes nothing and asks the caravan nothing"),
    ("busy", "const made = page(); await press(made, 'code'); await put(made, '[data-emoji=\"🧩\"]');", "[made.asked, open(made), said(made)]",
     [[], ["code", True, "code"], "Taken: Logic"], "a pale one is not chosen, and the choice says whose it is"),
    ("own", "const made = page({ books: [book(4, { code: '🪡' })] }); await press(made, 'code'); await own(made, ' 🪡 ');", "[made.asked, open(made), button(made, 'code').textContent]",
     [[["save", {"revision": 3, "id": "code", "emoji": "🪡"}]], ["", False], "🪡"], "one's own is typed and Enter saves it"),
    ("own_left", "const made = page({ books: [book(4, { code: '🪡' })] }); await press(made, 'code'); await own(made, '🪡', ''); made.doc.fire('change', { target: choice(made).hit('input') }); for (let i = 0; i < 6; i++) await later();", "[made.asked.length, open(made)]",
     [1, ["", False]], "leaving the field saves it too"),
    ("own_empty", "const made = page(); await press(made, 'code'); await own(made, '  ');", "[made.asked, open(made), said(made)]", [[], ["code", True, "code"], ""], "an empty field is nothing to save"),
    ("own_wrong", "const made = page({ answers: [refusal(400, { error: 'use one emoji', key: 'nominationEmoji', params: {} })] }); await press(made, 'code'); await own(made, 'rocket');",
     "[made.asked.length, open(made), said(made), choice(made).hit('input').value, button(made, 'code').textContent]",
     [1, ["code", True, "code"], "Enter one emoji, without words.", "rocket", "💻"], "what is not one emoji is refused by the caravan, in the choice and in words"),
    ("own_taken", "const made = page({ answers: [refusal(400, { error: 'taken', key: 'nominationEmojiTaken', params: { nomination: 'n5' } })] }); await press(made, 'code'); await own(made, '🪡');",
     "[open(made), said(made)]", [["code", True, "code"], "Taken: Sewing <b>"], "one another category has is refused with the name of that category"),
    ("stale", "const made = page({ answers: [refusal(409, { error: 'stale', key: 'nominationStale', params: {} })], books: [book(8, { count: '🚀' }, { changes: [{ id: 8, action: 'save', by: { user: 'Robin' }, at: 100000, categories: ['count'] }] }), book(9, { count: '🚀', code: '🔥' })] });"
     " await press(made, 'code'); await put(made, '[data-emoji=\"🚀\"]'); const then = [open(made), said(made).includes('Robin'), shut(made).at(-1)]; await put(made, '[data-emoji=\"🔥\"]');",
     "[then, made.asked.map(([, body]) => body.revision), open(made)]",
     [[["code", True, "code"], True, "🚀 Taken: Arithmetic"], [3, 8], ["", False]], "somebody changed the categories meanwhile: the choice stays, says who, shows what is free now, and the next press is of the new revision"),
    ("no_answer", "const made = page({ answers: [new Error('Failed to fetch')] }); await press(made, 'code'); await put(made, '[data-emoji=\"🚀\"]');", "[open(made), said(made), button(made, 'code').textContent]",
     [["code", True, "code"], "Failed to fetch", "💻"], "without an answer the choice stays and says why"),
    ("twice", "const made = page(); await press(made, 'code'); const fire = () => made.doc.fire('click', { target: choice(made).hit('[data-emoji=\"🚀\"]') }); fire(); fire(); for (let i = 0; i < 6; i++) await later();", "made.asked.length", 1,
     "a double press saves it once"),
    # ---- the page draws itself under it
    ("drawn", "const made = page(); await press(made, 'code'); made.doc.type('.nm-emoji-choice input', 'x'); made.data = book(4, { n5: '🚀' }); made.paint();",
     "[open(made), keyboard(made), choice(made).hit('input').value, shut(made).at(-1)]", [["code", True, "code"], "input", "x", "🚀 Taken: Sewing <b>"],
     "a page that draws itself leaves the choice open, with what is typed there and the keyboard, and shows what was taken meanwhile"),
    ("drawn_key", "const made = page(); await press(made, 'code'); choice(made).hit('[data-emoji=\"🔥\"]').focus(); made.data = book(4, { n5: '🚀' }); made.paint();", "keyboard(made)", "button 🔥", "the keyboard stays on the same ready one"),
    ("gone", "const made = page(); await press(made, 'code'); const less = book(4); delete less.nominations.code; made.data = less; made.paint();", "open(made)", ["", False], "a category that is no more takes its choice along"),
    ("hid", "const made = page(); await press(made, 'code'); const less = book(4); less.nominations.code.hidden = true; made.data = less; made.paint();", "open(made)", ["", False], "and so does one that was hidden"),
    ("language", "const made = page(); await press(made, 'code'); await setLang('ru'); made.paint(); const words = [choice(made).children[0].textContent, shut(made)[0], choice(made).hit('.nm-emoji-own button').textContent, choice(made).getAttribute('aria-label')]; await setLang('en');", "words",
     ["Код: эмодзи", "🧠 Занят: Умнее в целом", "Убрать", "Код: эмодзи"], "another language of the page is said there too"),
    # ---- an answer that comes late
    ("late_shut", "const made = page({ books: [book(4, { code: '🚀' })] }); await press(made, 'code'); made.doc.fire('click', { target: choice(made).hit('[data-emoji=\"🚀\"]') }); made.doc.key('Escape'); const then = open(made); for (let i = 0; i < 6; i++) await later();",
     "[then, open(made), button(made, 'code').textContent]", [["", False], ["", False], "🚀"], "a choice that was shut before the answer came stays shut, and the page has the new emoji"),
    ("late_other", "const made = page({ books: [book(4, { code: '🚀' })] }); await press(made, 'code'); made.doc.fire('click', { target: choice(made).hit('[data-emoji=\"🚀\"]') }); await press(made, 'n5'); for (let i = 0; i < 6; i++) await later();",
     "[open(made), shut(made).at(-1)]", [["n5", True, "n5"], "🚀 Taken: Code"], "the answer of one category does not shut the choice of another"),
    # ---- how it is put away
    ("escape", "const made = page(); await press(made, 'code'); made.doc.type('.nm-emoji-choice input', '🪡'); made.doc.key('Escape'); for (let i = 0; i < 6; i++) await later();", "[open(made), keyboard(made), made.asked]",
     [["", False], "button emoji code", []], "Esc shuts it, saves nothing and gives the keyboard back"),
    ("outside", "const made = page(); await press(made, 'code'); made.doc.fire('pointerdown', { target: choice(made).hit('b') }); const inside = open(made); made.doc.fire('pointerdown', { target: button(made, 'code') }); const own = open(made); made.doc.fire('pointerdown', { target: made.doc.hit('aside') });", "[inside, own, open(made)]",
     [["code", True, "code"], ["code", True, "code"], ["", False]], "a press beside it shuts it, one in it or on its button does not"),
    ("outside_typed", "const made = page({ books: [book(4, { code: '🪡' })] }); await press(made, 'code'); await own(made, '🪡', ''); made.doc.fire('pointerdown', { target: made.doc.hit('aside') }); const stays = open(made); made.doc.fire('change', { target: choice(made).hit('input') }); for (let i = 0; i < 6; i++) await later();",
     "[stays, made.asked.length, open(made)]", [["code", True, "code"], 1, ["", False]], "a press beside a typed one leaves the field, and that saves it"),
    ("outside_refused", "const made = page({ answers: [refusal(400, { error: 'use one emoji', key: 'nominationEmoji', params: {} })] }); const beside = () => { made.doc.fire('pointerdown', { target: made.doc.hit('aside') }); return open(made); }; await press(made, 'code'); await own(made, 'rocket'); const words = said(made); made.doc.type('.nm-emoji-choice input', 'rockets'); const other = beside(); made.doc.type('.nm-emoji-choice input', 'rocket');",
     "[words, other, beside(), made.asked.length]", ["Enter one emoji, without words.", ["code", True, "code"], ["", False], 1], "what was refused is not sent again: a press beside it shuts the choice, and one beside another word waits for the field"),
    ("pressed_typed", "const made = page({ books: [book(4, { code: '🔥' })] }); await press(made, 'code'); await own(made, '🪡', ''); const fire = choice(made).hit('[data-emoji=\"🔥\"]'); made.doc.fire('pointerdown', { target: fire }); made.doc.fire('change', { target: choice(made).hit('input') }); made.doc.fire('click', { target: fire }); for (let i = 0; i < 6; i++) await later();",
     "[made.asked.map(([, body]) => body.emoji), open(made)]", [["🔥"], ["", False]], "a press on a ready one saves that and not what was typed before"),
    # ---- the arrows
    ("arrows", "const made = page(); await press(made, 'code'); const way = []; for (const key of ['ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowUp', 'ArrowUp']) { made.doc.key(key); way.push(made.doc.activeElement.dataset.emoji); }",
     "[way, ready(made).filter((one) => one.getAttribute('tabindex') === '0').map((one) => one.dataset.emoji)]", [["🎨", "🏆", "📚", "💻", "🎧"], ["🎧"]],
     "the arrows go over the ready ones as they stand, and Tab stops at one of them"),
    # ---- the places in «Who solved what»
    ("places", "const made = page({ more: solved() }), rows = people(made), first = made.root.hit('[data-t=\"nom-score\"] .nm-person');",
     "[rows, first.children.map((one) => one.classes.join(' ')), first.children[0].getAttribute('aria-label'), first.children[0].getAttribute('title')]",
     [["1 fir", "2 oak", "3 elm", "_ ash", "_ yew"], ["nm-place nm-place-1", "", ""], "1st place", "1st place"],
     "the first three have their place before their name, and the names of the others stand at the same edge"),
    ("places_filter", "const made = page({ more: solved() });", "[people(made, 'plain'), people(made, 'repeat'), people(made, 'pairs')]", [["1 fir", "2 oak", "_ ash", "_ yew"], ["3 elm"], ["ash"]],
     "a filter hides rows and leaves the places as they are among all; a pair is of one build and has none"),
    ("places_none", "const made = page({ more: solved({}) });", "people(made)", ["fir", "oak", "elm", "ash", "yew"], "where nobody has a place, no room is kept for one"),
    ("places_shown", "const made = page({ more: solved({ elm: 1 }) });", "[people(made), people(made, 'plain')]", [["_ fir", "_ oak", "1 elm", "_ ash", "_ yew"], ["fir", "oak", "ash", "yew"]],
     "no room is kept either where a filter hides all that have a place"),
    ("places_site", "const made = page({ more: solved() });", "people(made, 'all', 'nom-site')", ["oak", "fir"], "the numbers of a site stand without them"),
]

if __name__ == "__main__":
    raise SystemExit(run("nomination emoji", ".tmp_nomination_emoji.mjs", PREAMBLE, [(pid, setup, expr, json.dumps(want), said) for pid, setup, expr, want, said in PINS]))
