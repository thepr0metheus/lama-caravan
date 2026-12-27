#!/usr/bin/env python3
"""#792. The emoji of the winners in the drawer of a machine's builds (build-emoji.js) and the window with all the places of a build (build-emoji-tip.js).

  * what is asked and when: the drawer is open, once a minute at the most, and what does not come changes nothing;
  * the row: an emoji for every first place, grey for the numbers of a site, words for whoever hears the row;
  * how many of them stand beside the time, and how often that is measured;
  * the window: what is in it, what opens it, what shuts it, and that a drawing of the list does neither.

The modules are real, over a made-up answer and a page small enough to read (_js_dom.mjs). How it looks and what a real mouse, a finger and the keys do: test_js_build_emoji_chrome.py.

Run: python3 scripts/test_js_build_emoji.py
"""
import json

from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
const { BuildEmoji } = await import("../static/js/build-emoji.js");
const { PollPace } = await import("../static/js/poll-pace.js");
const { setLang } = await import("../static/js/i18n.js");
const { Page, parse, seen } = await import("./_js_dom.mjs");
await setLang("en");
const later = () => new Promise((done) => setImmediate(done));
const settle = async () => { for (let i = 0; i < 6; i++) await later(); };
const N = (id, emoji, own = true, compared = 9, name = undefined) => ({ id, emoji, own, compared, ...(name ? { name } : {}) });
const place = (nomination, at, more = { solved: 19, asked: 20 }) => ({ nomination, place: at, passes: 0, builtIn: false, ...more });
/** Four builds: `a` is first in three, by a site in one of them; `b` with a loop in all it has; `c` has a second place alone; `d` has none. */
const ANSWER = { ok: true, nominations: [N("all", "🧠"), N("count", "🧮", true, 16), N("logic", "🧩"), N("front", "🎨", false, 5), N("n5", "🪡", true, 4, "Sewing <b>")],
  builds: { a: [place("all", 1), place("count", 1, { solved: 21, asked: 21 }), place("front", 1, { number: 61.4 }), place("logic", 2)],
            b: [place("logic", 1, { solved: 8, asked: 9, mean: 8.7, passes: 3 }), place("n5", 2, { solved: 1, asked: 2, passes: 3 })],
            c: [place("count", 2)] } };
/** The same with the numbers another reading brings. */
const another = (change) => { const said = structuredClone(ANSWER); change(said); return said; };
const reset = () => {};
/** One caravan and its page: what it answers to each question, what was asked, how often the page was written. `ms` is the page's clock. */
const caravan = ({ answers = [], open = true } = {}) => {
  const made = { asked: 0, patched: 0, ms: 1_000_000, open, held: false };
  made.emoji = new BuildEmoji({ pace: new PollPace(BuildEmoji.BEAT_MS, { now: () => made.ms }), ask: async () => { made.asked += 1; const said = await (answers.shift() ?? ANSWER); if (said instanceof Error) throw said; return said; } });
  made.doc = new Page('<section id="machine-edge-builds" data-open="pinned"><div class="edge-panel machine-builds"><ul data-machine-legend></ul></div></section><aside></aside>');
  made.classes = [];
  made.doc.documentElement.classList = { contains: (name) => made.classes.includes(name) };
  made.panel = made.doc.hit(".machine-builds");
  made.list = made.doc.hit("[data-machine-legend]");
  made.emoji.bind(made.doc, { open: () => made.open, patch: () => { made.patched += 1; made.draw(); } });
  /** The rows as the drawer writes them: each one anew, as after a change in it. */
  made.draw = (ids = made.ids ?? ["a", "b", "c", "d"]) => {
    made.ids = ids;
    made.list.innerHTML = ids.map((id) => `<li class="ui-legend-item" data-build-id="${id}"><div class="build-line"><button type="button" class="build-pick" data-machine-pick="${id}"><span class="build-text"><span class="build-first"><bdi class="build-name">Build ${id}</bdi></span><span class="build-meta"><span class="build-who">author</span><span class="build-when"><time>since 03:20</time></span></span></span><span class="build-data"></span>${made.emoji.html(id)}</button></div></li>`).join("");
    made.emoji.drawn(made.panel);
  };
  made.opened = () => made.doc.hit("#machine-edge-builds").dispatchEvent({ type: "builds-open" });
  made.row = (id) => made.list.hit(`[data-build-id="${id}"]`);
  return made;
};
/** The same with the answer read and drawn. */
const ready = async (options) => { const made = caravan(options); made.draw(); await settle(); return made; };
const marks = (el) => el.querySelectorAll(".nm-mark").map((one) => one.textContent + (one.classes.includes("is-site") ? " grey" : ""));
// ---- the window
const tip = (made) => made.doc.body.querySelector(".build-emoji-tip");
const mark = (made, id, nomination) => made.row(id).hit(`.nm-mark[data-nomination="${nomination}"]`);
const over = (made, target, more = {}) => made.doc.fire("pointerover", { target, pointerType: "mouse", buttons: 0, ...more });
const lines = (made) => tip(made)?.querySelectorAll("tbody tr").map((tr) => (tr.classes.includes("is-on") ? "→ " : "") + tr.children.map((td) => seen(td) || "·").join(" | ")) ?? null;
const about = (made) => tip(made)?.dataset.tId ?? "";
/** The list drawn anew under the keyboard, as Chrome does it: it tells that the keyboard has left with the row that is taken off, and the drawer gives it to the new row at once. */
const underKeys = async (made, id) => { made.doc.fire("focusout", { target: made.row(id).hit(".build-pick"), relatedTarget: null }); made.draw(); made.row(id).hit(".build-pick").focus(); await settle(); };
const keyed = (made, key) => made.doc.told("keydown", { target: made.doc.activeElement, key }).prevented;
"""

PINS = [
    # ---- what is asked, and when
    ("asked", "const made = caravan({ open: false }); made.draw(); const shut = made.asked; made.open = true; made.opened(); await settle(); const opened = [made.asked, made.patched]; made.draw(); made.ms += 59_000; made.draw(); made.opened(); await settle(); const soon = made.asked;"
     " made.ms += 1_000; made.draw(); await settle(); const minute = made.asked; made.open = false; made.ms += 600_000; made.draw(); await settle();", "[shut, opened, soon, minute, made.asked]",
     [0, [1, 1], 1, 2, 2], "a shut drawer asks nothing; one that is opened asks at once, and then once a minute at the most, however often it is drawn and opened"),
    ("fails", "const made = await ready({ answers: [ANSWER, new Error('Failed to fetch'), another((said) => { said.builds.a = [place('logic', 1)]; })] }); const first = marks(made.row('a')); made.ms += 60_000; made.draw(); await settle(); const kept = [marks(made.row('a')), made.patched];"
     " made.ms += 30_000; made.draw(); await settle(); const soon = made.asked; made.ms += 30_000; made.draw(); await settle();", "[first, kept, soon, made.asked, marks(made.row('a'))]",
     [["🧠", "🧮", "🎨 grey"], [["🧠", "🧮", "🎨 grey"], 1], 2, 3, ["🧩"]], "where the caravan does not answer, the emoji stay as they were, nothing is written, and the next minute asks again"),
    ("never", "const made = await ready({ answers: [new Error('no such address')] });", "[made.asked, made.patched, made.list.querySelectorAll('.build-emoji').length]", [1, 0, 0], "a caravan of a release before knows no such address: the drawer is as it was there"),
    ("slow", "let answer; const made = caravan({ answers: [new Promise((done) => { answer = done; })] }); made.draw(); made.ms += 120_000; made.draw(); made.draw(); await settle(); const waits = [made.asked, made.patched]; made.open = false; answer(ANSWER); await settle();",
     "[waits, made.asked, made.patched, marks(made.row('a')).length]", [[1, 0], 1, 1, 3], "one question at a time; an answer that comes after the drawer was shut is there when it is opened again"),
    # ---- the row
    ("row", "const made = await ready();", "['a', 'b', 'c', 'd', 'nobody'].map((id) => [...parse(made.emoji.html(id))].map((el) => [marks(el), el.getAttribute('title'), el.dataset.tId]))",
     [[[["🧠", "🧮", "🎨 grey"], "", "a"]], [[["🧩"], "", "b"]], [], [], []], "an emoji for every first place, grey by the numbers of a site; a second place alone shows none, and over the emoji the row's own hint is silent"),
    ("no_i", "const made = await ready();", "/<i\\b/.test(made.emoji.html('a') + made.emoji.html('b'))", False, "no <i> in it: the drawer paints every <i> of a working build as its state"),
    ("words", "const made = await ready(); const en = ['a', 'b', 'c', 'd'].map((id) => made.emoji.said(id)); await setLang('ru'); const ru = made.emoji.said('a'); await setLang('en');", "[...en, ru]",
     ["1st place: Overall intelligence, Arithmetic, Frontend. 2nd place: Logic", "1st place: Logic. 2nd place: Sewing <b>", "", "", "1-е место: Умнее в целом, Счёт, Фронт. 2-е место: Логика"],
     "whoever hears the row is told the places in words, where the row has emoji"),
    ("gone_category", "const made = await ready({ answers: [another((said) => { said.nominations = said.nominations.filter((n) => n.id !== 'count'); })] });", "[marks(made.row('a')), made.emoji.said('a')]",
     [["🧠", "🎨 grey"], "1st place: Overall intelligence, Frontend. 2nd place: Logic"], "a place in a category the answer does not name is not told"),
    ("many", "const all = Array.from({ length: 14 }, (_, i) => 'n' + i); const made = await ready({ answers: [{ ok: true, nominations: all.map((id) => N(id, '🪡', true, 3, id)), builds: { a: all.map((id) => place(id, 1)) } }] });",
     "[marks(made.row('a')).length, made.row('a').hit('.build-emoji-more').textContent]", [12, "+2"], "twelve at the most stand in a row, the others are a number"),
    # ---- how many have room
    ("count", "const need = [18, 39, 60, 81], count = (room, more = [18, 17, 16, 0]) => BuildEmoji.count({ need, more, room }), two = [19, 19, 18, 17];", "[count(200), count(81), count(80.9), count(76), count(75.9), count(35), count(0), count(-40), count(200, two), count(97.9, two), BuildEmoji.count({ need: [18], more: [0], room: 2 })]",
     [4, 4, 3, 3, 2, 1, 1, 1, 4, 3, 1], "all where they have room; else as many as stand there with the number of the others, and one at the least"),
    ("measured", "const made = await ready(); const read = []; made.doc.placed = (el) => { read.push(el); return { left: 0, right: 0, top: 0, bottom: 0, width: 0 }; }; const times = () => read.splice(0).filter((el) => el.classes.includes('build-emoji')).map((el) => el.dataset.tId);"
     " made.draw(); const drawn = times(); for (let i = 0; i < 40; i++) made.emoji.drawn(made.panel); const still = times(); made.row('b').setAttribute('hidden', ''); made.draw = null; BuildEmoji.anew(made.row('a')); BuildEmoji.anew(made.row('c')); BuildEmoji.anew(made.row('b')); made.emoji.drawn(made.panel); const grown = times();"
     " made.row('b').removeAttribute('hidden'); made.emoji.drawn(made.panel); const shown = times(); made.emoji.resized(400); const wide = times(); made.emoji.resized(400);", "[drawn, still, grown, shown, wide, times(), read.length]",
     [["a", "b"], [], ["a"], ["b"], ["a", "b"], [], 0], "a row with emoji is measured once: when it is drawn, when its time has grown, when it comes back on the page and when the drawer is of another width; one without emoji never"),
    ("fitted", "const made = await ready(); const at = { '🧠': 100, '🧮': 121, '🎨': 142 }, wide = { '+1': 12.8, '+2': 14.3, '+3': 14.6 }; let time = 118; const numbers = (el) => el.classes.includes('build-emoji-more') || el.parentElement?.classes.includes('build-emoji-more');"
     " made.doc.placed = (el) => el.classes.includes('build-emoji') ? { left: 100, right: 180, top: 30, bottom: 48, width: 80 } : el.classes.includes('nm-mark') ? { left: at[el.textContent], right: at[el.textContent] + 18, top: 30, bottom: 48 }"
     " : numbers(el) ? { left: 163, right: 163 + (wide[el.textContent] ?? 0), top: 30, bottom: 48 } : el.classes.includes('build-name') ? { left: 0, right: 400, top: 10, bottom: 30 } : el.tag === 'time' ? { left: 60, right: time, top: 28, bottom: 46 } : { left: 0, right: 50, top: 28, bottom: 46 };"
     " const stands = (right) => { time = right; made.draw(); return seen(made.row('a').hit('.build-emoji')); };",
     "[stands(118), made.row('a').querySelectorAll('.nm-mark').map((one) => one.hidden), stands(119), stands(113), stands(113.1), made.row('a').hit('.build-emoji-more').children.length]",
     ["🧠 🧮 +1", [False, False, True], "🧠 +2", "🧠 🧮 🎨", "🧠 🧮 +1", 0],
     "beside the time stand as many as have room 7 px off it with the very number of the others: a «+1» is narrower than a «+2»; the name on the line above takes no room"),
    # ---- who tells of a drawing: the drawer, once its rows stand where they stay and the keyboard is back
    ("told", r"""const { MachineBuildsPanel } = await import("../static/js/machine-builds-panel.js"), { BUILD_EMOJI } = await import("../static/js/build-emoji.js"); const made = caravan(), told = [];
     made.panel.innerHTML = MachineBuildsPanel.head({ id: "box" }, { cells: 2, running: 0 }, "Builds") + "<ul data-machine-legend></ul>"; const list = made.doc.hit("[data-machine-legend]");
     const row = (id, words = id) => ({ key: id, itemAttrs: `data-build-search="${words}"`, html: `<button type="button" data-machine-pick="${id}">${words}</button>` }), fold = { key: "fold", html: '<button type="button" data-build-fold="g"><i data-build-count>2</i></button>' };
     const head = { node: { id: "box" }, band: { counts: () => ({ cells: 2, running: 0 }) }, map: {} }, drawer = { focused: (_, el) => el.dataset.machinePick, resume: (_, id) => made.doc.hit(`[data-machine-pick="${id}"]`).focus() };
     const drawn = (...rows) => MachineBuildsPanel.update(list, [fold, ...rows], made.doc.body, head, drawer), shown = () => list.querySelectorAll("[data-machine-pick]").filter((el) => !el.closest("[hidden]")).map((el) => el.textContent);
     MachineBuildsPanel.bind(made.doc); BUILD_EMOJI.drawn = (panel) => told.push([panel === made.panel, shown(), made.doc.activeElement.textContent]);
     drawn(row("a"), row("b")); made.doc.hit('[data-machine-pick="b"]').focus(); drawn(row("a"), row("b")); drawn(row("a"), row("b", "other")); made.doc.type(".build-search input", "oth"); made.doc.press("[data-build-fold]"); MachineBuildsPanel.settled(made.doc); const all = told.splice(0); MachineBuildsPanel.settled({}); delete BUILD_EMOJI.drawn;""",
     "[...all.map(([same, rows, keyboard]) => [same, rows.join(), keyboard.length > 9 ? 'page' : keyboard]), told[0][0]]",
     [[True, "a,b", "page"], [True, "a,b", "b"], [True, "a,other", "other"], [True, "other", ""], [True, "other", ""], [True, "other", ""], False],
     "the list drawn, the list that stays as it is, a row written anew under the keyboard, the search, a group folded and the whole page drawn: each time the emoji hear of it, when all is in its place"),
    # ---- the window: what is in it
    ("window", "const made = await ready(); over(made, mark(made, 'a', 'count'));", "[about(made), seen(tip(made).children[0]), seen(tip(made).children[1]), lines(made), seen(tip(made).hit('small'))]",
     ["a", "Build a", "Among the best in 4 categories", ["1 | 🧠 | Overall intelligence | 19 of 20 | 9", "→ · | 🧮 | Arithmetic | 21 of 21 | 16", "· | 🎨 | Frontend | 61 | 5", "2 | 🧩 | Logic | 19 of 20 | 9"],
      "Colour emoji: checked on our tasks. Grey: scores from other sites."], "the window names the build and all its places, the best first, a place once, and the row of the emoji under the mouse stands out"),
    ("loops", "const made = await ready({ answers: [another((said) => { said.builds.a[1].passes = 3; })] }); over(made, mark(made, 'a', 'all')); const own = [seen(tip(made).children[0]), lines(made)[1]]; over(made, mark(made, 'b', 'logic'));",
     "[own, seen(tip(made).children[0]), lines(made), tip(made).querySelector('small')]", [["Build a", "· | 🧮 | Arithmetic loop × 3 | 21 of 21 | 16"], "Build b loop × 3", ["→ 1 | 🧩 | Logic | 8.7 points | 9", "2 | 🪡 | Sewing <b> | 1 of 2 | 4"], None],
     "a loop that has all the places stands by the name, else by its own; the judges' mean is the result where they gave one; without the numbers of a site nothing is said of grey"),
    ("room", "const made = await ready(); let at = {}; made.doc.placed = (el) => el.classes.includes('build-emoji') ? { left: at.left, right: at.left + 60, top: at.top, bottom: at.top + 18 } : el.classes.includes('edge-panel') ? { left: 700, right: 1165, top: 0, bottom: at.floor ?? 800 } : el.classes.includes('build-emoji-tip') ? { left: 0, right: 300, top: 0, bottom: 200 } : { left: 0, right: 0, top: 0, bottom: 0 };"
     " const stands = (left, top, floor) => { at = { left, top, floor }; over(made, null); over(made, mark(made, 'a', 'all')); return [tip(made).style.left, tip(made).style.top]; };",
     "[stands(1000, 300), stands(1000, 567), stands(1000, 568), stands(1000, 400, 600), stands(720, 300), tip(made).style.maxWidth, (made.doc.documentElement.clientHeight = 300, stands(1000, 150))]",
     [["857px", "325px"], ["857px", "592px"], ["857px", "361px"], ["857px", "193px"], ["720px", "325px"], "400px", ["857px", "92px"]],
     "under the emoji, 7 px off them; over them where 8 px of air under it have no room, in the window or in the drawer; inside the drawer from side to side; in a window too low for either it is whole in it"),
    ("languages", "const made = await ready(); const all = {}; for (const lang of ['ru', 'de', 'es', 'zh', 'ar', 'en']) { await setLang(lang); made.draw(); over(made, mark(made, 'b', 'logic')); all[lang] = [seen(tip(made).children[1]), seen(tip(made).hit('thead'))]; over(made, null); }", "all",
     {"ru": ["Среди лучших в 2 номинациях", "результат участников"], "de": ["Unter den Besten in 2 Kategorien", "Ergebnis Teilnehmer"], "es": ["Entre los mejores en 2 categorías", "resultado participantes"],
      "zh": ["在 2 个类别中名列前茅", "成绩 参评模型"], "ar": ["ضمن الأفضل في فئتين", "النتيجة المشاركون"], "en": ["Among the best in 2 categories", "result participants"]}, "six languages"),
    # ---- what opens it and what shuts it
    ("walk", "const made = await ready(); over(made, mark(made, 'a', 'all')); const first = tip(made); over(made, mark(made, 'a', 'front')); const same = [tip(made) === first, lines(made).findIndex((line) => line.startsWith('→'))]; over(made, made.row('a').hit('.build-emoji')); const between = lines(made).some((line) => line.startsWith('→'));"
     " over(made, mark(made, 'b', 'logic')); const next = about(made); over(made, made.row('b').hit('.build-name'));", "[same, between, next, about(made)]", [[True, 2], False, "b", ""], "along the emoji of one row the window stays and its bright line moves; the next row has its own; off the emoji it is gone"),
    ("out", "const made = await ready(); over(made, mark(made, 'a', 'all')); made.doc.fire('pointerout', { target: mark(made, 'a', 'all'), pointerType: 'mouse', relatedTarget: null });", "about(made)", "", "the mouse leaves the window of the browser: it is gone"),
    ("redrawn", "const made = await ready(); over(made, mark(made, 'a', 'count')); const first = tip(made), was = mark(made, 'a', 'count'); const line = () => tip(made).hit('tbody tr'), stood = line(); made.draw(); const still = line() === stood; made.emoji.take(another((said) => { said.builds.a[1].solved = 20; })); made.draw();", "[still, line() === stood, tip(made) === first, first.onTop, mark(made, 'a', 'count') === was, lines(made)[1]]",
     [True, False, True, True, False, "→ · | 🧮 | Arithmetic | 20 of 21 | 16"], "the list is drawn anew under it: the window is the same one, on the same line, with the new numbers; where nothing in it has changed nothing of it is written"),
    ("row_gone", "const shuts = async (change) => { const made = await ready(); over(made, mark(made, 'a', 'count')); change(made); return about(made); };",
     "[await shuts((made) => made.draw(['b', 'c'])), await shuts((made) => { made.row('a').setAttribute('hidden', ''); made.emoji.drawn(made.panel); }), await shuts((made) => { made.emoji.take(another((said) => { said.builds.a = [place('all', 2)]; })); made.draw(); }), await shuts((made) => { made.open = false; made.draw(); }), await shuts((made) => made.draw())]",
     ["", "", "", "", "a"], "it goes with its row: taken off the list, put away by the search, without a first place any more, or shut with the drawer"),
    ("held", "const made = await ready(); over(made, mark(made, 'a', 'count')); made.emoji.take(another((said) => { said.builds.a = [place('all', 2)]; })); made.emoji.resized(900); const shut = about(made); over(made, mark(made, 'a', 'all'));",
     "[shut, about(made), marks(made.row('a')).length]", ["", "", 3], "the answer came while somebody holds a row, and the list is not drawn yet: over the emoji of a build that has no first place any more there is no window"),
    ("escape", "const made = await ready(), under = []; made.doc.addEventListener('keydown', (event) => under.push(event.key), true); over(made, mark(made, 'a', 'all')); const first = [keyed(made, 'Escape'), under.length], gone = about(made), second = [keyed(made, 'Escape'), under.length]; made.draw(); over(made, mark(made, 'a', 'all')); const stays = about(made); over(made, made.doc.hit('aside')); over(made, mark(made, 'a', 'all'));", "[first, gone, second, stays, about(made)]",
     [[True, 0], "", [False, 1], "", "a"], "the first Escape is the window's and nobody else hears it, the next is the drawer's; put away, it comes back when the mouse comes back and not by a drawing"),
    ("scrolls", "const made = await ready(); let top = 100; made.doc.placed = () => ({ left: 10, right: 60, top, bottom: top + 18, width: 50 }); over(made, mark(made, 'a', 'all')); made.doc.fire('scroll', { target: made.list }); const own = about(made); top = 80; made.doc.fire('scroll', { target: made.list });", "[own, about(made)]",
     ["a", ""], "a scroll that moves the row shuts it; the list that comes back to its place after a drawing moves nothing"),
    ("carried", "const made = await ready(); over(made, mark(made, 'a', 'all')); made.doc.fire('pointermove', { target: made.row('a'), pointerType: 'mouse', buttons: 1 }); const held = about(made); made.classes.push('machine-dragging'); made.doc.fire('pointermove', { target: made.row('a'), pointerType: 'mouse', buttons: 1 }); const taken = about(made); over(made, mark(made, 'a', 'all'), { buttons: 1 });",
     "[held, taken, about(made)]", ["a", "", ""], "the row in the hand is carried: the window goes, and none comes while it is carried"),
    # ---- the keyboard
    ("keys", "const made = await ready(); made.doc.keys = true; made.row('a').hit('.build-pick').focus(); const first = [about(made), lines(made).some((line) => line.startsWith('→'))]; made.row('c').hit('.build-pick').focus(); const none = about(made); made.row('b').hit('.build-pick').focus(); const next = about(made); made.doc.hit('aside').focus(); const left = about(made);"
     " made.doc.keys = false; made.row('a').hit('.build-pick').focus();", "[first, none, next, left, about(made)]", [["a", False], "", "b", "", ""], "the keyboard on a row with emoji opens it, without a bright line; a row pressed with the mouse has the keyboard too, and opens nothing"),
    ("keys_drawn", "const made = await ready(); made.doc.keys = true; made.row('a').hit('.build-pick').focus(); const first = tip(made); await underKeys(made, 'a'); const same = tip(made) === first; keyed(made, 'Escape'); await underKeys(made, 'a'); const shut = about(made); made.row('b').hit('.build-pick').focus(); made.row('a').hit('.build-pick').focus();",
     "[same, shut, about(made)]", [True, "", "a"], "a drawing gives the keyboard back to the row: the window stays, and one put away stays away until the keyboard comes there again"),
    ("keys_scroll", "const made = await ready(); let top = 100; made.doc.placed = (el) => (el.dataset?.machineLegend !== undefined ? { left: 0, right: 400, top: 0, bottom: 300 } : { left: 10, right: 60, top, bottom: top + 18, width: 50 }); made.doc.keys = true; made.row('a').hit('.build-pick').focus(); top = 60; made.doc.fire('scroll', { target: made.list }); const brought = about(made); top = -40; made.doc.fire('scroll', { target: made.list });",
     "[brought, about(made)]", ["a", ""], "the list scrolls to the row the keyboard came to: the window goes along, and away with the row that is scrolled out of sight"),
    # ---- a finger
    ("finger", "const made = await ready(); const pressed = []; made.doc.addEventListener('click', (event) => pressed.push(event.target.textContent)); const touch = (target, pointerType = 'touch') => { over(made, target, { pointerType }); made.doc.fire('pointerdown', { target, pointerType }); const said = made.doc.told('click', { target }); return [about(made), said.prevented, pressed.length]; };"
     " const on = touch(mark(made, 'a', 'count')), line = lines(made)[1], next = touch(mark(made, 'b', 'logic')), name = touch(made.row('b').hit('.build-name')), mouse = touch(mark(made, 'a', 'all'), 'mouse');", "[on, line, next, name, mouse]",
     [["a", True, 0], "→ · | 🧮 | Arithmetic | 21 of 21 | 16", ["b", True, 0], ["", False, 1], ["a", False, 2]], "a finger on the emoji opens the window and does not choose the build; beside them it shuts the window and does what it always did, and so does a press of the mouse"),
    ("finger_again", "const made = await ready(); const touch = (id, nomination) => { const target = mark(made, id, nomination); made.doc.fire('pointerdown', { target, pointerType: 'touch' }); made.doc.told('click', { target }); return about(made); }; const first = touch('a', 'count'); keyed(made, 'Escape'); const shut = about(made), again = touch('a', 'count'), next = touch('b', 'logic');",
     "[first, shut, again, next, touch('a', 'all')]", ["a", "", "a", "b", "a"], "a window opened by a finger and put away by Escape comes back by the next touch"),
    ("no_panel", "const made = await ready(); made.open = false; made.emoji.drawn(null); made.emoji.resized(401);", "made.asked", 1, "the list tells of another width after the drawer has gone from the page: nothing is measured"),
]

if __name__ == "__main__":
    raise SystemExit(run("emoji of the builds", ".tmp_build_emoji.mjs", PREAMBLE, [(pid, setup, expr, json.dumps(want), said) for pid, setup, expr, want, said in PINS]))
