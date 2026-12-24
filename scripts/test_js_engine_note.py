#!/usr/bin/env python3
"""Actual engine-note.js: the one rule for what an engine's hover says (issue #52).

The owner: «в движках добавь поле куда могу пометки о движке написать… надо когда я на движки навожу мышь - чтобы я видел это описание».
The note lives once, with the engine catalog entry by its Permanent ID (rust/crates/admin/src/domain/engine_catalog.rs); every place an
engine is shown — the builder's shelf, the engine-icon rows of /models, /machine and /hf — joins the name and the note
by this one rule, so the three cannot drift apart. Pinned by value, each claim with its negative: a note joins on the next line; no note
(null, undefined, "" — absence, not a drawn emptiness) is the name alone, as before. The storage itself is pinned by the Rust unit tests
and the admin conformance; the renderers that read the rule are pinned by their own snapshots. What an engine is called and what it does
(engine-groups.js) is pinned here too.

Run: python3 scripts/test_js_engine_note.py
"""
import os
from pathlib import Path
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args
ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
const { EngineNote } = await import("../static/js/engine-note.js");
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
pin("имя и пометка — на следующей строке, одна на все места, где показан движок",
  EngineNote.join("llama.cpp", "Runs on the GPU"), "llama.cpp\nRuns on the GPU");
pin("пометка с переводами строк внутри сохраняет их", EngineNote.join("vLLM", "a\nb\nc"), "vLLM\na\nb\nc");
pin("negative: пометки нет — только имя, без пустой строки и без выдуманного «нет описания»",
  [EngineNote.join("llama.cpp", null), EngineNote.join("llama.cpp", undefined), EngineNote.join("llama.cpp", ""), EngineNote.join("llama.cpp")],
  ["llama.cpp", "llama.cpp", "llama.cpp", "llama.cpp"]);
pin("negative: не строка — не пометка (число, объект, массив не рисуются описанием)",
  [EngineNote.join("x", 1), EngineNote.join("x", { a: 1 }), EngineNote.join("x", ["a"]), EngineNote.join("x", false)],
  ["x", "x", "x", "x"]);
// issue #53: вкладка движка в окне ячейки читает ту же пометку из одного хранилища (строки runners).
pin("issue #53: noteOf читает пометку движка из строк по его постоянному ID",
  EngineNote.noteOf([{id:"ollama",note:"Runs on the GPU"},{id:"vllm"}], "ollama"), "Runs on the GPU");
pin("issue #53: пометка с переводами строк читается как есть",
  EngineNote.noteOf([{id:"x",note:"a\nb"}], "x"), "a\nb");
pin("issue #53 negative: строка без пометки — отсутствие, null, а не пустой текст",
  [EngineNote.noteOf([{id:"ollama"}], "ollama"), EngineNote.noteOf([{id:"ollama",note:""}], "ollama"), EngineNote.noteOf([{id:"ollama",note:null}], "ollama")],
  [null, null, null]);
pin("issue #53 negative: строк нет, или движок в них не назван — отсутствие, null, а не догадка",
  [EngineNote.noteOf(null, "ollama"), EngineNote.noteOf([], "ollama"), EngineNote.noteOf([{id:"vllm",note:"x"}], "ollama")],
  [null, null, null]);
pin("issue #53 negative: не строка — не пометка",
  [EngineNote.noteOf([{id:"x",note:1}], "x"), EngineNote.noteOf([{id:"x",note:{a:1}}], "x"), EngineNote.noteOf([{id:"x",note:["a"]}], "x")],
  [null, null, null]);
pin("isNote: пометка — только непустая строка",
  [EngineNote.isNote("a"), EngineNote.isNote(""), EngineNote.isNote(null), EngineNote.isNote(undefined), EngineNote.isNote(1), EngineNote.isNote({})],
  [true, false, false, false, false, false]);
// issue #143: пока владелец не написал пометку, у движка, чей раннер описан, — его собственное описание: слово строки (noteKey) словами страницы.
const WORDS = { runnerInferssdNote: "Takes a whole card" };
const words = (key) => WORDS[key] ?? key;
pin("issue #143: своё описание движка — слово его строки словами страницы; там, где пометки нет, of говорит его",
  [EngineNote.ownWords({ id: "inferssd", noteKey: "runnerInferssdNote" }, words), EngineNote.of({ id: "inferssd", noteKey: "runnerInferssdNote" }, words)],
  ["Takes a whole card", "Takes a whole card"]);
pin("issue #143: пометка владельца — первая: при ней своё описание не говорится",
  EngineNote.of({ id: "inferssd", noteKey: "runnerInferssdNote", note: "Mine" }, words), "Mine");
pin("issue #143 negative: слова, которого словарь не знает, нет — не описание, и само слово текстом не рисуется (/hf со своим словарём — имя, как раньше)",
  [EngineNote.ownWords({ id: "x", noteKey: "noSuchWord" }, words), EngineNote.of({ id: "x", noteKey: "noSuchWord" }, words),
   EngineNote.ownWords({ id: "x", noteKey: "runnerInferssdNote" }, () => "")],
  [null, null, null]);
pin("issue #143 negative: строка без слова, не строка вместо слова, слов страницы нет — отсутствие, null",
  [EngineNote.ownWords({ id: "x" }, words), EngineNote.ownWords({ id: "x", noteKey: 7 }, words), EngineNote.ownWords({ id: "x", noteKey: "runnerInferssdNote" }),
   EngineNote.ownWords(null, words), EngineNote.of({ id: "x" }, words)],
  [null, null, null, null, null]);
pin("issue #143: rowOf находит строку движка по его постоянному ID; нет строк или ID — null",
  [EngineNote.rowOf([{ id: "a" }, { id: "b", noteKey: "k" }], "b"), EngineNote.rowOf(null, "b"), EngineNote.rowOf([{ id: "a" }], "b")],
  [{ id: "b", noteKey: "k" }, null, null]);
// The program's own rows (contract/controller.json, held equal to the program by rust/crates/admin/tests/contract.rs): every word of a
// runner's own description stands in every language of the dictionary, so no page draws the word or another language in its place.
const { readFileSync } = await import("node:fs");
const { allMessages, LANGS, translate } = await import("../static/js/i18n-data.js");
const tables = await allMessages();
const described = JSON.parse(readFileSync(new URL("../contract/controller.json", import.meta.url), "utf8")).runners.filter((row) => row.noteKey);
pin("issue #143: в таблице программы описание есть у InferSSD", described.map((row) => [row.id, row.noteKey]), [["inferssd", "runnerInferssdNote"]]);
pin("issue #143: слово описания раннера стоит во всех языках словаря, у каждого — своё, а не английское",
  described.flatMap((row) => LANGS.map(({ code }) => [row.id, code, (() => { const said = tables[code]?.[row.noteKey];
    return EngineNote.isNote(said) && (code === "en" || said !== tables.en[row.noteKey]); })()])),
  described.flatMap((row) => LANGS.map(({ code }) => [row.id, code, true])));
// #447: the package's own words of benefits, costs, needs and fields, as a page reads them from a registry row (`words`, #443). A package
// that said none has none: the page keeps the dictionary word its row names, and where there is none either, says nothing — no text is made up.
const { EngineWords, FieldWords } = await import("../static/js/engine-words.js");
const spoken = { words: { benefits: { en: "Runs locally", ru: "Работает у вас" }, minus: { en: "Slow start" }, needs: { en: "needs a GGUF" },
  fields: { WHISPER_MODEL: { en: "Model size", ru: "Размер модели" }, OTHER: { en: "Other" } } } };
pin("#447: слово пакета читается на языке страницы, а если на нём не сказано, — по-английски",
  [EngineWords.said(spoken, "benefits", "ru"), EngineWords.said(spoken, "minus", "ru"), EngineWords.said(spoken, "needs", "de")],
  ["Работает у вас", "Slow start", "needs a GGUF"]);
pin("#447 negative: пакет не сказал слова — null, а не пустая строка и не слово другого движка; строка без `words`, не объект, массив — то же",
  [EngineWords.said({ id: "x" }, "benefits", "en"), EngineWords.said(spoken, "about", "en"), EngineWords.said(null, "benefits", "en"),
   EngineWords.said({ words: [] }, "benefits", "en"), EngineWords.said({ words: "x" }, "benefits", "en"), EngineWords.said({ words: { benefits: { ru: "только русский" } } }, "benefits", "de"),
   EngineWords.said({ words: { benefits: { en: "" } } }, "benefits", "en")],
  [null, null, null, null, null, null, null]);
pin("#447 negative: `fields` — не слово, а карта слов: said не отдаёт её как текст, а слово поля берёт только field()",
  [EngineWords.said(spoken, "fields", "en"), EngineWords.said(spoken, "constructor", "en"), EngineWords.said(spoken, "__proto__", "en")], [null, null, null]);
pin("#447: слово поля — на языке страницы, иначе английское; поля, которого пакет не называл, — нет",
  [EngineWords.field(spoken, "WHISPER_MODEL", "ru"), EngineWords.field(spoken, "WHISPER_MODEL", "de"), EngineWords.field(spoken, "MISSING", "en"),
   EngineWords.field({ words: {} }, "WHISPER_MODEL", "en"), EngineWords.field(null, "WHISPER_MODEL", "en"), EngineWords.field(spoken, "constructor", "en"),
   EngineWords.field(spoken, "__proto__", "en"), EngineWords.field(spoken, "", "en"),
   EngineWords.field({ words: { fields: { F: { ru: "только по-русски" } } } }, "F", "de")],
  ["Размер модели", "Model size", null, null, null, null, null, null, null]);
const say = (key) => `«${key}»`;
pin("#447: строка слов — сначала слова пакета, потом слово словаря, которое называет строка (`benefitsKey`); обоих нет — null",
  [EngineWords.line({ ...spoken, benefitsKey: "oldKey" }, "benefits", "en", say), EngineWords.line({ benefitsKey: "oldKey" }, "benefits", "en", say),
   EngineWords.line({ minusKey: "k" }, "minus", "ru", say), EngineWords.line({ id: "x" }, "benefits", "en", say), EngineWords.line(spoken, "needs", "en", say)],
  ["Runs locally", "«oldKey»", "«k»", null, "needs a GGUF"]);
pin("#447 negative: ключ не строка или пустой, нет функции слов, слов нет и у словаря — null; чужая часть (`needsKey` для `benefits`) не берётся",
  [EngineWords.line({ benefitsKey: 7 }, "benefits", "en", say), EngineWords.line({ benefitsKey: "" }, "benefits", "en", say),
   EngineWords.line({ benefitsKey: "k" }, "benefits", "en"), EngineWords.line({ benefitsKey: "k" }, "benefits", "en", () => ""),
   EngineWords.line({ needsKey: "k" }, "benefits", "en", say), EngineWords.line(null, "benefits", "en", say)],
  [null, null, null, null, null, null]);
const registry = new FieldWords();
registry.register([{ id: "a" }, spoken, { words: { fields: { WHISPER_MODEL: { en: "Second say" }, LATE: { en: "Late" } } } }]);
pin("#447: реестр слов полей — первая строка, что назвала поле, говорит его; язык страницы, иначе английский",
  [registry.of("WHISPER_MODEL", "ru"), registry.of("WHISPER_MODEL", "de"), registry.of("LATE", "en"), registry.of("OTHER", "en")],
  ["Размер модели", "Model size", "Late", "Other"]);
registry.register([{ id: "b" }]);
pin("#447 negative: реестр заменяется целиком — слова строк, которых больше нет, не остаются; поля нет — null",
  [registry.of("WHISPER_MODEL", "en"), registry.of("LATE", "en"), registry.of("", "en"), registry.of(undefined, "en")], [null, null, null, null]);
pin("#447 negative: ответ без списка строк (не массив, null) — пустой реестр, не бросок; лишнее в списке (null, строка) пропускается",
  [(registry.register(null), registry.of("OTHER", "en")), (registry.register({ words: 1 }), registry.of("OTHER", "en")),
   (registry.register([null, "x", 7, spoken]), registry.of("OTHER", "en"))], [null, null, "Other"]);
// EngineGroups: what every page calls an engine and says that it does — the table «Engine IDs» of /engines first of all (#760). The jobs are
// those of the program's own rows, so a runner whose package names another job moves this pin with it.
globalThis.__stubReturns = { "i18n.t": (key, vars = {}) => translate("en", key, vars) };
globalThis.__stubValues = { "i18n.lang": "en" };
const { EngineGroups } = await import("../static/js/engine-groups.js");
const runners = JSON.parse(readFileSync(new URL("../contract/controller.json", import.meta.url), "utf8")).runners;
const row = (id, more = {}) => ({ ...runners.find((one) => one.id === id), registered: true, ...more });
pin("#760: работы движка — из слов его пакета, в порядке словаря работ, как бы их ни назвала строка",
  [EngineGroups.jobs(row("llama-server")), EngineGroups.jobs(row("moonshine")), EngineGroups.jobs(row("moonshine", { jobs: ["tts", "asr"] }))],
  [["llm"], ["asr", "tts"], ["asr", "tts"]]);
pin("#760: работы движка — словами словаря, через точку", EngineGroups.jobsSaid(row("moonshine")), `${tables.en.jobAsr} · ${tables.en.jobTts}`);
pin("#760: движок по ссылке — тоже движок: его пакет называет работу сам", EngineGroups.jobs({ id: "fork", package: "link", jobs: ["llm"] }), ["llm"]);
pin("#760 negative: у Ollama работу называют модели, у строки без работ её нет, запись каталога ничего не запускает — ни одной работы, а не «чат» наугад",
  [EngineGroups.jobs(row("ollama")), EngineGroups.jobs({ id: "llama-server", registered: true }), EngineGroups.jobs({ id: "whisper", registered: false, jobs: ["asr"] }),
   EngineGroups.jobs(null), EngineGroups.jobs(row("moonshine", { jobs: ["dance"] })), EngineGroups.jobsSaid(row("ollama"))], [[], [], [], [], [], ""]);
pin("#760: имя движка — слово владельца, потом слово пакета, потом слово словаря, потом сам ID",
  [EngineGroups.label({ id: "x", name: "Mine", words: { name: { en: "Package" } }, labelKey: "runnerVllm" }), EngineGroups.label({ id: "x", words: { name: { en: "Package" } }, labelKey: "runnerVllm" }),
   EngineGroups.label({ id: "x", labelKey: "runnerVllm" }), EngineGroups.label({ id: "x" })], ["Mine", "Package", tables.en.runnerVllm, "x"]);
pin("#760: путь к движку и к его командам; знаки в ID не ломают адрес, без движка адрес чистый",
  [EngineGroups.href("engines", "my engine&co"), EngineGroups.href("params", "vllm"), EngineGroups.href("params"), EngineGroups.href("engines")],
  ["/engines?engine=my+engine%26co", "/params?engine=vllm", "/params", "/engines"]);
if (failed.length) { console.log(`\nFAILED (${failed.length}):`); process.exit(1); }
console.log(`js engine note OK: настоящий модуль в node, ${pins} пинов значениями`);
'''
node = find_node()
if not node:
    raise SystemExit('node required')
probe = ROOT / 'scripts' / '.probe_engine_note.tmp.mjs'
probe.write_text(PROBE)
try:
    harness = ROOT / 'scripts' / '_js_harness.mjs'
    result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                            env={**os.environ, 'JS_ROOT': str(ROOT / 'static/js'), 'JS_STUBS': 'i18n'}, capture_output=True, text=True, timeout=120)
    print(result.stdout, end='')
    print(result.stderr, end='', file=sys.stderr)
finally:
    probe.unlink(missing_ok=True)
raise SystemExit(result.returncode)
