#!/usr/bin/env python3
"""Actual engine-id-grid.js: one grid of every engine ID a build can run by, for the build window of a machine's page and the «Engine ID»
field of a saved build's settings (issue #720, the owner's variant Б of 19.12.2026), by value.

The grid offers every engine ID with an engine and refuses none of them by the model's file: the IDs the model is marked for stand first
(seen working, then said), the ones on the machine next. A search and three filters — all, marked, on this machine — with how many each
shows; a star on each card sets the mark or takes it off (model-fits.js, POST /api/model-fits); a filter that shows nothing says so, with
the way back to all of them, and the machine's filter with the way to the Engines page. What is pinned, on the real module: the cards and
their facts (the ID, its engine, its version, its mark, whether its version is on the machine, the words a search finds it by), the counts,
which cards each filter draws and which the search hides — the drawing and the filter in place of a typed word ask one rule —, what a card
says (its badges and its reason; a refusal of the page in place of the reason), its star (an admin's press; a viewer's sign; none for a
build with no model), the toolbar, the empty states, the presses of the toolbar and «Show all», and the search typed in place.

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
const day = (at) => `day(${at})`;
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

pin("лицо карточки: запускавшийся — значок и движок, номер, версия, метка с днём, причина",
  EngineIdGrid.innerHtml(byKey("E3"), { host: "box", words, day }),
  '<span class="fit-card-top"><span class="fit-card-name">🌋 &lt;runnerBasalt></span><span class="fit-card-eid">E3</span></span>'
  + '<span class="fit-card-meta"><code>0.8.0</code><span class="fit-badge is-auto">⟦done⟧ &lt;fitAutoOn day=day(1797552000)></span></span>'
  + '<span class="fit-card-reason">&lt;fitReasonAuto></span>');
pin("лицо карточки: отмеченный без значка движка; неотмеченный на машине; без версии на машине — «нет на», причина про версию; без версии вовсе",
  ["E5", "E1", "E2", "E6"].map((key) => EngineIdGrid.innerHtml(byKey(key), { host: "box", words, day })),
  ['<span class="fit-card-top"><span class="fit-card-name">PolyStrata</span><span class="fit-card-eid">E5</span></span>'
   + '<span class="fit-card-meta"><code>v0.2.20-poly.15</code><span class="fit-badge is-manual">⟦favorite⟧ &lt;fitManual></span></span><span class="fit-card-reason">&lt;fitReasonManual></span>',
   '<span class="fit-card-top"><span class="fit-card-name">🦙 &lt;runnerLlama></span><span class="fit-card-eid">E1</span></span>'
   + '<span class="fit-card-meta"><code>v1.1.1</code><span class="fit-badge">&lt;fitNone></span></span><span class="fit-card-reason">&lt;fitReasonNone></span>',
   '<span class="fit-card-top"><span class="fit-card-name">🦙 &lt;runnerLlama></span><span class="fit-card-eid">E2 · probe</span></span>'
   + '<span class="fit-card-meta"><code>v1.1.0</code><span class="fit-badge is-off">&lt;engineIdsMissingOn machines=box></span></span><span class="fit-card-reason">&lt;fitReasonOff></span>',
   '<span class="fit-card-top"><span class="fit-card-name">🌋 &lt;runnerBasalt></span><span class="fit-card-eid">E6</span></span>'
   + '<span class="fit-card-meta"><code>&lt;engineIdsNoVersion></code><span class="fit-badge">&lt;fitNone></span></span><span class="fit-card-reason">&lt;fitReasonNone></span>']);
const offMarked = byKey("E2", EngineIdGrid.cards(IDS, { marks: { E2: { source: "auto", at: null } }, host: "box", runners: RUNNERS, words }));
pin("отмеченный без версии на машине: обе метки, причина про версию; отказ страницы — на месте причины",
  [EngineIdGrid.innerHtml(offMarked, { host: "box", words, day }).split('<span class="fit-card-meta">')[1],
   EngineIdGrid.innerHtml(byKey("E1"), { host: "box", words, day, why: "Blocked <here>" }).split("</code>")[1]],
  ['<code>v1.1.0</code><span class="fit-badge is-auto">⟦done⟧ &lt;fitAuto></span><span class="fit-badge is-off">&lt;engineIdsMissingOn machines=box></span></span><span class="fit-card-reason">&lt;fitReasonOff></span>',
   '<span class="fit-badge">&lt;fitNone></span></span><span class="fit-card-reason is-why">Blocked &lt;here></span>']);
pin("negative: машина не названа — «нет на» не пишется, причина по метке",
  EngineIdGrid.innerHtml(byKey("E2"), { host: "", words, day }).split("</code>")[1],
  '<span class="fit-badge">&lt;fitNone></span></span><span class="fit-card-reason">&lt;fitReasonNone></span>');

pin("звезда админа: горит у отмеченного и снимает; пустая у остальных и ставит",
  [EngineIdGrid.starHtml("Qwen", byKey("E3"), { editable: true, words }), EngineIdGrid.starHtml("Qwen", byKey("E1"), { editable: true, words })],
  ['<button type="button" class="fit-card-star is-on" data-fit-set="E3" data-fit-for="Qwen" data-fit-to="off" aria-pressed="true" title="&lt;fitStarOn>" aria-label="&lt;fitStarOn>" data-t="model-fit-star" data-t-id="Qwen:E3">⟦favorite⟧</button>',
   '<button type="button" class="fit-card-star" data-fit-set="E1" data-fit-for="Qwen" data-fit-to="on" aria-pressed="false" title="&lt;fitStarOff>" aria-label="&lt;fitStarOff>" data-t="model-fit-star" data-t-id="Qwen:E1">⟦favorite-add⟧</button>']);
pin("negative: смотрящему — знак у отмеченного и ничего у остальных; сборка без модели — без звезды",
  [EngineIdGrid.starHtml("Qwen", byKey("E3"), { editable: false, words }), EngineIdGrid.starHtml("Qwen", byKey("E1"), { editable: false, words }),
   EngineIdGrid.starHtml("", byKey("E3"), { editable: true, words })],
  ['<span class="fit-card-star is-on" aria-hidden="true">⟦favorite⟧</span>', "", ""]);

grid.search("llama");
pin("слова карточки для поиска на месте; карточку, которую слово не находит, рисует скрытой",
  [grid.wordsAttr(byKey("E1")), grid.wordsAttr(byKey("E3"))],
  [' data-fit-words="e1 &lt;runnerllama> llama-server v1.1.1"', ' data-fit-words="e3 &lt;runnerbasalt> basalt 0.8.0" hidden']);
grid.reset();

pin("панель: поиск со словом, три фильтра со счётом, нажатый горит",
  (grid.search("e3"), grid.choose("fit"), grid.toolbarHtml(cards, { host: "box", words })),
  '<div class="fit-grid-bar"><input type="search" class="fit-grid-search" data-fit-grid-search data-t="fit-grid-search" value="e3" placeholder="&lt;fitGridSearch>" aria-label="&lt;fitGridSearch>" autocomplete="off">'
  + '<button type="button" class="fit-pill" data-fit-filter="all" aria-pressed="false" data-t="fit-grid-filter" data-t-id="all">&lt;fitFilterAll n=5></button>'
  + '<button type="button" class="fit-pill is-on" data-fit-filter="fit" aria-pressed="true" data-t="fit-grid-filter" data-t-id="fit">&lt;fitFilterFit n=2></button>'
  + '<button type="button" class="fit-pill" data-fit-filter="host" aria-pressed="false" data-t="fit-grid-filter" data-t-id="host">&lt;fitFilterHost host=box n=3></button></div>');
pin("negative: машины нет — фильтра машины нет", grid.toolbarHtml(cards, { host: "", words }).includes('data-fit-filter="host"'), false);
grid.reset();

const FILTER_EMPTY = '<div class="fit-grid-empty" data-t="fit-grid-empty" data-t-state="filter"%s><div><strong>&lt;fitGridNoMatch></strong><span>&lt;fitGridNoMatchHint></span></div>'
  + '<button type="button" class="ui-btn ui-btn--sm" data-fit-reset data-t="fit-grid-reset">&lt;fitShowAll></button></div>';
pin("пусто по фильтру «Подходят»: слова и «Показать все»; карточки есть — тот же блок скрыт, его показывает поиск на месте",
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

pin("сетка целиком: коробка с именем, панель, карточки страницы под фильтром, пустое состояние",
  (() => { const g = new EngineIdGrid("c1"); g.choose("fit"); return g.html(cards, { host: "box", words, card: (card) => `[${card.key}]` }); })(),
  '<div class="fit-grid-box" data-fit-grid="c1" data-t="fit-grid" data-t-id="c1">'
  + new EngineIdGrid("c1").toolbarHtml(cards, { host: "box", words }).replace('class="fit-pill is-on" data-fit-filter="all" aria-pressed="true"', 'class="fit-pill" data-fit-filter="all" aria-pressed="false"')
    .replace('class="fit-pill" data-fit-filter="fit" aria-pressed="false"', 'class="fit-pill is-on" data-fit-filter="fit" aria-pressed="true"')
  + '<div class="fit-grid">[E3][E5]</div>' + FILTER_EMPTY.replace("%s", " data-fit-none hidden") + "</div>");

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
pin("слово в поиске своей коробки: держится в сетке, карточки фильтруются на месте, «не нашлось» — когда не осталось ни одной",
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
  const at = { host: "box", words, day };
  const out = { badge: said(EngineIdGrid.badges(byKey("E2"), at)), pill: said(off.toolbarHtml(cards, at)), none: said(off.emptyHtml(bare, at)),
                whole: said(off.html(bare, { ...at, card: (card) => EngineIdGrid.innerHtml(card, at) })) };
  setTopology(null);
  return out;
};
pin("#736: машину с именем с доски карточка, фильтр и пустая сетка называют этим именем, а версию на ней ищут по прежнему id",
  [named([{ id: "far", name: "Чужая" }, { id: "box", name: "Студия" }]), byKey("E2").onHost, byKey("E1").onHost],
  [{ badge: ["Студия"], pill: ["Студия"], none: ["Студия"], whole: ["Студия", "Студия"] }, false, true]);
pin("negative #736: имени нет или доска такой машины не знает — стоит её id",
  [[{ id: "box" }], [{ id: "box", name: "" }], [{ id: "far", name: "Чужая" }], null].map((nodes) => named(nodes)),
  Array(4).fill({ badge: ["box"], pill: ["box"], none: ["box"], whole: ["box", "box"] }));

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
