#!/usr/bin/env python3
"""Actual model-fits.js: the engine IDs a model is marked for, as every page reads, draws and sets them, by value (issue #720).

A mark is a model's folder and an engine ID's number (rust/crates/admin/src/models/fits/mod.rs): `auto` — a build of the model on the ID
got ready, the caravan saw it work; `manual` — a person or an agent said it. A mark taken off never comes to a page (the read hides it).
One set of marks on /models, /hf, the machine's models list, its build window and a saved build's settings, in place of the engine marks
of #23 by engine name (model-engines.js, gone with its look). What is pinned, on the real module: which marks a reading holds (only the
two sources a read shows, by the model's folder; a path of the library finds its model's), the engine IDs a build can run by (an engine
named), whether an ID is on a machine (a version resolved that the machine holds), the order the marks put the IDs in (seen working,
said, then the rest — on the machine before the rest), the chips a folded row shows, the chips with their × and «+ Engine ID» and the
picker's rows with their stars, the one rule the search finds an ID by — the drawing and the in-place filter of a typed word ask it alike —
and the reading: one GET a page, a word POSTed as the controller takes it and its answer written into what the page holds, and the one
press of a mark's button every page sends its word by (a star, a chip's ×, a row of the picker). A model with no marks draws nothing: no
mark is no opinion.

Run: python3 scripts/test_js_model_fits.py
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
const { ModelFits, FitHands, FitPicker, ModelFitsReading } = await import("../static/js/model-fits.js");
const { EngineNote } = await import("../static/js/engine-note.js");
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
const words = (key, vars = {}) => `<${key}${Object.entries(vars).map(([k, v]) => ` ${k}=${v}`).join("")}>`;
// The registry's rows the engines' icons and names come from, and the engine IDs as /api/engine-ids and /api/aliases say them.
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
  { number: "E5", name: null, engine: "polystrata", resolvedVersion: null, missingMachines: [] },
];
const FITS = {
  Qwen: { E3: { source: "auto", at: 1797552000 }, E5: { source: "manual", at: null }, E1: { source: "removed", at: 9 }, E9: { source: "odd" } },
  Odd: [1, 2], Text: "E1",
};

pin("of: только две метки чтения, по папке модели; at — число или null",
  [ModelFits.of(FITS, "Qwen"), ModelFits.of({ M: { E1: { source: "manual", at: "soon" } } }, "M")],
  [{ E3: { source: "auto", at: 1797552000 }, E5: { source: "manual", at: null } }, { E1: { source: "manual", at: null } }]);
pin("negative: нет чтения, нет модели, не карта, имя от Object — отметок нет",
  [ModelFits.of(null, "Qwen"), ModelFits.of(FITS, ""), ModelFits.of(FITS, "Nope"), ModelFits.of(FITS, "Odd"), ModelFits.of(FITS, "Text"), ModelFits.of({}, "constructor")],
  [{}, {}, {}, {}, {}, {}]);
pin("путь библиотеки находит отметки своей модели", ModelFits.ofPath(FITS, "Qwen/unsloth/Q4/qwen-Q4.gguf"), ModelFits.of(FITS, "Qwen"));
pin("negative: файл прямо в библиотеке, чужой абсолютный путь и путь наверх модели не называют",
  [ModelFits.ofPath({ "x.gguf": { E1: { source: "manual" } } }, "x.gguf"), ModelFits.ofPath(FITS, "/mnt/m/Qwen/a/x.gguf"), ModelFits.ofPath({ "..": { E1: { source: "manual" } } }, "../up/x.gguf")],
  [{}, {}, {}]);
pin("runnable: айдишники с движком и номером, в порядке таблицы; без движка и мусор — нет",
  ModelFits.runnable([...IDS, null, { number: "", engine: "x" }, { engine: "x" }]).map((row) => row.number), ["E1", "E2", "E3", "E5"]);
pin("negative: таблицы нет — айдишников нет", [ModelFits.runnable(null), ModelFits.runnable({})], [[], []]);
pin("onHost: версия есть и машина её держит; машина в missingMachines — нет; версии нет — неизвестно где, не на машине; машины нет — нет",
  [ModelFits.onHost(IDS[0], "box"), ModelFits.onHost(IDS[1], "box"), ModelFits.onHost(IDS[1], "other"), ModelFits.onHost(IDS[4], "box"), ModelFits.onHost(IDS[0], "")],
  [true, false, true, false, false]);
const marks = ModelFits.of(FITS, "Qwen");
pin("ordered: запускавшиеся, потом отмеченные, потом остальные — на машине раньше, чем без неё; внутри — порядок таблицы",
  ModelFits.ordered(ModelFits.runnable(IDS), marks, "box").map((row) => row.number), ["E3", "E5", "E1", "E2"]);
pin("ordered без машины: остальные просто в порядке таблицы; без отметок — порядок таблицы как есть",
  [ModelFits.ordered(ModelFits.runnable(IDS), marks).map((row) => row.number), ModelFits.ordered(ModelFits.runnable(IDS), {}, "").map((row) => row.number)],
  [["E3", "E5", "E1", "E2"], ["E1", "E2", "E3", "E5"]]);
pin("negative: ordered не меняет таблицу, которую ему дали", (() => { const rows = ModelFits.runnable(IDS); ModelFits.ordered(rows, marks, "box"); return rows.map((r) => r.number); })(), ["E1", "E2", "E3", "E5"]);

const day = (at) => `day(${at})`;
const chips = ModelFits.chipsHtml("Qwen", marks, IDS, RUNNERS, words, { language: "en", day });
pin("складка: фишка на отметку — значок движка, айдишник, знак метки; подсказка — движок, айдишник и слова метки с днём",
  chips,
  '<span class="model-fits" data-t="model-fits" data-t-id="Qwen">'
  + '<span class="fit-chip is-auto" data-t="model-fit" data-t-id="Qwen:E3" data-t-state="auto" title="&lt;runnerBasalt> · E3 — &lt;fitAutoOn day=day(1797552000)>">🌋 E3 ⟦done⟧</span>'
  + '<span class="fit-chip is-manual" data-t="model-fit" data-t-id="Qwen:E5" data-t-state="manual" title="PolyStrata · E5 — &lt;fitManual>">E5 ⟦favorite⟧</span></span>');
pin("складка: у айдишника с именем — номер и имя; без дня — метка без дня",
  ModelFits.chipsHtml("M", { E2: { source: "auto", at: 5 } }, IDS, RUNNERS, words, { language: "en" }),
  '<span class="model-fits" data-t="model-fits" data-t-id="M"><span class="fit-chip is-auto" data-t="model-fit" data-t-id="M:E2" data-t-state="auto" title="&lt;runnerLlama> · E2 · probe — &lt;fitAuto>">🦙 E2 · probe ⟦done⟧</span></span>');
pin("negative: без отметок, без таблицы, отметка айдишника без движка или без строки — ничего не рисуется",
  [ModelFits.chipsHtml("Qwen", {}, IDS, RUNNERS, words), ModelFits.chipsHtml("Qwen", marks, null, RUNNERS, words), ModelFits.chipsHtml("M", { E4: { source: "manual" }, E7: { source: "auto" } }, IDS, RUNNERS, words)],
  ["", "", ""]);
// An engine's note is seen under the mouse wherever the engine is shown (#52): on /models, on /hf and in the machine's list the engine is a chip.
const NOTED = [RUNNERS[0], { ...RUNNERS[1], note: "Берёт карту <целиком>.\nВторой не встанет.", noteKey: "engineAboutBasalt" },
  { ...RUNNERS[2], words: { ...RUNNERS[2].words, about: { en: "A fork.", de: "Ein Fork." } } }];
const hovers = (html) => [...html.matchAll(/data-t="model-fit" [^>]*? title="([^"]*)"/g)].map((found) => found[1]);
const SAID = ["&lt;runnerBasalt> · E3 — &lt;fitAuto>\nБерёт карту &lt;целиком>.\nВторой не встанет.", "PolyStrata · E5 — &lt;fitManual>\nEin Fork."];
pin("под мышью на движке — его заметка (#52): слова хозяина; пока их нет — слова самого движка на языке страницы",
  hovers(ModelFits.chipsHtml("Qwen", marks, IDS, NOTED, words, { language: "de" })), SAID);
pin("то же у раскрытой модели, у зрителя и в списке машины",
  [{}, { editable: true }, { editable: true, compact: true }].map((how) => hovers(ModelFits.editHtml("Qwen", marks, IDS, NOTED, words, { language: "de", hook: "h", ...how }))), [SAID, SAID, SAID]);
pin("negative: пустая заметка и движок, которого нет в реестре, — одно имя, как раньше",
  hovers(ModelFits.chipsHtml("Qwen", marks, IDS, [{ ...RUNNERS[1], note: "" }], words)), ["&lt;runnerBasalt> · E3 — &lt;fitAuto>", "polystrata · E5 — &lt;fitManual>"]);
// An engine the registry has no row of is known to the engines' catalogue alone (#748, #760): an owner's agent put it on a machine by its engine ID's own line. Its name, its icon
// and its note are there, and the pages that show a mark read them there, as the machine's grid of engine IDs does.
const CATALOG = [
  { id: "basalt", name: "My Basalt", icon: "🌋", labelKey: "runnerBasalt", registered: true, note: "of the catalogue" },
  { id: "polystrata", name: null, icon: "", words: { name: { en: "PolyStrata" } }, registered: true },
  { id: "lineengine", name: "Line <Engine>", icon: "🧵", registered: false, arguments: false, note: "Set up by hand.\n8 GiB more." },
  { id: "bare", name: null, icon: "", registered: false, arguments: false },
];
const LINE_IDS = [...IDS, { number: "E8", name: null, engine: "lineengine", resolvedVersion: "v2", missingMachines: [] }, { number: "E9", name: null, engine: "bare", resolvedVersion: null, missingMachines: [] }];
const LINE_MARKS = { E8: { source: "manual", at: null }, E9: { source: "manual", at: null } };
pin("движок, которого нет в реестре (#760): имя, значок и заметка — из каталога; у движка без имени в каталоге — его id, без пустой строки",
  ModelFits.chipsHtml("Qwen", LINE_MARKS, LINE_IDS, EngineNote.rows(RUNNERS, CATALOG), words, { language: "en" }),
  '<span class="model-fits" data-t="model-fits" data-t-id="Qwen">'
  + '<span class="fit-chip is-manual" data-t="model-fit" data-t-id="Qwen:E8" data-t-state="manual" title="Line &lt;Engine> · E8 — &lt;fitManual>\nSet up by hand.\n8 GiB more.">🧵 E8 ⟦favorite⟧</span>'
  + '<span class="fit-chip is-manual" data-t="model-fit" data-t-id="Qwen:E9" data-t-state="manual" title="bare · E9 — &lt;fitManual>">E9 ⟦favorite⟧</span></span>');
pin("движок реестра: имя, которое дал хозяин в каталоге, — прежде слов реестра; заметка — та, что пришла со строкой реестра; остальные строки реестра — как были",
  hovers(ModelFits.chipsHtml("Qwen", marks, IDS, EngineNote.rows(NOTED, CATALOG), words, { language: "de" })), ["My Basalt" + SAID[0].slice("&lt;runnerBasalt>".length), SAID[1]]);
pin("подборщик находит движок без строки реестра по его имени, по id и по номеру",
  ["line <eng", "lineengine", "e8", "my basalt"].map((query) => { const p = new FitPicker(); p.toggle("M"); p.query = query;
    const html = ModelFits.editHtml("M", {}, LINE_IDS, EngineNote.rows(RUNNERS, CATALOG), words, { picker: p, hook: "h", editable: true });
    return [...html.matchAll(/data-t="model-fit-pick" data-t-id="M:(E\d+)" aria-pressed="false" title="[^"]*">/g)].map((found) => found[1]); }),
  [["E8"], ["E8"], ["E8"], ["E3"]]);
pin("negative: каталог не прочитан — имя такого движка его id, заметки и значка нет, движки реестра как были",
  [null, undefined, []].map((none) => hovers(ModelFits.chipsHtml("Qwen", { ...marks, ...LINE_MARKS }, LINE_IDS, EngineNote.rows(RUNNERS, none), words))),
  Array(3).fill(["&lt;runnerBasalt> · E3 — &lt;fitAuto>", "PolyStrata · E5 — &lt;fitManual>", "lineengine · E8 — &lt;fitManual>", "bare · E9 — &lt;fitManual>"]));
pin("экранирование имени модели", ModelFits.chipsHtml('a"b', { E3: { source: "manual", at: null } }, IDS, RUNNERS, words).includes('data-t-id="a&quot;b:E3"'), true);

const picker = new FitPicker();
const shut = ModelFits.editHtml("Qwen", marks, IDS, RUNNERS, words, { language: "en", picker, hook: "models-fits", editable: true });
pin("правка: фишки с ×, потом «+ Айдишник»; × снимает (to=off), подсказка × называет айдишник",
  shut,
  '<div class="fit-chips" data-t="models-fits" data-t-id="Qwen">'
  + '<span class="fit-chip is-auto" data-t="model-fit" data-t-id="Qwen:E3" data-t-state="auto" title="&lt;runnerBasalt> · E3 — &lt;fitAuto>">🌋 &lt;runnerBasalt> · E3 ⟦done⟧'
  + '<button type="button" class="fit-chip-x" data-fit-set="E3" data-fit-for="Qwen" data-fit-to="off" data-t="model-fit-off" data-t-id="Qwen:E3" title="&lt;fitOff id=E3>" aria-label="&lt;fitOff id=E3>">⟦close⟧</button></span>'
  + '<span class="fit-chip is-manual" data-t="model-fit" data-t-id="Qwen:E5" data-t-state="manual" title="PolyStrata · E5 — &lt;fitManual>">PolyStrata · E5 ⟦favorite⟧'
  + '<button type="button" class="fit-chip-x" data-fit-set="E5" data-fit-for="Qwen" data-fit-to="off" data-t="model-fit-off" data-t-id="Qwen:E5" title="&lt;fitOff id=E5>" aria-label="&lt;fitOff id=E5>">⟦close⟧</button></span>'
  + '<button type="button" class="fit-chip is-add" data-fit-add="Qwen" data-t="model-fit-add" data-t-id="Qwen" aria-expanded="false">⟦add⟧ &lt;fitAdd> ⟦down⟧</button></div>');
pin("правка у модели без отметок — одна «+ Айдишник ▾»",
  ModelFits.editHtml("M", {}, IDS, RUNNERS, words, { picker, hook: "h", editable: true }),
  '<div class="fit-chips" data-t="h" data-t-id="M"><button type="button" class="fit-chip is-add" data-fit-add="M" data-t="model-fit-add" data-t-id="M" aria-expanded="false">⟦add⟧ &lt;fitAdd> ⟦down⟧</button></div>');
pin("сжатый вид списка машины (макет #final-machine-models): фишки как у свёрнутой строки, без имени движка и без ×, а «+» — только значок с "
  + "подписью; у модели без отметок — «+ Айдишник» словами, без ▾",
  [ModelFits.editHtml("Qwen", marks, IDS, RUNNERS, words, { picker, hook: "h", editable: true, compact: true }),
   ModelFits.editHtml("M", {}, IDS, RUNNERS, words, { picker, hook: "h", editable: true, compact: true })],
  ['<div class="fit-chips" data-t="h" data-t-id="Qwen">'
   + '<span class="fit-chip is-auto" data-t="model-fit" data-t-id="Qwen:E3" data-t-state="auto" title="&lt;runnerBasalt> · E3 — &lt;fitAuto>">🌋 E3 ⟦done⟧</span>'
   + '<span class="fit-chip is-manual" data-t="model-fit" data-t-id="Qwen:E5" data-t-state="manual" title="PolyStrata · E5 — &lt;fitManual>">E5 ⟦favorite⟧</span>'
   + '<button type="button" class="fit-chip is-add" data-fit-add="Qwen" data-t="model-fit-add" data-t-id="Qwen" aria-expanded="false" title="&lt;fitAdd>" aria-label="&lt;fitAdd>">⟦add⟧</button></div>',
   '<div class="fit-chips" data-t="h" data-t-id="M"><button type="button" class="fit-chip is-add" data-fit-add="M" data-t="model-fit-add" data-t-id="M" aria-expanded="false">⟦add⟧ &lt;fitAdd></button></div>']);
pin("negative: смотрящему — фишки без × и без «+»; без таблицы — ничего",
  [ModelFits.editHtml("Qwen", marks, IDS, RUNNERS, words, { picker, hook: "h", editable: false }).includes("data-fit-"), ModelFits.editHtml("M", {}, IDS, RUNNERS, words, { picker, hook: "h", editable: false }),
   ModelFits.editHtml("Qwen", marks, null, RUNNERS, words, { picker, hook: "h", editable: true })],
  [false, "", ""]);

pin("подборщик: открывается на модель, второй раз — закрывается, у другой модели — открывается у неё; слово поиска сбрасывается",
  (() => { const p = new FitPicker(); const out = [p.toggle("A"), p.model]; p.query = "e3"; out.push(p.toggle("B"), p.model, p.query, p.toggle("B"), p.model); return out; })(),
  [true, "A", true, "B", "", false, ""]);
picker.toggle("Qwen");
picker.query = "lla";
const open = ModelFits.editHtml("Qwen", marks, IDS, RUNNERS, words, { language: "en", picker, hook: "models-fits", editable: true });
pin("открытый подборщик: поиск со словом и строки всех айдишников с движком — отмеченные первыми, звезда горит у отмеченных; "
  + "у отметки «запускалась» после движка её знак, у ручной знака нет — её знак и есть горящая звезда, как «E34 · PolyStrata ★» макета",
  open.slice(open.indexOf('<div class="fit-pop"')),
  '<div class="fit-pop" data-fit-pop="Qwen" data-t="model-fit-pop" data-t-id="Qwen">'
  + '<input type="search" class="fit-pop-search" data-fit-search="Qwen" value="lla" placeholder="&lt;fitSearch>" aria-label="&lt;fitSearch>" autocomplete="off">'
  + '<div class="fit-pop-list" role="group" aria-label="&lt;modelEnginesTitle>">'
  + '<button type="button" class="fit-pop-row is-on" data-fit-set="E3" data-fit-for="Qwen" data-fit-to="off" data-fit-words="e3 &lt;runnerbasalt> basalt 0.8.0" data-t="model-fit-pick" data-t-id="Qwen:E3" aria-pressed="true" title="&lt;fitStarOn>" hidden><span><b>E3</b> · 🌋 &lt;runnerBasalt> ⟦done⟧</span><span class="fit-star" aria-hidden="true">⟦favorite⟧</span></button>'
  + '<button type="button" class="fit-pop-row is-on" data-fit-set="E5" data-fit-for="Qwen" data-fit-to="off" data-fit-words="e5 polystrata polystrata" data-t="model-fit-pick" data-t-id="Qwen:E5" aria-pressed="true" title="&lt;fitStarOn>" hidden><span><b>E5</b> · PolyStrata</span><span class="fit-star" aria-hidden="true">⟦favorite⟧</span></button>'
  + '<button type="button" class="fit-pop-row" data-fit-set="E1" data-fit-for="Qwen" data-fit-to="on" data-fit-words="e1 &lt;runnerllama> llama-server v1.1.1" data-t="model-fit-pick" data-t-id="Qwen:E1" aria-pressed="false" title="&lt;fitStarOff>"><span><b>E1</b> · 🦙 &lt;runnerLlama></span><span class="fit-star" aria-hidden="true">⟦favorite-add⟧</span></button>'
  + '<button type="button" class="fit-pop-row" data-fit-set="E2" data-fit-for="Qwen" data-fit-to="on" data-fit-words="e2 · probe &lt;runnerllama> llama-server v1.1.0" data-t="model-fit-pick" data-t-id="Qwen:E2" aria-pressed="false" title="&lt;fitStarOff>"><span><b>E2 · probe</b> · 🦙 &lt;runnerLlama></span><span class="fit-star" aria-hidden="true">⟦favorite-add⟧</span></button>'
  + '</div><p class="fit-pop-none" data-fit-none hidden>&lt;fitNoMatch></p></div></div>');
pin("кнопка «+» открытого подборщика говорит, что он раскрыт", open.includes('data-fit-add="Qwen" data-t="model-fit-add" data-t-id="Qwen" aria-expanded="true"'), true);
pin("negative: подборщик другой модели закрыт у этой", ModelFits.editHtml("M", {}, IDS, RUNNERS, words, { picker, hook: "h", editable: true }).includes("fit-pop"), false);
picker.query = "nothing-like-it";
pin("ничего не нашлось — строки скрыты, слова «не нашлось» видны",
  (() => { const html = ModelFits.editHtml("Qwen", marks, IDS, RUNNERS, words, { picker, hook: "h", editable: true }); return [(html.match(/ hidden>/g) || []).length, html.includes("data-fit-none>")]; })(),
  [4, true]);
pin("matches: все слова запроса стоят в словах строки, без регистра; пустой запрос находит всё",
  [ModelFits.matches("e2 · probe llama", "PROBE e2"), ModelFits.matches("e2 · probe llama", "probe e3"), ModelFits.matches("x", "  ")],
  [true, false, true]);

// The in-place filter of a typed word: what a drawing hides, the filter hides too, by the same rule.
const node = (attrs) => ({ dataset: attrs, hidden: false });
const rows = [node({ fitWords: "e1 llama" }), node({ fitWords: "e3 basalt" })];
const none = { hidden: true };
const box = { querySelectorAll: (sel) => (sel === "[data-fit-words]" ? rows : []), querySelector: (sel) => (sel === "[data-fit-none]" ? none : null) };
pin("фильтр на месте: прячет строки, которых слово не находит, и показывает «не нашлось» при пустом итоге",
  [FitPicker.filter(box, "bas"), rows.map((r) => r.hidden), none.hidden, FitPicker.filter(box, "zzz"), rows.map((r) => r.hidden), none.hidden, FitPicker.filter(box, ""), rows.map((r) => r.hidden)],
  [1, [true, false], true, 0, [true, true], false, 2, [false, false]]);
pin("negative: фильтр без коробки ничего не трогает", FitPicker.filter(null, "x"), 0);

const log = [];
const reading = new ModelFitsReading({
  get: async (path) => { log.push(["GET", path]); return { ok: true, fits: { Qwen: { E3: { source: "auto", at: 5 } } } }; },
  post: async (path, body) => { log.push(["POST", path, body]); return body.engineId === "E9" ? { ok: false, error: "no engine id E9" }
    : { ok: true, model: body.model, engineId: body.engineId, fit: body.fit, fits: body.fit ? { ...{ E3: { source: "auto", at: 5 } }, [body.engineId]: { source: "manual", at: 7 } } : {} }; },
});
pin("чтение: до ответа — нет данных; один GET на два зова; потом — карта отметок",
  [reading.fits, reading.state, await Promise.all([reading.read(), reading.read()]).then(() => log.length), reading.state, reading.fits],
  [null, "", 1, "read", { Qwen: { E3: { source: "auto", at: 5 } } }]);
pin("слово: POST {model, engineId, fit}, ответ пишется в модель; пустой ответ убирает модель из карты",
  [await reading.say("Qwen", "E1", true).then((a) => a.fit), reading.fits.Qwen.E1, await reading.say("Qwen", "E3", false).then((a) => a.fit), Object.hasOwn(reading.fits, "Qwen"), log.slice(1)],
  [true, { source: "manual", at: 7 }, false, false,
   [["POST", "/api/model-fits", { model: "Qwen", engineId: "E1", fit: true }], ["POST", "/api/model-fits", { model: "Qwen", engineId: "E3", fit: false }]]]);
pin("negative: отказ контроллера — ошибка с его словами, карта не тронута",
  await reading.say("Qwen", "E9", true).then(() => "taken", (error) => [error.message, Object.hasOwn(reading.fits, "Qwen")]), ["no engine id E9", false]);
const broken = new ModelFitsReading({ get: async () => { throw new Error("down"); } });
pin("negative: чтение не пришло — состояние failed, карты нет (не «отметок нет»), следующее чтение спрашивает снова",
  [await broken.read().then(() => "read", () => "thrown"), broken.state, broken.fits], ["thrown", "failed", null]);
pin("negative: ответ без fits — не чтение", await new ModelFitsReading({ get: async () => ({ ok: true }) }).read().then(() => "read", () => "thrown"), "thrown");
{
  // The one press of a mark's button (a grid's star, a chip's ×, a row of the picker): the word its data says, the button held while it
  // goes; the answer and a refusal both heard after it, a refusal in the controller's words.
  const node = (dataset, disabled = false) => ({ dataset, disabled });
  const heard = [];
  const hands = { editable: true, done: () => heard.push("done"), refused: (words) => heard.push(["refused", words]) };
  const on = node({ fitSet: "E1", fitFor: "Qwen", fitTo: "on" });
  const sent = reading.press(on, hands);
  const held = on.disabled;
  await new Promise((resolve) => setTimeout(resolve, 0));
  reading.press(node({ fitSet: "E1", fitFor: "Qwen", fitTo: "off" }), hands);
  await new Promise((resolve) => setTimeout(resolve, 0));
  reading.press(node({ fitSet: "E9", fitFor: "Qwen", fitTo: "on" }), hands);
  await new Promise((resolve) => setTimeout(resolve, 0));
  pin("нажатие на отметку: слово по данным кнопки уходит, кнопка ждёт ответа; после ответа и после отказа слышно «готово», отказ — его словами",
    [sent, held, heard, log.slice(-3)],
    [true, true, ["done", "done", ["refused", "no engine id E9"], "done"],
     [["POST", "/api/model-fits", { model: "Qwen", engineId: "E1", fit: true }], ["POST", "/api/model-fits", { model: "Qwen", engineId: "E1", fit: false }],
      ["POST", "/api/model-fits", { model: "Qwen", engineId: "E9", fit: true }]]]);
  const before = log.length;
  pin("negative: зритель, кнопка, которая ждёт ответа, кнопка без модели или без айдишника — слова нет",
    [reading.press(node({ fitSet: "E1", fitFor: "Qwen", fitTo: "on" }), { editable: false }),
     reading.press(node({ fitSet: "E1", fitFor: "Qwen", fitTo: "on" }, true), hands),
     reading.press(node({ fitSet: "E1", fitFor: "", fitTo: "on" }), hands),
     reading.press(node({ fitSet: "", fitFor: "Qwen", fitTo: "on" }), hands),
     reading.press(null, hands), log.length - before],
    [false, false, false, false, false, 0]);
}
{
  // The engines' catalogue, read beside the marks (#760): the page waits for the marks alone, and is drawn again when the catalogue says something new. One that does not come is not
  // said: the page stands as it stood.
  const asked = [], drawn = [], turn = () => new Promise((resolve) => setTimeout(resolve, 0));
  let answer = async () => ({ ok: true, engines: CATALOG });
  const hands = new FitHands({ redraw: () => drawn.push(hands.rows(RUNNERS).length),
    reading: new ModelFitsReading({ get: (path) => { asked.push(path); return path === "/api/engine-catalog" ? answer() : Promise.resolve({ ok: true, fits: FITS }); } }) });
  const names = () => hovers(ModelFits.chipsHtml("Qwen", LINE_MARKS, LINE_IDS, hands.rows(RUNNERS), words)).map((said) => said.split(" · ")[0]);
  const before = names();
  const fits = await hands.read();
  await turn();
  pin("отметки и каталог читаются вместе: ответ чтения — отметки; каталог пришёл — страница нарисована ещё раз, движок назван по нему",
    [before, Object.keys(fits), asked.splice(0).sort(), names(), drawn.splice(0)], [["lineengine", "bare"], ["Qwen", "Odd", "Text"], ["/api/engine-catalog", "/api/model-fits"], ["Line &lt;Engine>", "bare"], [5]]);
  await hands.read();
  await turn();
  const same = [asked.splice(0).sort(), drawn.splice(0)];
  answer = async () => ({ ok: true, engines: [...CATALOG, { id: "newer", name: "Newer", registered: false }] });
  await hands.read();
  await turn();
  pin("второе чтение спрашивает снова и отметки, и каталог; тот же каталог — ничего не нарисовано, подсказка под мышью цела; каталог с новым движком — нарисовано один раз",
    [same, drawn.splice(0)], [[["/api/engine-catalog", "/api/model-fits"], []], [6]]);
  const kept = [];
  for (const bad of [async () => { throw new Error("down"); }, async () => { throw new TypeError("Failed to fetch"); }, async () => ({ ok: false, error: "no" }), async () => ({ ok: true, engines: "many" }), async () => null]) {
    answer = bad;
    kept.push([await hands.read().then((read) => Object.keys(read).length, () => "thrown"), (await turn(), names()[0]), drawn.splice(0)]);
  }
  pin("negative: отказ, обрыв связи и ответ без списка — отметки прочитаны, имена прежние, ничего не нарисовано и не брошено", kept, Array(5).fill([3, "Line &lt;Engine>", []]));
  let come = null;
  asked.length = 0;
  answer = () => new Promise((resolve) => { come = () => resolve({ ok: true, engines: CATALOG }); });
  const waited = [Object.keys(await hands.read()).length, Object.keys(await hands.read()).length, asked.filter((path) => path === "/api/engine-catalog").length, drawn.length];
  come();
  await turn();
  pin("каталог молчит — отметки не ждут его, второго вопроса о нём нет, пока нет ответа на первый; ответил — страница нарисована", [waited, drawn.splice(0)], [[3, 3, 1, 0], [5]]);
  const lone = new FitHands({ reading: new ModelFitsReading({ get: async (path) => { if (path === "/api/model-fits") throw new Error("down"); return { ok: true, engines: CATALOG }; } }) });
  pin("отметки не прочитаны — чтение брошено, как раньше, а каталог взят", [await lone.read().then(() => "read", (error) => error.message), (await turn(), lone.rows(RUNNERS).length)], ["down", 5]);
  pin("negative: строк реестра нет — их нет и вместе с каталогом", [hands.rows(null), hands.rows(undefined)], [null, null]);
}
// The caret of a search a page draws again (machine-head.js MachinePanes, machine-models.js patchBuild): which search has the keyboard,
// and the same search given it back in the new drawing.
const search = (kind, id, start, end, log = []) => ({
  dataset: kind === "pop" ? { fitSearch: id } : {}, selectionStart: start, selectionEnd: end,
  matches: (sel) => sel.split(", ").includes(kind === "pop" ? "[data-fit-search]" : "[data-fit-grid-search]"),
  closest: (sel) => (sel === "[data-fit-grid]" && kind === "grid" ? { dataset: { fitGrid: id } } : null),
  focus: () => log.push(["focus", id]), setSelectionRange: (a, b) => log.push(["caret", id, a, b]),
});
pin("typedIn: поиск сетки по имени сетки, поиск подборщика по модели, с кареткой",
  [FitPicker.typedIn({ activeElement: search("grid", "build", 2, 3) }), FitPicker.typedIn({ activeElement: search("pop", "Qwen", 1, 1) })],
  [{ kind: "grid", id: "build", start: 2, end: 3 }, { kind: "pop", id: "Qwen", start: 1, end: 1 }]);
pin("negative: клавиатура не в поиске, документа нет — ничего",
  [FitPicker.typedIn({ activeElement: { matches: () => false } }), FitPicker.typedIn(null), FitPicker.typedIn({})], [null, null, null]);
{
  const log = [];
  const boxes = { "[data-fit-grid-search]": [search("grid", "c1", 0, 0, log), search("grid", "build", 0, 0, log)], "[data-fit-search]": [search("pop", "Qwen", 0, 0, log)] };
  const root = { querySelectorAll: (sel) => boxes[sel] || [] };
  FitPicker.resume(root, { kind: "grid", id: "build", start: 2, end: 3 });
  FitPicker.resume(root, { kind: "pop", id: "Qwen", start: 1, end: 1 });
  FitPicker.resume(root, { kind: "pop", id: "Gone", start: 1, end: 1 });
  FitPicker.resume(root, null);
  pin("resume: тот же поиск в новой отрисовке получает клавиатуру и каретку; пропавший и никакой — ничего", log,
    [["focus", "build"], ["caret", "build", 2, 3], ["focus", "Qwen"], ["caret", "Qwen", 1, 1]]);
}
if (failed.length) { console.log(`\nFAILED (${failed.length}):`); process.exit(1); }
console.log(`js model fits OK: настоящий модуль в node, ${pins} пинов значениями`);
'''
node = find_node()
if not node:
    raise SystemExit('node required')
probe = ROOT / 'scripts' / '.probe_model_fits.tmp.mjs'
probe.write_text(PROBE)
try:
    harness = ROOT / 'scripts' / '_js_harness.mjs'
    result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                            env={**os.environ, 'JS_ROOT': str(ROOT / 'static/js'), 'JS_STUBS': 'utils'}, capture_output=True, text=True, timeout=120)
    print(result.stdout, end='')
    print(result.stderr, end='', file=sys.stderr)
finally:
    probe.unlink(missing_ok=True)
raise SystemExit(result.returncode)
