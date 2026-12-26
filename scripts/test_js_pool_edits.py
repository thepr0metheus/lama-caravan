#!/usr/bin/env python3
"""Snapshot of static/js/pool-edits.js — an edit of a pool is made from what the page shows, and says so (issue #762).

Another window, another person, an agent and the report of a machine change the pools too, and an old window used to write its whole
pool over what had come since, without a word. Pinned by value, against a controller that keeps a version of its pool as the real one does:
an edit says the version it was made from; refused as made from an older one, it is made once more on the board that came with the refusal,
and the person is told; refused twice, or where it can be made no more — the pool or the row is gone, the row leads elsewhere, the rows
stand in another order —, nothing is saved, the person is told that, and the page draws what there is. A refusal of any other kind is said
in its own words and never made again. One edit is on its way at a time, and the next is made from the answer to it: a page is not refused
by its own. A page left with an edit in that line, or with one that has no answer for long, is asked about by the browser: it would be lost.

Run: python3 scripts/test_js_pool_edits.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const load = (name) => import(pathToFileURL(`${process.env.JS_ROOT}/${name}`).href);
const { PoolEdits } = await load("pool-edits.js");
const st = await load("state.js");
const { setLang } = await load("i18n.js");
const { ApiRefusal } = await load("utils.js");
setLang("en");
// The controller: one pool with a version of what it holds. `meanwhile` — what another hand does to it before the next request is read;
// `refuse` — the next answers that are refusals of its own; `there` — the models of the machine that are on the board, each with its assemblies; `way` — what its
// answers wait for.
let held, version, meanwhile, refuse, there, sent, said, drawn, way, clock;
const board = () => ({ pools: held ? [{ ...held, steps: held.steps.map((row) => ({ ...row })), revision: `v${version}` }] : [],
  routers: [{ outputs: Object.keys(there).map((id) => ({ id, upstreamType: "machine", hostId: "hotel", upstreamModel: id.slice(3) })) }],
  nodes: [{ id: "hotel", entryModels: Object.entries(there).map(([id, cells]) => ({ id: id.slice(3), copies: cells.map((cell) => ({ id: cell })) })) }] });
const other = (change) => { change(held); version += 1; };
const controller = async (path, options) => {
  const body = JSON.parse(options.body);
  sent.push([path, body]);
  if (sent.length > 20) throw new Error("the edits have no end");
  await way;
  meanwhile.shift()?.();
  if (refuse.length) { const words = refuse.shift(); throw new ApiRefusal({ status: 400, statusText: "Bad Request" }, words.error ? words : { error: words }); }
  if (body.revision && body.revision !== board().pools[0]?.revision) {
    throw Object.assign(new Error("changed since this page read them"), { status: 409, data: { stale: true, topology: board() } });
  }
  other((pool) => { if (body.name) pool.name = body.name; if (body.steps) pool.steps = body.steps.map((id) => pool.steps.find((row) => row.id === id));
    if (body.rowId) { const at = pool.steps.findIndex((row) => row.id === body.rowId); pool.steps[at] = { id: body.rowId, ...body.target }; } });
  return { ok: true, topology: board() };
};
// The page: what it knows is the newest topology it was given, and `read` brings its pools up to that.
const page = () => {
  let pools = [];
  const edits = new PoolEdits({ call: controller, notify: (words) => said.push(words), read: () => { ({ pools } = st.topology); },
    apply: (top) => { if (top) st.setTopology(top); drawn.push(st.topology.pools.map((pool) => `${pool.name}: ${pool.steps.map((row) => row.id).join(" ")}`).join()); },
    stored: (id) => pools.find((pool) => pool.id === id) || null, now: () => clock });
  return { edits, name: (name) => edits.pool("std", "/save", (pool) => PoolEdits.from(pool, { name })) };
};
const row = (id, output, more = {}) => ({ id, kind: "output", output, ...more });
const reset = () => {
  held = { id: "std", name: "Standart", steps: [row("r1", "mm:a"), row("r2", "mm:b"), row("r3", "mm:c")] };
  version = 1; meanwhile = []; refuse = []; there = { "mm:a": ["c1"], "mm:b": ["c2", "c3"], "mm:c": ["c4"], "mm:x": ["c5"] }; sent = []; said = []; drawn = []; way = null; clock = 0;
  st.setTopology(board());
};
// The answers held until the returned word; and a beat, in which what was sent is under way.
const slow = () => { let go; way = new Promise((answer) => { go = answer; }); return go; };
const beat = () => new Promise((next) => setImmediate(next));
// The person leaves the page: whether the browser is told to ask first. `hands` — the page's carriers.
const leaver = (edits, hands = []) => { const heard = []; edits.askBeforeLeaving({ addEventListener: (type, hear) => { if (type === "beforeunload") heard.push(hear); } }, hands);
  return () => { let asks = 0; heard.forEach((hear) => hear({ preventDefault: () => { asks += 1; } })); return asks; }; };
const outcome = (answer) => [!!answer, sent.map(([path, body]) => [path, body.name ?? "", body.revision ?? ""]), said, drawn];
"""

AGAIN = "The board was changed in another tab or window. Your change was made on the latest version."
NOT_SAVED = "The board was changed in another tab or window. Your change was not saved: the page shows what there is now."


def J(value):
    return json.dumps(value, ensure_ascii=False)


PINS = [
    ("an_edit_says_the_version_it_was_made_from", "",
     'outcome(await page().name("Night"))',
     J([True, [["/save", "Night", "v1"]], [], ["Night: r1 r2 r3"]]),
     "правка называет версию пула, с которой сделана; ответ контроллера нарисован, слов нет"),
    ("refused_as_stale_it_is_made_again_on_the_board_that_came_with_the_refusal",
     'meanwhile = [() => other((pool) => { pool.steps.reverse(); })];',
     'outcome(await page().name("Night"))',
     J([True, [["/save", "Night", "v1"], ["/save", "Night", "v2"]], [AGAIN], ["Night: r3 r2 r1"]]),
     "пул за это время изменили в другом окне: правка сделана ещё раз на доске из отказа, стоят обе, человеку сказано; между отказом и ответом доска "
     "не рисуется — набранное имя не мигает прежним"),
    ("refused_twice_nothing_is_saved_and_it_is_said",
     'meanwhile = [() => other((pool) => { pool.name = "A"; }), () => other((pool) => { pool.name = "B"; })];',
     'outcome(await page().name("Night"))',
     J([False, [["/save", "Night", "v1"], ["/save", "Night", "v2"]], [NOT_SAVED], ["B: r1 r2 r3"]]),
     "отказали и второй раз: правка не сохранена, это сказано словами, нарисовано то, что есть; третьей попытки нет"),
    ("a_pool_that_is_gone",
     "",
     '''await (async () => { const known = page(); st.setTopology({ pools: [] }); const before = outcome(await known.name("Night"));
       reset(); meanwhile = [() => { held = null; }]; const during = outcome(await page().name("Night")); return [before, during]; })()''',
     J([[False, [], [NOT_SAVED], [""]], [False, [["/save", "Night", "v1"]], [NOT_SAVED], [""]]]),
     "пула уже нет — страница узнала об этом раньше правки или из отказа: правка не сохранена, это сказано"),
    ("another_refusal_is_said_in_its_own_words_and_once",
     "",
     '''await (async () => { refuse = ["the name is taken"]; const plain = outcome(await page().name("Night"));
       reset(); meanwhile = [() => other((pool) => { pool.name = "A"; }), () => { refuse = ["the name is taken"]; }]; const later = outcome(await page().name("Night")); return [plain, later]; })()''',
     J([[False, [["/save", "Night", "v1"]], ["the name is taken"], []],
        [False, [["/save", "Night", "v1"], ["/save", "Night", "v2"]], ["the name is taken"], ["A: r1 r2 r3"]]]),
     "отказ другого рода сказан своими словами, и правка не повторяется; negative: без новой доски рисовать нечего, а после «версия старая» страница "
     "рисует доску из того отказа"),
    ("a_refusal_with_a_key_is_said_in_the_readers_language",
     "",
     '''await (async () => { const taken = { error: "a pool named Night exists", key: "poolNameTaken", params: { name: "Night" } }, unknown = { error: "a word of a newer controller", key: "noSuchWords", params: {} };
       try { await setLang("ru"); refuse = [taken, unknown]; const pool = page(); await pool.name("Night"); await pool.name("Night"); return said; } finally { await setLang("en"); } })()''',
     J(["Пул «Night» уже есть. Клиенты зовут пул по имени: дайте этому другое.", "a word of a newer controller"]),
     "отказ, у которого есть ключ слов, сказан на языке страницы (#772); negative: слов под этим ключом у страницы нет — сказано то, что пришло"),
    ("nothing_to_change_is_neither_sent_nor_said",
     "",
     '''await (async () => { const same = (known) => known.edits.pool("std", "/save", (pool) => (pool.name === "Night" ? PoolEdits.NOTHING : PoolEdits.from(pool, { name: "Night" })));
       held.name = "Night"; st.setTopology(board()); const quiet = outcome(await same(page()) === PoolEdits.NOTHING);
       reset(); meanwhile = [() => other((pool) => { pool.name = "Night"; })]; const theirs = outcome(await same(page()) === PoolEdits.NOTHING); return [quiet, theirs]; })()''',
     J([[True, [], [], []], [True, [["/save", "Night", "v1"]], [], ["Night: r1 r2 r3"]]]),
     "пул уже такой, каким его делает правка: ничего не послано и не сказано, и ответ — «уже так», а не «не сохранено»; то же самое успели сделать в другом окне — "
     "нарисована его доска"),
    ("the_next_edit_is_made_from_the_answer_to_the_last",
     "",
     '''await (async () => { const known = page(), order = [];
       const first = known.name("Night").then(() => order.push("first")), second = known.edits.pool("std", "/save", (pool) => { order.push(`made from ${pool.name}`);
         return PoolEdits.from(pool, { steps: ["r3", "r1", "r2"] }); }).then(() => order.push("second"));
       await Promise.all([second, first]); return [order, sent.map(([, body]) => body.revision), said, drawn.at(-1)]; })()''',
     J([["first", "made from Night", "second"], ["v1", "v2"], [], "Night: r3 r1 r2"]),
     "две правки подряд, вторая сделана до ответа на первую: она ждёт и делается уже из ответа — страница не отказывает сама себе, слов нет"),
    ("a_failure_of_one_does_not_stop_the_next",
     "",
     '''await (async () => { const known = page(); const broken = known.edits.send("/save", () => { throw new Error("a bug"); }).catch((error) => error.message);
       refuse = ["the controller is down"]; const refused = known.name("A"), next = known.name("Night"); return [await broken, !!(await refused), !!(await next), said, held.name]; })()''',
     J(["a bug", False, True, ["the controller is down"], "Night"]),
     "ошибка или отказ одной правки не останавливают следующую"),
    ("a_door_without_a_version",
     "",
     '''[!!(await page().edits.send("/arrange", () => ({}))), sent, said]''',
     J([True, [["/arrange", {}]], []]),
     "дверь, которая меняет один свой факт, спрашивают без версии, в той же очереди"),
    ("a_row_is_edited_while_it_leads_where_it_led",
     "",
     '''await (async () => { const cut = (known, one) => known.edits.row("std", one, "/connect-row", { poolId: "std", rowId: one.id, target: null });
       const theirs = (change) => { reset(); meanwhile = [() => other(change)]; }, drawnRow = () => st.topology.pools[0].steps[1];
       const plain = [!!(await cut(page(), drawnRow())), sent.map(([, body]) => body.revision), said];
       theirs((pool) => { pool.steps.reverse(); }); const moved = [!!(await cut(page(), drawnRow())), sent.map(([, body]) => body.revision), said];
       theirs((pool) => { pool.steps[1].output = "mm:other"; }); const recabled = [!!(await cut(page(), drawnRow())), sent.map(([, body]) => body.revision), said];
       theirs((pool) => { pool.steps.splice(1, 1); }); const gone = [!!(await cut(page(), drawnRow())), sent.map(([, body]) => body.revision), said];
       theirs((pool) => { delete pool.steps[1].output; }); const open = [!!(await cut(page(), drawnRow())), sent.map(([, body]) => body.revision), said];
       return [plain, moved, recabled, gone, open]; })()''',
     J([[True, ["v1"], []], [True, ["v1", "v2"], [AGAIN]], [False, ["v1"], [NOT_SAVED]], [False, ["v1"], [NOT_SAVED]], [False, ["v1"], [NOT_SAVED]]]),
     "правка строки повторяется, пока строка ведёт туда же; negative: её за это время провели к другой модели, убрали или сняли с неё канат — чужая работа "
     "остаётся, сказано, что правка не сохранена"),
    ("a_row_of_an_account_leads_to_an_account_and_a_model",
     "",
     '''await (async () => { const tries = []; for (const [name, theirs] of [["model", "gpt-small"], ["accountId", "another"], ["enabled", false]]) {
         reset(); held.steps[1] = { id: "r2", kind: "account", accountId: "plan", model: "gpt", enabled: true }; st.setTopology(board()); meanwhile = [() => other((pool) => { pool.steps[1][name] = theirs; })];
         tries.push([!!(await page().edits.row("std", st.topology.pools[0].steps[1], "/connect-row", { poolId: "std", rowId: "r2", target: null })), said]); }
       return tries; })()''',
     J([[False, [NOT_SAVED]], [False, [NOT_SAVED]], [True, [AGAIN]]]),
     "строка модели аккаунта ведёт к аккаунту и модели: сменили в другом окне одно из двух — чужая работа остаётся; negative: её там только выключили — правка повторяется"),
    ("a_row_put_onto_a_model_twice_before_the_first_answer",
     "",
     '''await (async () => { const put = (known, output) => known.edits.row("std", st.topology.pools[0].steps[1], "/connect-row", { poolId: "std", rowId: "r2", target: { output } });
       const twice = async () => { const known = page(), first = put(known, "mm:x"), second = put(known, "mm:y"); return [!!(await first), !!(await second), held.steps[1].output, said]; };
       const own = await twice(); reset(); refuse = ["no such model"]; const refused = await twice();
       reset(); meanwhile = [() => {}, () => other((pool) => { pool.steps[1].output = "mm:theirs"; })]; return [own, refused, await twice()]; })()''',
     J([[True, True, "mm:y", []], [False, True, "mm:y", ["no such model"]], [True, False, "mm:theirs", [NOT_SAVED]]]),
     "канат строки провели и тут же перевели на другую модель: вторая правка видит работу своей страницы, а не чужую, слов нет; первую отказали — вторая проходит; "
     "negative: между ними строку перевели в другом окне — чужая работа остаётся"),
    ("what_this_page_put_once_does_not_answer_for_a_row_seen_elsewhere_since",
     "",
     '''await (async () => { const known = page(), put = (target) => known.edits.row("std", st.topology.pools[0].steps[1], "/connect-row", { poolId: "std", rowId: "r2", target });
       const first = !!(await put({ output: "mm:x" })); other((pool) => { pool.steps[1].output = "mm:theirs"; }); st.setTopology(board());
       meanwhile = [() => other((pool) => { pool.steps[1].output = "mm:x"; })]; return [first, !!(await put(null)), held.steps[1].output, said]; })()''',
     J([True, False, "mm:x", [NOT_SAVED]]),
     "страница когда-то провела строку к модели, потом человек видел её у другой модели; пока он снимал канат, строку вернули к той первой — это чужая работа, "
     "прежний канат своей страницы за неё не отвечает"),
    ("a_refused_cable_is_nobody_s_work",
     "",
     '''await (async () => { const known = page(), seen = st.topology.pools[0].steps[1], put = (target) => known.edits.row("std", seen, "/connect-row", { poolId: "std", rowId: "r2", target });
       refuse = ["no such model"]; const first = !!(await put({ output: "mm:x" })); meanwhile = [() => other((pool) => { pool.steps[1].output = "mm:x"; })];
       return [first, !!(await put(null)), held.steps[1].output, said]; })()''',
     J([False, False, "mm:x", ["no such model", NOT_SAVED]]),
     "канат своей страницы отказан, а потом такой же провели в другом окне: это чужая работа, и отказанный за неё не отвечает"),
    ("a_row_is_known_by_where_it_leads_and_not_by_its_number_alone",
     "",
     '''await (async () => { const known = page(), names = (seen) => { const [pool] = st.topology.pools; return known.edits.rows(pool, seen).map((one) => (one.id ? `another ${one.id}` : one)).join(" "); };
       const shown = () => PoolEdits.seen(st.topology.pools[0].steps, st.topology);
       const since = (change) => { reset(); const seen = shown(); other(change); st.setTopology(board()); return names(seen); }, second = (change) => since((pool) => Object.assign(pool.steps[1], change));
       const without_b = (more, output) => since((pool) => { pool.steps[1].output = output; delete there["mm:b"]; Object.assign(there, more); });
       const plan = (change) => { reset(); held.steps[1] = { id: "r2", kind: "account", accountId: "plan", model: "gpt" }; st.setTopology(board()); const seen = shown();
         other((pool) => Object.assign(pool.steps[1], change)); st.setTopology(board()); return names(seen); };
       const said = [since(() => {}), second({ output: "mm:x" }), second({ output: undefined }), second({ kind: "account", output: undefined, accountId: "plan", model: "gpt" }), plan({ model: "gpt-small" }), plan({ accountId: "key" }), plan({ enabled: false }),
         since((pool) => { pool.steps.push(row("r4", "mm:x")); }), without_b({ "mm:new": ["c2", "c3"] }, "mm:new"), without_b({}, "mm:x"), without_b({ "mm:new": ["c9"] }, "mm:new"), without_b({ "mm:new": ["c2"], "mm:other": ["c3"] }, "mm:new")];
       reset(); const seen = shown(); await known.edits.row("std", seen[1], "/connect-row", { poolId: "std", rowId: "r2", target: { output: "mm:x" } }); return [...said, names(seen)]; })()''',
     J(["r1 r2 r3", "r1 another r2 r3", "r1 another r2 r3", "r1 another r2 r3", "r1 another r2 r3", "r1 another r2 r3", "r1 r2 r3", "r1 r2 r3 r4", "r1 r2 r3", "r1 another r2 r3", "r1 another r2 r3", "r1 another r2 r3", "r1 r2 r3"]),
     "номер убранной строки достаётся следующей новой: строка, которая ведёт к другой модели, — другая, хотя номер тот же, и тогда, когда прежняя модель удалена (#772), а на её месте "
     "другая, прежняя или новая, или одна из её сборок; negative: её только выключили, модель переименовала машина (прежней на доске нет, сборки те же) или канат провела сама эта "
     "страница — строка та же"),
    ("a_page_is_left_with_an_edit_that_would_be_lost",
     "",
     '''await (async () => { const known = page(), leaves = leaver(known.edits), none = leaves(), at = (ms) => { clock = ms; return leaves(); };
       let go = slow(); const lone = known.name("A"); await beat(); const alone = [leaves(), at(1000), at(1001)]; go(); await lone; alone.push(leaves());
       clock = 5000; go = slow(); const first = known.name("B"), second = known.name("C"); await beat(); const two = [leaves()]; clock = 8000; go(); await first; go = slow(); await beat();
       two.push(leaves(), at(9000), at(9001)); go(); await second; two.push(leaves()); return [none, alone, two, held.name]; })()''',
     J([0, [0, 0, 1, 0], [1, 0, 0, 1, 0], "C"]),
     "со страницы уходят: правка ждёт очереди или единственная без ответа дольше 1 с — браузеру велено спросить; negative: правок нет, одна свежая (её запрос уже ушёл), "
     "ответ пришёл — вопроса нет; дождалась очереди — её запрос ушёл только сейчас, и её секунда идёт с него"),
    ("an_edit_made_again_has_a_second_of_its_own",
     "",
     '''await (async () => { const known = page(), leaves = leaver(known.edits); let go = slow(), next; clock = 10;
       meanwhile = [() => { other((pool) => { pool.name = "X"; }); clock = 2000; next = slow(); }]; const edit = known.name("Night"); await beat(); go(); await beat();
       const again = [sent.length, leaves()]; clock = 3001; again.push(leaves()); next(); await edit; return [again, leaves(), held.name]; })()''',
     J([[2, 0, 1], 0, "Night"]),
     "«версия старая» пришла, и правка ушла второй раз: её секунда идёт со второго запроса"),
    ("an_edit_that_ended_in_any_way_is_asked_about_no_more",
     "",
     '''await (async () => { const seen = [], broken = () => { throw new TypeError("Failed to fetch"); }, bug = () => { throw new Error("a bug"); };
       const end = async (before, make = (pool) => PoolEdits.from(pool, { name: "A" })) => { reset(); before(); const known = page(), leaves = leaver(known.edits), go = slow();
         const under = [known.edits.pool("std", "/save", make).catch(() => null), known.name("B")]; await beat(); const during = leaves(); go(); await Promise.all(under); seen.push([during, leaves(), held?.name ?? "gone"]); };
       await end(() => {}); await end(() => { refuse = ["the name is taken"]; });
       await end(() => { meanwhile = [() => other((pool) => { pool.name = "X"; }), () => other((pool) => { pool.name = "Y"; })]; });
       await end(() => { meanwhile = [broken]; }); await end(() => {}, () => PoolEdits.NOTHING); await end(() => {}, () => null); await end(() => {}, bug); return seen; })()''',
     J([[1, 0, "B"]] * 4 + [[0, 0, "B"]] * 3),
     "чем бы ни кончилась правка — ответом, отказом, двумя отказами «версия старая», обрывом связи, «уже так», «сделать нельзя» или ошибкой в коде, — после неё и следующей за ней вопроса нет; "
     "negative: последние три никуда не ушли, и под вопросом осталась бы одна свежая"),
    ("what_the_hand_holds_back_is_sent_before_the_page_is_left",
     "",
     '''await (async () => { const known = page(), hand = (name, waits = false) => ({ leave: () => { if (name) known.name(name); return waits; } });
       const seen = [], left = async (...hands) => { reset(); const asked = leaver(known.edits, hands)(); await beat(); await beat(); seen.push([asked, sent.map(([, body]) => body.name)]); };
       await left(hand(""), hand("")); await left(hand("A"), hand("")); await left(hand("A"), hand("B")); await left(hand("", true), hand("")); await left(hand("", true), hand("B")); return seen; })()''',
     J([[0, []], [0, ["A"]], [1, ["A", "B"]], [1, []], [1, ["B"]]]),
     "порядок, который рука держит у себя, уходит до счёта: один вопроса не вызывает, два — уже очередь; порядок ждёт в самой руке ответа на прежний — вопрос есть, "
     "и вторую руку страница спрашивает всё равно; negative: руки пусты — вопроса нет"),
    ("the_order_a_person_left_the_rows_in",
     "",
     '''[["a b c", "b a c", "a b c"], ["a b c d", "c a b", "a b c"], ["x a b c", "c a b", "a b c"], ["a c", "c a b", "a b c"], ["b a c", "b a c", "a b c"], ["a b c", "a b c", "a b c"],
       ["c a b", "b a c", "a b c"], ["a c", "b a c", "a b c"], ["a b c", "c b", "a b c"]].map((said) => { const [now, ids, from] = said.map((order) => order.split(" ")); return PoolEdits.carried(now, ids, from)?.join(" ") ?? null; })''',
     J(["b a c", "c a b d", "x c a b", "c a", "b a c", "a b c", None, None, "a c b"]),
     "порядок, в котором человек оставил строки, ложится на строки пула: чужая новая держит своё место, убранная не возвращается, тот же порядок — без перемен; "
     "negative: остальные строки уже стоят иначе или перенесённой строки нет — правку сделать нельзя"),
]


if __name__ == "__main__":
    raise SystemExit(run("js pool edits", "_js_pool_edits_probe.mjs", PREAMBLE, PINS))
