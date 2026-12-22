#!/usr/bin/env python3
"""Actual engine-id-grid.js: one grid of every engine ID a build can run by, for the build window of a machine's page and the «Engine ID»
field of a saved build's settings (issue #720, the owner's variant Б of 19.12.2026), by value.

The grid offers every engine ID with an engine and refuses none of them by the model's file: the IDs the model is marked for stand first
(seen working, then said), the ones on the machine next. An engine is one tile with all its IDs in it (issue #748), in the place of its first
one, the newest version first. A search and three filters — all, marked, on this machine — with how many IDs each shows; a star on each ID sets
the mark or takes it off (model-fits.js, POST /api/model-fits); a filter that shows nothing says so, with the way back to all of them, and the
machine's filter with the way to the Engines page. What is pinned, on the real module: the IDs and their facts (the engine, the version, the mark,
whether the version is on the machine, the words a search finds it by), how an engine nobody knows is named, the tiles and their order, the counts,
which IDs each filter draws and which the search hides — the drawing and the filter in place of a typed word ask one rule —, the star (an admin's
press; a viewer's sign; none for a build with no model), the toolbar, the empty states, the presses of the toolbar and «Show all», and the search
typed in place. What a tile says is test_js_engine_step.py's and test_js_cell_settings.py's, page by page.

Run: python3 scripts/test_js_engine_id_grid.py
"""
import os
from pathlib import Path
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args
ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
globalThis.__stubReturns = { "utils.escapeHtml": (x) => String(x ?? "").replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;") };
const { IconSnapshot } = await import("./_icon_snapshot.mjs");
IconSnapshot.useNames();
const { EngineIdGrid } = await import("../static/js/engine-id-grid.js");
const { setTopology } = await import("../static/js/state.js");
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
const words = (key, vars = {}) => `<${key}${Object.entries(vars).map(([k, v]) => ` ${k}=${v}`).join("")}>`;
const RUNNERS = [
  { id: "llama-server", icon: "🦙", labelKey: "runnerLlama" },
  { id: "basalt", icon: "🌋", labelKey: "runnerBasalt" },
  { id: "polystrata", words: { name: { en: "PolyStrata" } } },
];
const IDS = [
  { number: "E1", name: null, engine: "llama-server", resolvedVersion: "v1.1.1", missingMachines: [] },
  { number: "E2", name: "probe", engine: "llama-server", resolvedVersion: "v1.1.0", missingMachines: [{ hostId: "box", name: "Box" }] },
  { number: "E3", name: null, engine: "basalt", resolvedVersion: "0.8.0", missingMachines: [] },
  { number: "E4", name: null, engine: null, resolvedVersion: null, missingMachines: [] },
  { number: "E5", name: null, engine: "polystrata", resolvedVersion: "v0.2.20-poly.15", missingMachines: [] },
  { number: "E6", name: null, engine: "basalt", resolvedVersion: null, missingMachines: [] },
];
const MARKS = { E3: { source: "auto", at: 1797552000 }, E5: { source: "manual", at: null } };
const cards = EngineIdGrid.cards(IDS, { marks: MARKS, host: "box", runners: RUNNERS, words, language: "en" });
const byKey = (key, list = cards) => list.find((card) => card.key === key);

pin("карточки: айдишники с движком — запускавшиеся, отмеченные, на машине, остальные; движок, отметка, машина, версия, слова поиска",
  cards.map((card) => [card.key, card.runner, card.fit?.source || "", card.onHost, card.version, card.words]),
  [["E3", "basalt", "auto", true, "0.8.0", "e3 <runnerbasalt> basalt 0.8.0"],
   ["E5", "polystrata", "manual", true, "v0.2.20-poly.15", "e5 polystrata polystrata v0.2.20-poly.15"],
   ["E1", "llama-server", "", true, "v1.1.1", "e1 <runnerllama> llama-server v1.1.1"],
   ["E2", "llama-server", "", false, "v1.1.0", "e2 · probe <runnerllama> llama-server v1.1.0"],
   ["E6", "basalt", "", false, "", "e6 <runnerbasalt> basalt"]]);
pin("negative: айдишник без движка — не карточка; таблицы нет — карточек нет",
  [cards.some((card) => card.key === "E4"), EngineIdGrid.cards(null, { words }), EngineIdGrid.cards(IDS, { words }).map((card) => card.key)],
  [false, [], ["E1", "E2", "E3", "E5", "E6"]]);
pin("счёт фильтров: все, отмеченные, на машине", EngineIdGrid.counts(cards), { all: 5, fit: 2, host: 3 });

const grid = new EngineIdGrid("build");
pin("фильтры: «Все» рисует все; «Подходят» — отмеченные; «На машине» — версия которых на машине",
  ["all", "fit", "host"].map((filter) => { grid.choose(filter); return grid.shown(cards).map((card) => card.key); }),
  [["E3", "E5", "E1", "E2", "E6"], ["E3", "E5"], ["E3", "E5", "E1"]]);
pin("negative: незнакомый фильтр и тот же фильтр ничего не меняют", [grid.choose("nope"), grid.choose("host"), grid.filter], [false, false, "host"]);
grid.reset();
pin("поиск: слово находит по номеру, движку и версии без регистра; пустой находит всё",
  [["", 5], ["e2", 1], ["LLAMA", 2], ["0.8", 1], ["basalt e6", 1], ["zzz", 0]].map(([query]) => { grid.search(query); return cards.filter((card) => grid.found(card)).length; }),
  [5, 1, 2, 1, 1, 0]);
pin("negative: то же слово — не перемена; «Показать все» — фильтр «Все» и пустой поиск, второй раз — не перемена",
  [grid.search("zzz"), (grid.choose("fit"), grid.reset()), grid.filter, grid.query, grid.reset()], [false, true, "all", "", false]);

pin("плитка — движок со всеми своими айдишниками, на месте первого из них; новая версия первой, без версии — последней",
  EngineIdGrid.tiles(cards).map((tile) => [tile.runner, tile.name, tile.mark, tile.cards.map((card) => card.key)]),
  [["basalt", "<runnerBasalt>", "🌋", ["E3", "E6"]], ["polystrata", "PolyStrata", "", ["E5"]], ["llama-server", "<runnerLlama>", "🦙", ["E1", "E2"]]]);
const id = (number, engine, resolvedVersion, name = null) => ({ number, name, engine, resolvedVersion, missingMachines: [] });
const tilesOf = (rows, over = {}) => EngineIdGrid.tiles(EngineIdGrid.cards(rows, { host: "box", runners: RUNNERS, words, language: "en", ...over }))
  .map((tile) => [tile.runner, tile.name, tile.cards.map((card) => card.named.label)]);
pin("порядок версий в плитке: по числам, хэш — не число; равные, без чисел и без версии вовсе — больший номер первым",
  [[id("E21", "a", "0.6.0"), id("E33", "a", "0.8.0"), id("E22", "a", "0.10.0")], [id("E4", "a", "p-b10743-adfffbe"), id("E5", "a", "p-b12232-f702476")],
   [id("E7", "a", "v1.0"), id("E9", "a", "v1.0"), id("E8", "a", "v1.0")], [id("E7", "a", "f702476"), id("E9", "a", "adfffbe"), id("E10", "a", null)]].map((rows) => tilesOf(rows)[0][2]),
  [["E22", "E33", "E21"], ["E5", "E4"], ["E9", "E8", "E7"], ["E10", "E9", "E7"]]);
pin("плитка собрана по id движка, а не по имени: два движка с одним именем — две плитки",
  tilesOf([id("E1", "llama-server", "v1"), id("E2", "llama-fork", "v2"), id("E3", "llama-server", "v3")], { catalog: [{ id: "llama-fork", name: "<runnerLlama>" }] }),
  [["llama-server", "<runnerLlama>", ["E3", "E1"]], ["llama-fork", "<runnerLlama>", ["E2"]]]);
pin("движок, которого нет ни в реестре, ни в каталоге, назван именем своего айдишника без версии, а айдишник — одним номером; другое своё имя остаётся у айдишника",
  tilesOf([id("E34", "line", "v0.2.20", "LineEngine v0.2.20"), id("E36", "line", "v0.3.0", "spare"), id("E40", "bare", "v1")]),
  [["line", "LineEngine", ["E36 · spare", "E34"]], ["bare", "bare", ["E40"]]]);
pin("negative: известный движок назван реестром, иначе каталогом; имя, данное хозяином, — прежде обоих; своё имя айдишника — при номере",
  [tilesOf([id("E2", "llama-server", "v1", "llama.cpp v1")]), tilesOf([id("E30", "ik", "t2")], { catalog: [{ id: "ik", labelKey: "runnerIk" }] }),
   tilesOf([id("E3", "basalt", "v1")], { catalog: [{ id: "basalt", name: "Mine" }] })],
  [[["llama-server", "<runnerLlama>", ["E2 · llama.cpp v1"]]], [["ik", "<runnerIk>", ["E30"]]], [["basalt", "Mine", ["E3"]]]]);
pin("айдишник целиком в словах: номер, движок, версия — или что её нет",
  ["E3", "E2", "E6"].map((key) => EngineIdGrid.said(byKey(key), words)),
  ["E3 · <runnerBasalt> 0.8.0", "E2 · probe · <runnerLlama> v1.1.0", "E6 · <runnerBasalt> <engineIdsNoVersion>"]);
pin("номер и своё имя айдишника читаются слева направо на любом языке",
  ["E3", "E2"].map((key) => EngineIdGrid.labelHtml(byKey(key))),
  ['<bdi dir="ltr"><b class="eid-number">E3</b></bdi>', '<bdi dir="ltr"><b class="eid-number">E2</b> <span class="eid-name">· probe</span></bdi>']);
pin("версии нет на машине: названная версия, которой там нет; негативы — версии нет вовсе, машина не названа, версия на машине",
  [EngineIdGrid.missing(byKey("E2"), "box"), EngineIdGrid.missing(byKey("E6"), "box"), EngineIdGrid.missing(byKey("E2"), ""), EngineIdGrid.missing(byKey("E1"), "box")],
  [true, false, false, false]);

pin("звезда админа: горит у отмеченного и снимает; пустая у остальных и ставит",
  [EngineIdGrid.starHtml("Qwen", byKey("E3"), { editable: true, words }), EngineIdGrid.starHtml("Qwen", byKey("E1"), { editable: true, words })],
  ['<button type="button" class="fit-card-star is-on" data-fit-set="E3" data-fit-for="Qwen" data-fit-to="off" aria-pressed="true" title="&lt;fitStarOn>" aria-label="&lt;fitStarOn>" data-t="model-fit-star" data-t-id="Qwen:E3">⟦favorite⟧</button>',
   '<button type="button" class="fit-card-star" data-fit-set="E1" data-fit-for="Qwen" data-fit-to="on" aria-pressed="false" title="&lt;fitStarOff>" aria-label="&lt;fitStarOff>" data-t="model-fit-star" data-t-id="Qwen:E1">⟦favorite-add⟧</button>']);
pin("negative: смотрящему — знак у отмеченного и ничего у остальных; сборка без модели — без звезды",
  [EngineIdGrid.starHtml("Qwen", byKey("E3"), { editable: false, words }), EngineIdGrid.starHtml("Qwen", byKey("E1"), { editable: false, words }),
   EngineIdGrid.starHtml("", byKey("E3"), { editable: true, words })],
  ['<span class="fit-card-star is-on" aria-hidden="true">⟦favorite⟧</span>', "", ""]);

grid.search("llama");
pin("слова айдишника для поиска на месте; тот, который слово не находит, нарисован скрытым",
  [grid.wordsAttr(byKey("E1")), grid.wordsAttr(byKey("E3"))],
  [' data-fit-words="e1 &lt;runnerllama> llama-server v1.1.1"', ' data-fit-words="e3 &lt;runnerbasalt> basalt 0.8.0" hidden']);
grid.reset();

const toolbar = ({ value = "", on = "all", host = true, legend = "" } = {}) => {
  const pill = (filter, said, n) => `<button type="button" class="fit-pill${filter === on ? " is-on" : ""}" data-fit-filter="${filter}" aria-pressed="${filter === on}" data-t="fit-grid-filter" data-t-id="${filter}">${said} <i>${n}</i></button>`;
  return `<div class="fit-grid-bar"><label class="fit-grid-find">⟦search⟧<input type="search" class="fit-grid-search" data-fit-grid-search data-t="fit-grid-search" value="${value}" placeholder="&lt;fitGridSearch>" aria-label="&lt;fitGridSearch>" autocomplete="off"></label>`
    + `<div class="fit-pills">${pill("all", "&lt;fitFilterAll>", 5)}${pill("fit", "&lt;fitFilterFit>", 2)}${host ? pill("host", "&lt;fitFilterHost host=box>", 3) : ""}</div>`
    + `<div class="fit-grid-legend" aria-hidden="true">${legend}<span>⟦done⟧ &lt;fitAuto></span>${host ? "<span><i></i> &lt;engineIdsMissingOn machines=box></span>" : ""}</div></div>`;
};
pin("панель: поиск со словом, три фильтра со счётом айдишников, нажатый горит, справа — что значат знаки и что добавила страница",
  [(grid.search("e3"), grid.choose("fit"), grid.toolbarHtml(cards, { host: "box", words, legend: "<b>12</b>" }))], [toolbar({ value: "e3", on: "fit", legend: "<b>12</b>" })]);
grid.reset();
pin("negative: машины нет — нет её фильтра и её знака", grid.toolbarHtml(cards, { host: "", words }), toolbar({ host: false }));
grid.reset();

const FILTER_EMPTY = '<div class="fit-grid-empty" data-t="fit-grid-empty" data-t-state="filter"%s><div><strong>&lt;fitGridNoMatch></strong><span>&lt;fitGridNoMatchHint></span></div>'
  + '<button type="button" class="ui-btn ui-btn--sm" data-fit-reset data-t="fit-grid-reset">&lt;fitShowAll></button></div>';
pin("пусто по фильтру «Подходят»: слова и «Показать все»; айдишники есть — тот же блок скрыт, его показывает поиск на месте",
  [(() => { const g = new EngineIdGrid("x"); g.choose("fit"); return g.emptyHtml(EngineIdGrid.cards(IDS, { host: "box", runners: RUNNERS, words }), { host: "box", words }); })(),
   grid.emptyHtml(cards, { host: "box", words }), (grid.search("zzz"), grid.emptyHtml(cards, { host: "box", words }))],
  [FILTER_EMPTY.replace("%s", ""), FILTER_EMPTY.replace("%s", " data-fit-none hidden"), FILTER_EMPTY.replace("%s", " data-fit-none")]);
grid.reset();
const bare = EngineIdGrid.cards(IDS.map((row) => ({ ...row, missingMachines: [{ hostId: "box", name: "Box" }] })), { host: "box", runners: RUNNERS, words });
pin("пусто на машине: слова с машиной, «Показать все · N» и «Открыть «Движки»»",
  (() => { const g = new EngineIdGrid("x"); g.choose("host"); return g.emptyHtml(bare, { host: "box", words }); })(),
  '<div class="fit-grid-empty" data-t="fit-grid-empty" data-t-state="host"><div><span>&lt;fitGridHostNone host=box></span></div><div class="fit-grid-empty-acts">'
  + '<button type="button" class="ui-btn ui-btn--sm" data-fit-reset data-t="fit-grid-reset">&lt;fitShowAllN n=5></button>'
  + '<a class="ui-btn ui-btn--sm" href="/engines" data-t="fit-grid-engines">&lt;fitOpenEngines></a></div></div>');
pin("пусто вовсе: айдишников с движком нет — слова и «Открыть «Движки»», без «Показать все»",
  grid.emptyHtml([], { host: "box", words }),
  '<div class="fit-grid-empty" data-t="fit-grid-empty" data-t-state="none"><div><span>&lt;fitGridNone></span></div><div class="fit-grid-empty-acts">'
  + '<a class="ui-btn ui-btn--sm" href="/engines" data-t="fit-grid-engines">&lt;fitOpenEngines></a></div></div>');

const drawn = (filter, query = "") => {
  const g = new EngineIdGrid("c1"), tiles = [];
  g.choose(filter); g.search(query);
  const html = g.html(cards, { host: "box", words, tile: (tile) => { tiles.push([tile.runner, tile.cards.map((card) => card.key), tile.shown.map((card) => card.key)]); return `[${tile.runner}]`; } });
  return { html, tiles };
};
pin("сетка целиком: коробка с именем, панель, плитки страницы, у которых под фильтром есть айдишник, пустое состояние",
  drawn("fit").html, '<div class="fit-grid-box" data-fit-grid="c1" data-t="fit-grid" data-t-id="c1">' + toolbar({ on: "fit" })
  + '<div class="fit-grid">[basalt][polystrata]</div>' + FILTER_EMPTY.replace("%s", " data-fit-none hidden") + "</div>");
pin("плитке отданы все айдишники движка и те из них, что под фильтром; поиск плиток не убирает — он прячет их на месте; место плитки не зависит ни от того, ни от другого",
  [drawn("all").tiles, drawn("host").tiles, drawn("all", "llama").tiles],
  [[["basalt", ["E3", "E6"], ["E3", "E6"]], ["polystrata", ["E5"], ["E5"]], ["llama-server", ["E1", "E2"], ["E1", "E2"]]],
   [["basalt", ["E3", "E6"], ["E3"]], ["polystrata", ["E5"], ["E5"]], ["llama-server", ["E1", "E2"], ["E1"]]],
   [["basalt", ["E3", "E6"], ["E3", "E6"]], ["polystrata", ["E5"], ["E5"]], ["llama-server", ["E1", "E2"], ["E1", "E2"]]]]);

// A press and a typed word, as the page's listener hands them: the node pressed, inside its grid's box or another's.
const node = (data, inside) => ({ dataset: data, closest: (sel) => inside[sel] || null, matches: (sel) => !!inside[`=${sel}`] });
const boxOf = (id) => {
  const rows = cards.map((card) => ({ dataset: { fitWords: card.words }, hidden: false }));
  const none = { hidden: true };
  return { dataset: { fitGrid: id }, rows, none, querySelectorAll: (sel) => (sel === "[data-fit-words]" ? rows : []), querySelector: (sel) => (sel === "[data-fit-none]" ? none : null) };
};
const box = boxOf("build");
const press = new EngineIdGrid("build");
pin("нажатия: фильтр в своей коробке меняет сетку, тот же — нет; «Показать все» сбрасывает; чужая коробка и мимо — не её",
  [press.clicked(node({ fitFilter: "host" }, { "[data-fit-grid]": box, "[data-fit-filter]": { dataset: { fitFilter: "host" } } })), press.filter,
   press.clicked(node({}, { "[data-fit-grid]": box, "[data-fit-filter]": { dataset: { fitFilter: "host" } } })),
   press.clicked(node({}, { "[data-fit-grid]": box, "[data-fit-reset]": {} })), press.filter,
   press.clicked(node({}, { "[data-fit-grid]": boxOf("c7"), "[data-fit-filter]": { dataset: { fitFilter: "fit" } } })), press.filter,
   press.clicked(node({}, {})), press.clicked(null)],
  [true, "host", false, true, "all", false, "all", false, false]);
const input = (value, inside) => ({ value, closest: (sel) => inside[sel] || null, matches: (sel) => sel === "[data-fit-grid-search]" });
pin("слово в поиске своей коробки: держится в сетке, айдишники фильтруются на месте, «не нашлось» — когда не осталось ни одной",
  [press.typed(input("llama", { "[data-fit-grid]": box })), press.query, box.rows.map((row) => row.hidden), box.none.hidden,
   press.typed(input("zzz", { "[data-fit-grid]": box })), box.none.hidden],
  [true, "llama", [true, true, false, false, true], true, true, false]);
pin("negative: слово в чужой коробке и не в поиске — не её",
  [press.typed(input("x", { "[data-fit-grid]": boxOf("c7") })), press.typed({ value: "x", closest: () => box, matches: () => false }), press.query],
  [false, false, "zzz"]);

// #736: the machine is told apart by its id and named as the board names it — `name` of its node, where the name a person gave it stands.
const named = (nodes) => {
  setTopology(nodes && { nodes });
  const said = (html) => [...html.matchAll(/(?:machines|host)=([^ >]*)/g)].map(([, name]) => name);
  const off = new EngineIdGrid("x"); off.choose("host");
  const at = { host: "box", words };
  const out = { bar: said(off.toolbarHtml(cards, at)), none: said(off.emptyHtml(bare, at)), whole: said(off.html(bare, { ...at, tile: () => "" })) };
  setTopology(null);
  return out;
};
pin("#736: машину с именем с доски фильтр, знак и пустая сетка называют этим именем, а версию на ней ищут по прежнему id",
  [named([{ id: "far", name: "Чужая" }, { id: "box", name: "Студия" }]), byKey("E2").onHost, byKey("E1").onHost],
  [{ bar: ["Студия", "Студия"], none: ["Студия"], whole: ["Студия", "Студия", "Студия"] }, false, true]);
pin("negative #736: имени нет или доска такой машины не знает — стоит её id",
  [[{ id: "box" }], [{ id: "box", name: "" }], [{ id: "far", name: "Чужая" }], null].map((nodes) => named(nodes)),
  Array(4).fill({ bar: ["box", "box"], none: ["box"], whole: ["box", "box", "box"] }));

if (failed.length) { console.log(`\nFAILED (${failed.length}):`); process.exit(1); }
console.log(`js engine id grid OK: настоящий модуль в node, ${pins} пинов значениями`);
'''
node = find_node()
if not node:
    raise SystemExit('node required')
probe = ROOT / 'scripts' / '.probe_engine_id_grid.tmp.mjs'
probe.write_text(PROBE)
try:
    harness = ROOT / 'scripts' / '_js_harness.mjs'
    result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                            env={**os.environ, 'JS_ROOT': str(ROOT / 'static/js'), 'JS_STUBS': 'utils,i18n'}, capture_output=True, text=True, timeout=120)
    print(result.stdout, end='')
    print(result.stderr, end='', file=sys.stderr)
finally:
    probe.unlink(missing_ok=True)
raise SystemExit(result.returncode)
