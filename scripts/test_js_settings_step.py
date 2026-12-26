#!/usr/bin/env python3
"""The table of the «Settings» step of a machine's page (issue #752): one setting a row, drawn alike for a saved assembly and for a new one.

The modules are the page's own, with the English words; the page they are laid into is a small one (_js_dom.mjs), and what a browser alone can say —
widths, what scrolls, a real key — is the real browser's (test_js_settings_step_chrome.py). Every alias here has an ID as the controller gives it
(«u-…»): nothing may know a setting by its ID.

Run: python3 scripts/test_js_settings_step.py
"""
import json
import sys

from _js_pins import run as js_run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { setTimeout as later } from "node:timers";
import { pathToFileURL } from "node:url";
import { Page, seen, seenIn } from "./_js_dom.mjs";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const { setLang } = await j("i18n.js");
const { AliasCatalog } = await j("alias-catalog.js");
const { BuildAliasValues } = await j("build-values.js");
const { SettingNumber, SettingScale, ShareScale, WindowScale } = await j("settings-scale.js");
const { SettingsMain } = await j("settings-main.js");
const { SettingRow } = await j("settings-model.js");
const { SettingField } = await j("settings-field.js");
const { SettingNote } = await j("settings-note.js");
const { SettingsTable } = await j("settings-table.js");
const { SettingsView } = await j("settings-view.js");
const { SettingsCommand } = await j("settings-command.js");
const { SettingsHead } = await j("settings-head.js");
const { SettingsHands } = await j("settings-hands.js");
const { SettingsPaint } = await j("settings-paint.js");
const { SettingsFit } = await j("settings-fit.js");
const { HeldControl } = await j("held-control.js");
const { IsolatedWords } = await j("isolated-words.js");
const { SavedNow } = await j("saved-now.js");
const { ValueCombo } = await j("value-combo.js");
// The page's own timers do not hold the run (_js_globals.mjs); this one does.
const settle = () => new Promise((done) => later(done, 2));

const num = (min, max, integer = true) => ({ type: "number", min, max, integer });
const on = (words, more = {}) => ({ E3: { words, ...more } });
const ALIASES = [
  { id: "u-01", name: "Context window", group: "g-a", place: 0, role: "context", template: num(0, 2097152), commands: { E3: { words: ["--ctx-size", "{v}"] }, E9: { words: ["--max-len", "{v}"] } }, comment: "How much the model keeps in mind. More takes memory." },
  { id: "u-02", name: "Parallel requests", group: "g-a", place: 1, role: "parallel", template: num(1, 64), commands: on(["--parallel", "{v}"]), comment: "How many people are answered at once." },
  { id: "u-03", name: "Batch size", group: "g-a", place: 2, role: "batch", template: num(1, 999999), commands: on(["--batch-size", "{v}"]), comment: "Tokens read at once" },
  { id: "u-04", name: "Threads", group: "g-a", place: 3, role: "threads", template: num(1, 256), commands: on(["--threads", "{v}"]), comment: "" },
  { id: "u-05", name: "KV cache type", group: "g-b", place: 0, role: "kv-cache", template: { type: "list" }, commands: { E3: { words: ["-ctk", "{v}", "-ctv", "{v}"], choices: ["f32", "f16", "q8_0"] } }, comment: "Numbers of the cache.",
    valueNotes: [{ value: "f16", note: "Half the size." }] },
  { id: "u-06", name: "Embedding mode", group: "g-b", place: 1, role: "embedding-mode", template: { type: "boolean" }, commands: { E3: { on: ["--embedding"], off: [] } }, comment: "Vectors instead of words." },
  { id: "u-07", name: "Continuous batching", group: "g-b", place: 2, role: "", template: { type: "boolean" }, commands: { E3: { on: ["--cont-batching"], off: ["--no-cont-batching"] } }, comment: "" },
  { id: "u-08", name: "Temperature", group: "g-c", place: 0, role: "", template: num(0, 2, false), commands: { E3: { words: ["--temp", "{v}"] }, E9: { words: ["--temperature", "{v}"] } }, comment: "How bold the words are." },
  { id: "u-09", name: "Nucleus", group: "g-c", place: 1, role: "", template: num(0, 1, false), commands: on(["--top-p", "{v}"]), comment: "" },
  { id: "u-10", name: "First words", group: "g-c", place: 2, role: "", template: num(0, 999), commands: on(["--top-k", "{v}"]), comment: "" },
  { id: "u-11", name: "Least share", group: "g-c", place: 3, role: "", template: num(0, 1, false), commands: on(["--min-p", "{v}"]), comment: "" },
  { id: "u-12", name: "Projector", group: "g-c", place: 4, role: "", template: { type: "file", extensions: [".gguf"] }, commands: on(["--mmproj", "{v}"], { places: { ram: ["--cpu-moe", "{v}"] } }), comment: "" },
];
const ANSWER = {
  groups: [{ id: "g-a", label: "Work", order: 0 }, { id: "g-b", label: "Memory", order: 1 }, { id: "g-c", label: "Words", order: 2 }],
  aliases: ALIASES, unread: 0,
  roles: ["context", "parallel", "batch", "threads", "kv-cache", "embedding-mode"].map((id) => ({ id, holder: ALIASES.find((one) => one.role === id).id })),
  engineIds: [{ number: "E3", engine: "llama-server", name: "", fromCommands: true }, { number: "E9", engine: "vllm", name: "", fromCommands: true }],
};
const catalog = new AliasCatalog(ANSWER);
const aliasesOf = (number) => new BuildAliasValues(catalog, number);
const E3 = aliasesOf("E3");
const alias = (id) => catalog.alias(id);
/** A row of setting `id` as a host makes it. */
const row = (id, value, more = {}) => {
  const one = alias(id), refusal = value === undefined ? null : E3.refusal(one, value);
  return new SettingRow({ alias: one, command: E3.command(one), value: refusal ? undefined : value, refusal: refusal ? { ...refusal, word: String(value) } : null, editable: true, ...more });
};
const AUTO = { word: "262144", note: "bvFromFile", zero: true };
const hooks = { row: (one) => `data-t="r" data-t-id="${one.id}"`, group: (id) => `data-t="g" data-t-id="${id}"`, control: (id) => `id="bv-${id}" data-v="${id}"`, word: (id, word) => `data-v="${id}" data-w="${word}"`,
  advice: (id) => `data-advice="${id}"`, missed: () => "", tab: (id) => `data-t="tab" data-t-id="${id}"`, find: () => 'data-t="find"', line: (state) => `data-t="line" data-t-state="${state}"` };
/** Every setting of E3 as a row: `values` by ID, `more` what else a host knows of one. */
const rowsOf = (values, more = {}) => E3.aliases.map((one) => row(one.id, values[one.id], more[one.id] || {}));
const table = (rows, { starred = [], view = new SettingsView(), ...rest } = {}) => new SettingsTable({ rows, main: new SettingsMain(E3, (id) => starred.includes(id)), view, catalog,
  star: (one) => `<button type="button" class="cws-star" data-star="${one.id}"></button>`, hooks, key: "c1", number: "E3", trained: 262144, ...rest });
const all = () => { const view = new SettingsView(); view.pick("all"); return view; };
const page = (html) => new Page(`<div data-setting-room><div data-setting-list>${html}</div></div>`);
const cells = (el) => ({ name: seen(el.querySelector(".sr-name")), box: (() => { const box = el.querySelector(".sr-field input"); return box ? box.value || `(${box.placeholder})` : seen(el.querySelector(".sr-field")); })(),
  note: seen(el.querySelector(".sr-note")), line: seen(el.querySelector(".sr-line")) });
const groups = (doc) => doc.querySelectorAll(".setting-group").map((group) => [seen(group.querySelector(".setting-group-head")), group.querySelectorAll(".sr-name").map(seen)]);
const reset = () => { ValueCombo.state = { id: "", active: -1 }; };
"""


def pin(name, expr, expected, message, setup=""):
    return (name, setup, expr, json.dumps(expected, ensure_ascii=False), message)


WINDOWS = {"4096": 0, "6000": 0.551, "131072": 5, "200576": 5.614, "262144": 6, "1048576": 6, "2048": 0, "": 0}

PINS = [
    # ── числа и ползунки ──
    pin("spaced", '["4096", "40960", "262144", "-262144", "2097152", "0.95", "1.0", "f16", "", undefined].map((one) => SettingNumber.spaced(one))',
        ["4096", "40 960", "262 144", "-262 144", "2 097 152", "0.95", "1.0", "f16", "", ""], "пробел в тысячах стоит с 5 цифр и только у целого числа"),
    pin("bare", '["262 144", "262\\u00a0144", " 131072 ", "1 2", "12 34", "a b", ""].map((one) => SettingNumber.bare(one))',
        ["262144", "262144", "131072", "1 2", "12 34", "a b", ""], "вставленное с пробелами в тысячах — то же число, а «1 2» остаётся как набрано и получит отказ"),
    pin("window_points", '''[262144, 40960, 128000, 500000, 2097152, 8192].map((n) => WindowScale.of(n).points)''',
        [[4096, 8192, 16384, 32768, 65536, 131072, 262144], [4096, 8192, 16384, 32768, 40960], [4096, 8192, 16384, 32768, 65536, 128000],
         [4096, 8192, 16384, 32768, 65536, 131072, 262144, 500000], [4096, 8192, 16384, 32768, 65536, 131072, 262144, 524288, 1048576, 2097152], [4096, 8192]],
        "точки окна — от 4096 вдвое, последняя — обученное окно, даже если оно не степень двойки"),
    pin("window_none", '[0, undefined, 512, 2048, 4096, 8191].map((n) => WindowScale.of(n))', [None] * 6, "окно модели неизвестно или меньше 8192 — ползунка нет"),
    pin("window_places", 'Object.fromEntries(%s.map((word) => [word, Number(WindowScale.of(262144).at(word).toFixed(3))]))' % json.dumps(list(WINDOWS)), WINDOWS,
        "место ручки — по log2: число между точками стоит между ними, больше обученного — у края"),
    pin("window_walk", '''(() => { const s = WindowScale.of(40960); return { up: ["", "4096", "6000", "32768", "40960"].map((one) => s.next(one, 1)), down: ["40960", "33000", "6000", "4096", ""].map((one) => s.next(one, -1)),
        ends: [s.end(-1), s.end(1)], near: [0, 0.4, 0.6, 3.1, 3.3].map((at) => s.word(at)) }; })()''',
        {"up": ["4096", "8192", "8192", "40960", "40960"], "down": ["32768", "32768", "4096", "4096", "4096"], "ends": ["4096", "40960"], "near": ["4096", "4096", "8192", "32768", "40960"]},
        "клавиша ведёт окно от точки к точке, мышь — к ближайшей"),
    pin("share", '''(() => { const t = ShareScale.of(alias("u-08").template), p = ShareScale.of(alias("u-09").template); return { none: [alias("u-10").template, alias("u-03").template, { type: "number", min: 0 }, { type: "number", min: null, max: 1 }, num(0, 2)].map((one) => ShareScale.of(one)),
        steps: [t.step, p.step], up: [t.next("0.7", 1), t.next("1.9", 1), t.next("2", 1), p.next("0.95", 1), p.next("0.29", 1)], down: [t.next("0", -1), t.next("0.3", -1)], word: [t.word(0.30000001), p.word(0.123)], at: [t.at("9"), t.at("x"), t.at("")], both: (() => { const s = ShareScale.of(num(-2, 2, false)); return [s.at(""), s.next("", 1), s.next("", -1), s.end(-1)]; })() }; })()''',
        {"none": [None] * 5, "steps": [0.1, 0.01], "up": ["0.8", "2", "2", "0.96", "0.3"], "down": ["0", "0.2"], "word": ["0.3", "0.12"], "at": [2, 0, 0], "both": [0, "0.1", "-0.1", "-2"]},
        "ползунок доли есть только у дробного числа с двумя границами, верхняя не больше 2; шаг 0,1 до 2 и 0,01 до 1, без хвостов вида 0.30000000000000004; без значения он стоит на 0, а не у нижней границы −2"),
    pin("scale_by_name", '''[WindowScale.of(40960), ShareScale.of(alias("u-08").template)].map((s) => { const back = SettingScale.of(s.name); return [s.name, back.min === s.min && back.max === s.max, back.end(1)]; })''',
        [["window:40960", True, "40960"], ["share:0:2", True, "2"]], "ползунок узнаёт свою шкалу по имени, которое написал сам"),

    # ── «Главное» ──
    pin("main_by_meaning", '''(() => { const of = (number, starred = []) => { const main = new SettingsMain(aliasesOf(number), (id) => starred.includes(id)); return [...main.kinds]; }; return { E3: of("E3"), E9: of("E9"), starred: of("E3", ["u-03", "u-01", "u-08"]) }; })()''',
        {"E3": [["u-01", "window"], ["u-02", "requests"], ["u-05", "cache"], ["u-08", "temperature"], ["u-09", "topP"], ["u-10", "topK"], ["u-11", "minP"]], "E9": [["u-01", "window"], ["u-08", "temperature"]],
         "starred": [["u-01", "window"], ["u-02", "requests"], ["u-05", "cache"], ["u-08", "temperature"], ["u-09", "topP"], ["u-10", "topK"], ["u-11", "minP"], ["u-03", ""]]},
        "«Главное» собрано по роли и по флагу, а не по ID и имени: --temp и --temperature — одна настройка; нет команды на айдишнике — нет строки; звезда добавляет своё в конец, а у стоящих там и так ничего не меняет: окно со звездой остаётся окном, с ползунком"),
    pin("main_in_order", '''(() => { const of = (ids, starred = []) => new SettingsMain(E3, (id) => starred.includes(id)).inOrder(rowsOf({}).filter((row) => ids.includes(row.id))).map((row) => row.id); return [of(["u-03", "u-04", "u-05", "u-08"]), of(["u-01", "u-03", "u-04", "u-07"], ["u-07"]), of([])]; })()''',
        [["u-05", "u-08", "u-03", "u-04"], ["u-01", "u-07", "u-03", "u-04"], []], "строки по порядку таблицы: сначала «Главное» в его порядке, потом остальные, как они стоят на /params; каждая один раз"),

    # ── строка: слова ──
    pin("a_row", '''cells(page(table(rowsOf({}, { "u-01": { auto: AUTO, line: ["--ctx-size", "262144"] } })).html()).querySelector('[data-setting-row="u-01"]'))''',
        {"name": "Context window", "box": "(262 144)", "note": "From the model file. How much the model keeps in mind.", "line": "--ctx-size 262144"},
        "незаданное окно показывает число, которое придёт само, называет источник и стоит со словами команды; пояснение — первая фраза"),
    pin("typed_and_spaced", '''(() => { const all = table(rowsOf({ "u-01": "131072", "u-03": "20480" })), doc = page(all.html()); return ["u-01", "u-03"].map((id) => cells(doc.querySelector(`[data-setting-row="${id}"]`)).box); })()''',
        ["131 072", "20480"], "в «Главном» число стоит с пробелом в тысячах, в остальных полях — как набрано"),
    pin("tips", '''(() => { const doc = page(table(rowsOf({ "u-03": "9", "u-05": "f16" }), { view: all() }).html()); const tip = (id, sel) => doc.querySelector(`[data-setting-row="${id}"] ${sel}`).getAttribute("title"); return [tip("u-03", "input"), tip("u-08", ".sr-field input"), tip("u-01", ".sr-name"), tip("u-04", "input"), tip("u-05", ".vc-input"), tip("u-12", "input")]; })()''',
        ["whole number, 1–999 999", "number, 0–2", "Context window. How much the model keeps in mind. More takes memory.", "whole number, 1–256", "f16 — Half the size.", "File · .gguf"],
        "границы стоят в подсказке поля, пояснение целиком — в подсказке имени, пояснение выбранного варианта — в подсказке поля (#692)"),
    pin("list_buttons", '''(() => { const doc = page(table(rowsOf({ "u-05": "f16" })).html()), either = doc.querySelector("[data-setting-either]"); const long = new SettingRow({ alias: { ...alias("u-05"), id: "u-x" }, command: { words: ["-x", "{v}"], choices: ["a-very-long-variant", "another-long-variant"] }, value: "another-long-variant", editable: true });
        return { either: either.dataset.settingEither, buttons: either.querySelectorAll(".ui-seg-opt").map((one) => [seen(one), one.getAttribute("aria-pressed"), one.getAttribute("title")]), list: either.querySelectorAll(".vc-opt").map((one) => one.dataset.vcValue), long: new SettingField(long, { meaning: "", hooks }).html().includes("data-setting-either") }; })()''',
        {"either": "u-05", "buttons": [["f32", "false", None], ["f16", "true", "Half the size."], ["q8_0", "false", None], ["—", "false", "Not set: the engine decides"]], "list": ["", "f32", "f16", "q8_0"], "long": False},
        "список в «Главном» — кнопки со всеми вариантами и «—», рядом тот же список для узкой колонки; больше 30 знаков в вариантах — сразу список; пояснение варианта стоит в подсказке его кнопки"),
    pin("list_measured", '''(() => { const of = (lists) => { const doc = page(table(rowsOf({}), { lists: new Set(lists) }).html()); return doc.querySelector("[data-setting-either]").classList.contains("is-list"); };
        const other = page(new SettingField(row("u-05", "f16"), { meaning: null, hooks }).html()); return [of([]), of(["u-05"]), !!other.querySelector("[data-setting-either]"), !!other.querySelector(".vc-input")]; })()''',
        [False, True, False, True], "ряд, который при замере не вошёл в колонку, рисуется списком сразу, без мигания; список вне «Главного» — всегда список"),
    pin("own_word", '''(() => { const one = row("u-05", undefined, { value: "q4_0" }); const doc = page(new SettingField(one, { meaning: "cache", hooks }).html()); return doc.querySelectorAll(".ui-seg-opt").map((b) => [seen(b), b.getAttribute("aria-pressed")]); })()''',
        [["f32", "false"], ["f16", "false"], ["q8_0", "false"], ["q4_0", "true"], ["—", "false"]], "значение не из списка (#692) стоит своей нажатой кнопкой"),
    pin("switch", '''(() => { const doc = page(table(rowsOf({ "u-07": true })).html()); return doc.querySelector('[data-setting-row="u-07"]').querySelectorAll(".ui-seg-opt").map((b) => [seen(b), b.getAttribute("aria-pressed"), b.dataset.w]); })()''',
        [["on", "true", "1"], ["off", "false", "0"], ["—", "false", ""]], "переключатель: вкл, выкл и «—»"),
    pin("clear", '''(() => { const has = (id, value, more) => new SettingField(row(id, value, more), { meaning: more?.meaning ?? null, hooks }).html().includes("data-setting-clear"); return { set: has("u-03", "9"), none: has("u-03"), auto: has("u-01", undefined, { auto: AUTO }), caravan: has("u-03", "2048", { from: "caravan" }), wrong: has("u-08", "9"), fromSet: has("u-03", "9", { from: "set" }), main: has("u-08", "1", { meaning: "temperature" }) }; })()''',
        {"set": True, "none": False, "auto": False, "caravan": False, "wrong": True, "fromSet": True, "main": True}, "«×» стоит только у значения человека или набора: у пустого поля и у значения Каравана убирать нечего"),
    pin("nudge_shut", '''(() => { const of = (value, more) => { const doc = page(new SettingField(row("u-02", value, more), { meaning: "requests", hooks }).html()); return doc.querySelectorAll("[data-setting-nudge]").map((b) => b.disabled); }; return [of(undefined), of("1"), of("2"), of("64"), of("4", {})]; })()''',
        [[True, False], [True, False], [False, False], [False, True], [False, False]], "«−» закрыта без значения и при 1, «+» — у верхней границы"),
    pin("window_hand", '''(() => { const of = (trained, value, more) => { const doc = page(new SettingField(row("u-01", value, more), { meaning: "window", trained, hooks }).html()), s = doc.querySelector("[data-setting-slide]"); return s && [s.dataset.settingSlide, s.classList.contains("is-unset"), s.getAttribute("aria-valuetext"), Number(Number(s.value).toFixed(2))]; };
        return [of(262144, undefined, { auto: AUTO }), of(262144, "6000"), of(262144, undefined), of(0, "4096"), of(2048, "2048"), of(4194304, "4096")]; })()''',
        [["window:262144", False, "262 144", 6], ["window:262144", False, "6000", 0.55], ["window:262144", True, "not set", 0], None, None, ["window:2097152", False, "4096", 0]],
        "ползунок окна стоит на числе, которое придёт само; без числа он пустой; обученного окна нет или оно мало — ползунка нет, поле остаётся; дальше границы шаблона он не ведёт"),
    pin("cache_help", '''await (async () => { const one = (comment, command = E3.command(alias("u-02"))) => new SettingRow({ alias: { ...alias("u-02"), name: "Talk", role: "cache-ram", comment }, command, value: undefined, editable: true });
        const said = []; for (const lang of ["en", "zh", "es", "de", "ru", "ar"]) { await setLang(lang); const { tip } = one("Mine. More."); said.push([tip.startsWith("Talk. Mine. More.\\n"), ["Basalt", "8192", "-1", "0"].every((word) => tip.includes(word))]); }
        await setLang("en"); return [said.every((two) => two.every(Boolean)), one("Mine. More.").brief, one("").brief, one("").tip.startsWith("Talk\\n"), row("u-03").tip]; })()''',
        [True, "Mine.", "Conversation cache in RAM (MiB).", True, "Batch size. Tokens read at once"],
        "у кэша разговоров в подсказке строки стоят его умолчания и пределы на каждом движке, на 6 языках: пустое поле там значит своё умолчание (#660); пояснения с /params нет — первая фраза берётся оттуда"),
    pin("first_sentence", '''["Share of memory, e.g. 0.90. More.", "Веса в ОЗУ, т. е. медленнее. Ещё.", "Глубже (т. е. 3). Ещё.", "Tokens read at once\\nmore.", "none uses one card. row splits.", "Window × 0.5! More.", "Why? Because.", "Шаг A. Ещё. Дальше.", "Слово"]
        .map((comment) => new SettingRow({ alias: { ...alias("u-02"), comment }, command: E3.command(alias("u-02")), value: undefined, editable: true }).brief)''',
        ["Share of memory, e.g. 0.90.", "Веса в ОЗУ, т. е. медленнее.", "Глубже (т. е. 3).", "Tokens read at once", "none uses one card.", "Window × 0.5!", "Why?", "Шаг A. Ещё.", "Слово"],
        "в строке стоит первая фраза пояснения целиком: точка после одной буквы («e.g.», «т. е.») её не кончает"),
    pin("said_in_words", '''(() => { const rows = rowsOf({ "u-01": "131072", "u-06": false, "u-02": "4" }, Object.fromEntries(ALIASES.map((one) => [one.id, { editable: false, ...(one.id === "u-04" ? { auto: { word: "12", note: "bvFromPlace" } } : one.id === "u-08" ? { advice: "1.0" } : {}) }]))); const view = new SettingsView(); view.offs = true;
        const doc = page(table(rows, { view }).html()); return { inputs: doc.querySelectorAll("input").length, presses: doc.querySelectorAll(".sr-field button, .sr-note button").length, said: ["u-01", "u-02", "u-06", "u-04", "u-08"].map((id) => cells(doc.querySelector(`[data-setting-row="${id}"]`)).box), advice: cells(doc.querySelector('[data-setting-row="u-08"]')).note }; })()''',
        {"inputs": 0, "presses": 0, "said": ["131 072", "4", "off", "12", "—"], "advice": "model advice 1.0"}, "правка закрыта: значения стоят словами, ни поля, ни кнопки «взять» нет"),
]

# ── место пояснения: первое, что подходит (ошибка → чужое число → «было» → совет → источник) ──
NOTES = '''(() => { const say = (id, value, more = {}, main = false) => { const el = page(new SettingNote(row(id, value, more), { main, hooks, name: "c1" }).html()).querySelector(".sr-note"); return [el.classes.slice(1).join(" "), seen(el)]; };
  const met = "2048";
  return { wrong: say("u-08", "9", { met, changed: true, base: "0.7", advice: "1.0" }), notWhole: say("u-03", "1.5"), notNumber: say("u-03", "много"), met: say("u-03", "9", { met, changed: true, base: "7" }), was: say("u-08", "0.3", { changed: true, base: "0.7" }),
    wasAdvice: say("u-08", "0.3", { changed: true, base: "0.7", advice: "1.0" }), wasTaken: say("u-08", "1", { changed: true, base: "0.7", advice: "1.0" }), wasNothing: say("u-08", "0.3", { changed: true }), wasAuto: say("u-01", "131072", { changed: true, auto: AUTO }),
    cleared: say("u-01", undefined, { changed: true, base: "131072", auto: AUTO }), wasSwitch: say("u-07", true, { changed: true, base: false }), advice: say("u-08", "0.7", { advice: "1.0" }), adviceSet: say("u-08", "0.7", { advice: "1.0", from: "set" }, true), taken: say("u-08", "1", { advice: "1.0" }), file: say("u-01", undefined, { auto: AUTO }),
    place: say("u-04", undefined, { auto: { word: "12", note: "bvFromPlace" } }), set: say("u-08", "0.7", { from: "set" }, true), setUnder: say("u-08", "0.7", { from: "set" }), caravan: say("u-02", "1", { from: "caravan" }, true), plain: say("u-08", "0.7"), bare: say("u-04", "8") }; })()'''
PINS += [
    pin("the_place_of_the_words", NOTES, {
        "wrong": ["is-refused", "Out of range: 0–2."], "notWhole": ["is-refused", "Whole numbers only."], "notNumber": ["is-refused", "Not a number."],
        "met": ["is-met", "Currently saved: 2048"], "was": ["is-was", "was 0.7"], "wasAdvice": ["is-was", "was 0.7 model advice 1.0 · take"], "wasTaken": ["is-was", "was 0.7"], "wasNothing": ["is-was", "was not set"],
        "wasAuto": ["is-was", "was 262 144"], "cleared": ["is-was", "was 131 072"], "wasSwitch": ["is-was", "was off"], "advice": ["is-advice", "model advice 1.0 · take"], "adviceSet": ["is-advice", "model advice 1.0 · take"],
        "taken": ["", "Model advice. How bold the words are."], "file": ["", "From the model file. How much the model keeps in mind."], "place": ["", "From the place."], "set": ["", "From the set. How bold the words are."],
        "setUnder": ["", "How bold the words are."], "caravan": ["", "Set by the caravan. How many people are answered at once."], "plain": ["", "How bold the words are."], "bare": ["", ""]},
        "на месте пояснения стоит первое, что подходит: ошибка, чужое сохранённое число, «было», совет, источник с первой фразой"),
    pin("described", '''(() => { const doc = page(table(rowsOf({ "u-08": "9", "u-03": "9" }, { "u-03": { met: "7", changed: true, base: "5" } })).html()); return ["u-08", "u-03", "u-02"].map((id) => { const box = doc.querySelector(`[data-setting-row="${id}"] input`), by = box.getAttribute("aria-describedby"); return [box.getAttribute("aria-invalid"), by && seen(doc.querySelector(`[id="${by}"]`))]; }); })()''',
        [["true", "Out of range: 0–2."], [None, "Currently saved: 7"], [None, None]], "программа чтения с экрана слышит у поля причину отказа и чужое сохранённое число"),
    pin("refused_whole", '''(() => { const el = page(new SettingNote(row("u-08", "9"), { hooks, name: "c1" }).html()).querySelector(".sr-note"); return [seen(el), el.getAttribute("title")]; })()''',
        ["Out of range: 0–2."] * 2, "причина отказа целиком стоит и в подсказке: в узкой колонке её конец не виден"),
    pin("looks", '''(() => { const doc = page(table(rowsOf({ "u-07": false, "u-08": "0.7", "u-12": "p.gguf" }, { "u-01": { auto: AUTO }, "u-12": { changed: true } }), { view: all() }).html()); return ["u-07", "u-08", "u-01", "u-03", "u-12"].map((id) => doc.querySelector(`[data-setting-row="${id}"]`).classes.slice(1).join(" ")); })()''',
        ["is-off", "is-set is-main", "is-auto is-main is-wide", "is-none is-wide", "is-set is-changed"], "вид строки: выключенная и незаданная тусклые, число, которое придёт само, ярче, изменённая — на жёлтом"),
    pin("arabic", '''await (async () => { await setLang("ar"); try { const doc = page(table(rowsOf({ "u-01": "131072", "u-08": "9" }, { "u-01": { changed: true, base: "262144" } })).html()); const was = doc.querySelector('[data-setting-row="u-01"] .sn-was'); return [was.querySelectorAll("bdi").map(seen), was.getAttribute("title"), doc.querySelector('[data-setting-row="u-08"] .sr-note').querySelectorAll("bdi").map(seen), seen(doc.querySelector('[data-setting-row="u-08"] .sr-note bdi'))]; } finally { await setLang("en"); } })()''',
        [["262 144"], "كان \u2068262 144\u2069", ["0", "2"], "0"], "в арабской фразе число стоит отдельно от слов: иначе «262 144» читается «144 262»"),
]

# ── команда в строке ──
PINS += [
    pin("line_of_a_row", '''(() => { const say = (id, value, line, more = {}) => { const el = page(table([row(id, value, { line, ...more })], { view: all() }).html()).querySelector("[data-setting-row]"); const said = el.querySelector(".sr-line"); return [said && said.classes.slice(1).join(" "), said && seen(said), el.classList.contains("is-wide")]; };
        return { said: say("u-03", "9", ["--batch-size", "9"]), notBuilt: say("u-03", "9", null), switchNotBuilt: say("u-07", true, null), silent: say("u-06", false, []), noWords: say("u-06", false, null), unset: say("u-03", undefined, null, { advice: "7" }), wrong: say("u-08", "7", null), auto: say("u-01", undefined, ["--ctx-size", "262144"], { auto: AUTO }) }; })()''',
        {"said": ["", "--batch-size 9", False], "notBuilt": ["is-pattern", "--batch-size {v}", False], "switchNotBuilt": ["is-pattern", "--cont-batching", False], "silent": ["is-silent", "writes nothing into the command", False],
         "noWords": ["is-silent", "writes nothing into the command", False], "unset": [None, None, True], "wrong": [None, None, True], "auto": ["", "--ctx-size 262144", False]},
        "в строке стоят слова ответа сервера; пока их нет — тусклый шаблон с открытым местом числа, а не догадка; значение, которое ничего не пишет, говорит об этом; без значения место команды отдано пояснению"),
    pin("command_folded", '''(() => { const words = [["CUDA=1", "service"], ["run", "service"], ["--model", "service"], ["m.gguf", "service"], ["--ctx-size", "alias", "u-01"], ["8192", "alias", "u-01"], ["--temp", "alias", "u-08"], ["1", "alias", "u-08"], ["--host", "build"], ["--mine", "own"]].map(([word, kind, alias]) => ({ word, kind, alias }));
        const of = (more, said = { state: "ready", words }) => { const doc = page(new SettingsCommand({ said, hooks, ...more }).html()); return { name: seen(doc.querySelector("b")), code: seen(doc.querySelector(".setting-command-words")), runs: doc.querySelectorAll("[data-setting-words]").map((one) => one.dataset.settingWords), press: doc.querySelectorAll("button").map((b) => b.getAttribute("title") || seen(b)), legend: seen(doc.querySelector(".setting-command-legend")), gap: seen(doc.querySelector(".setting-command-gap")) }; };
        return { folded: of({}), open: of({ open: true, fresh: true }), bare: of({ open: true }, { state: "ready", words: words.slice(0, 4) }), none: of({ open: true, gap: "Building the line…" }, { state: "asking", words: [] }) }; })()''',
        {"folded": {"name": "Launch command", "code": "… --ctx-size 8192 --temp 1 --mine", "runs": ["u-01", "u-08"], "press": ["Show all"], "legend": "", "gap": ""},
         "open": {"name": "New command", "code": "CUDA=1 run --model m.gguf --ctx-size 8192 --temp 1 --host --mine", "runs": ["u-01", "u-08"], "press": ["Copy command", "Collapse"], "legend": "service part assembly fields alias commands the assembly's own words", "gap": ""},
         "bare": {"name": "Launch command", "code": "CUDA=1 run --model m.gguf", "runs": [], "press": ["Copy command", "Collapse"], "legend": "service part assembly fields alias commands", "gap": ""},
         "none": {"name": "Launch command", "code": "", "runs": [], "press": [], "legend": "", "gap": "Building the line…"}},
        "свёрнутая команда показывает слова настроек и свои слова сборки, раскрытая — всю, 4 цвета с подписями; без своих слов подписи о них нет; команды нет — на её месте слова о причине"),
    pin("command_brief_without_settings", '''seenIn(new SettingsCommand({ said: { state: "ready", words: [{ word: "PORT=1", kind: "service" }, { word: "whisper", kind: "service" }, { word: "-m", kind: "service" }] }, hooks }).html())''',
        "Launch command … whisper -m Show all", "слов настроек нет — свёрнутая команда показывает служебную часть без переменных"),
    pin("command_brief_leaves_nothing_out", '''[["whisper", "-m"], ["export PORT={{PORT}}", "whisper", "-m"]].map((words) => seenIn(new SettingsCommand({ said: { state: "ready", words: words.map((word) => ({ word, kind: "service" })) }, hooks }).html()))''',
        ["Launch command whisper -m Show all", "Launch command … whisper -m Show all"], "«…» стоит только там, где слова пропущены: показано всё — его нет; переменная с `export` пропущена так же, как без него"),
]

# ── группы, вкладки, поиск ──
# The drawing of «Save as set» on the accepted pictures of #752: a pile. It is the same on both builds.
PILE = "M3 9H21V20H3ZM5 6H19M8 3H16"
SOME = '{ "u-01": "131072", "u-03": "9", "u-06": false, "u-07": false, "u-08": "0.7" }'
PINS += [
    pin("groups_set", f'''(() => {{ const rows = rowsOf({SOME}, {{ "u-12": {{ advice: "p.gguf" }}, "u-04": {{ auto: {{ word: "12", note: "bvFromPlace" }} }} }}); const view = new SettingsView(); view.settle(rows, new SettingsMain(E3)); return [view.tab, groups(page(table(rows, {{ view }}).html()))]; }})()''',
        ["set", [["Main", ["Context window", "Parallel requests", "KV cache type", "Temperature", "Nucleus", "First words", "Least share"]], ["Work", ["Batch size", "Threads"]], ["Words", ["Projector"]], ["Switched off 2", []]]],
        "«Заданные»: «Главное», потом группы /params только с заданным, с советом и с числом, которое придёт само; выключенные — одной строкой имён в конце; каждая настройка стоит один раз"),
    pin("groups_all", f'''(() => {{ const view = new SettingsView(); view.pick("all"); return groups(page(table(rowsOf({SOME}), {{ view }}).html())); }})()''',
        [["Main", ["Context window", "Parallel requests", "KV cache type", "Temperature", "Nucleus", "First words", "Least share"]], ["Work", ["Batch size", "Threads"]], ["Memory", ["Embedding mode", "Continuous batching"]], ["Words", ["Projector"]]],
        "«Все»: все настройки, выключенные — в своих группах"),
    pin("search", '''(() => { const rows = rowsOf({ "u-01": "131072" }), found = (query) => { const view = new SettingsView(); view.query = query; const doc = page(table(rows, { view, lost: [{ name: "x", value: "1", why: "y" }] }).html()); return doc.querySelectorAll(".setting-group").filter((one) => !one.classList.contains("is-away")).map((one) => [seen(one.querySelector(".setting-group-head")), one.querySelectorAll("[data-setting-row]").filter((r) => !r.classList.contains("is-away")).map((r) => seen(r.querySelector(".sr-name")))]); };
        return { flag: found("ctx"), comment: found("VECTORS"), off: found("--no-cont"), two: found("size batch"), place: found("--cpu-moe"), id: found("u-01"), none: found("zzz") }; })()''',
        {"flag": [["Work", ["Context window"]]], "comment": [["Memory", ["Embedding mode"]]], "off": [["Memory", ["Continuous batching"]]], "two": [["Work", ["Batch size"]]], "place": [["Words", ["Projector"]]], "id": [], "none": []},
        "поиск смотрит имя, пояснение и все флаги, без регистра, среди всех настроек; «Главного» в нём нет: строки стоят в своих группах"),
    pin("search_is_of_all", """(() => { const pressed = (query) => { const view = new SettingsView(); view.pick("set"); view.query = query; return page(SettingsHead.html({ facts: [], table: { view, total: 77, sources: false, hooks } })).querySelectorAll("[data-setting-tab]").filter((b) => b.getAttribute("aria-pressed") === "true").map(seen); }; return [pressed(""), pressed("ctx")]; })()""",
        [["Set"], ["All 77"]], "пока в поиске есть слово, нажатой стоит «Все»: ищут среди всех настроек"),
    pin("search_nothing", '''(() => { const view = new SettingsView(); view.query = " zzz "; const of = (adds) => { const doc = page(table(rowsOf({}), { view, adds }).html()); return [seen(doc.querySelector(".setting-nothing")), doc.querySelector(".setting-nothing a")?.getAttribute("href") ?? null]; }; return [of(true), of(false)]; })()''',
        [["No setting matches “zzz”. Add alias", "/params"], ["No setting matches “zzz”.", None]], "ничего не нашлось — об этом сказано, и человек с правами может завести алиас"),
    pin("tabs", '''(() => { const rows = rowsOf({ "u-01": "8192" }), main = new SettingsMain(E3), v = new SettingsView(); v.settle(rows, main); const first = v.tab; v.settle(rowsOf(%s), main); const held = v.tab; v.pick("set"); v.query = "x"; v.again(); const mine = [v.tab, v.query]; v.pick("all"); v.query = "ctx"; const searching = v.all; v.pick("set");
        const auto = new SettingsView(); auto.settle(rowsOf({}, { "u-04": { auto: { word: "12", note: "bvFromPlace" } } }), main); return { first, held, mine, searching, cleared: v.query, auto: auto.tab }; })()''' % SOME,
        {"first": "all", "held": "all", "mine": ["set", ""], "searching": True, "cleared": "", "auto": "set"}, "под «Главным» показать нечего — открыта «Все»; вкладка решается один раз, выбор человека остаётся; «Заданные» очищает поиск"),
    pin("head", '''(() => { const view = new SettingsView(); view.tab = "set"; const doc = page(SettingsHead.html({ facts: [SettingsHead.setFact(28, 77), SettingsHead.adviceFact(rowsOf({ "u-08": "1", "u-09": "0.9" }, { "u-08": { advice: "1.0" }, "u-09": { advice: "0.95" } }))], table: { view, total: 77, sources: false, hooks }, acts: [SettingsHead.saveSet({ attrs: "data-save" })] }));
        return { facts: doc.querySelectorAll("dl > div".replace(" > ", " ")).map(seen), tabs: doc.querySelectorAll("[data-setting-tab]").map((b) => [seen(b), b.getAttribute("aria-pressed")]), find: doc.querySelector("[data-setting-find]").placeholder, acts: seen(doc.querySelector(".setting-acts")), mark: doc.querySelector("[data-save] path").getAttribute("d"),
          words: [SettingsHead.setFact(0, 0).text, SettingsHead.adviceFact(rowsOf({ "u-08": "1" }, { "u-08": { advice: "1.0" } })).text, SettingsHead.adviceFact(rowsOf({})), seenIn(SettingsHead.html({ facts: [SettingsHead.setFact(0, 0)] }))] }; })()''',
        {"facts": ["Set 28 of 77", "Model advice 2, 1 not taken"], "tabs": [["Set", "true"], ["All 77", "false"]], "find": "Setting or flag", "acts": "Save as set", "mark": PILE, "words": ["nothing to set", "1, all taken", None, "Set nothing to set"]},
        "верхняя строка: сколько задано, сколько советов не взято, поиск и две вкладки; советов нет — нет и факта; у движка без настроек нет поиска"),
    pin("sources", '''(() => { const rows = rowsOf({ "u-01": "131072", "u-03": "9", "u-06": false, "u-07": true, "u-12": "p.gguf" }, { "u-01": { from: "edit", changed: true }, "u-03": { from: "set" }, "u-06": { from: "caravan" }, "u-07": { from: "caravan" }, "u-12": { from: "edit", changed: true } });
        const view = new SettingsView(); view.pick("set"); const one = groups(page(table(rows, { view, sources: true, lost: [{ name: "Old one", value: "7", why: "no command" }] }).html())); view.pick("all"); return [one, groups(page(table(rows, { view, sources: true }).html())).map(([name]) => name)]; })()''',
        [[["Main", ["Context window", "Parallel requests", "KV cache type", "Temperature", "Nucleus", "First words", "Least share"]], ["Will not get into the launch 1", ["Old one"]], ["Changed by you", ["Projector"]], ["From the set", ["Batch size"]], ["Added by the caravan", ["Continuous batching"]], ["Switched off 1", []]], ["Main", "Work", "Memory", "Words"]],
        "в новой сборке строки под «Главным» делит источник; «Не войдут в запуск» стоит сразу после «Главного»; на «Все» группы как на /params"),
    pin("unplaced", '''(() => { const of = (adds) => { const doc = page(table(rowsOf({}), { adds, unplaced: [{ name: "--dry", value: "0.5", why: "no alias on E3 has the flag --dry" }] }).html()), one = doc.querySelector(".is-missed"); return [seen(one), !!one.querySelector("a")]; }; return [of(true), of(false)]; })()''',
        [["--dry 0.5 no alias on E3 has the flag --dry Add alias", True], ["--dry 0.5 no alias on E3 has the flag --dry", False]], "совет без настройки назван с флагом, числом и причиной; завести алиас предлагают только тому, кто может"),
    pin("off_group", '''(() => { const rows = rowsOf({ "u-06": false, "u-07": false }, { "u-07": { advice: true } }), view = new SettingsView(); view.pick("set"); const shut = page(table(rows, { view }).html()); view.offs = true; const open = page(table(rows, { view }).html());
        return { names: shut.querySelectorAll("[data-setting-show]").map((b) => [seen(b), b.classList.contains("is-advised"), b.getAttribute("title")]), open: open.querySelector(".is-off.setting-group").querySelectorAll(".sr-name").map(seen), fold: open.querySelector("[data-setting-fold]").getAttribute("aria-expanded"),
          changed: groups(page(table(rowsOf({ "u-06": false }, { "u-06": { changed: true, base: true } }), { view }).html())).map(([name]) => name) }; })()''',
        {"names": [["Embedding mode", False, "Embedding mode. Vectors instead of words."], ["Continuous batching", True, "Continuous batching model advice on"]], "open": ["Embedding mode", "Continuous batching"], "fold": "true", "changed": ["Main", "Memory"]},
        "«Выключены» — имена, под нажатием их строки; изменённая человеком стоит в своей группе, а не среди выключенных"),
]

# ── руки ──
HANDS = '''(() => {
  const heard = [], store = { "u-01": undefined, "u-02": undefined, "u-08": "0.7", "u-03": "9", "u-06": false };
  const view = new SettingsView(); view.pick("set");
  const make = () => table(rowsOf(store, { "u-01": { auto: AUTO, line: ["--ctx-size", "262144"] } }), { view, starred: [] });
  const doc = page(make().html());
  const room = doc.querySelector("[data-setting-room]");
  const gone = [];   // what the window tells of the page as it goes
  doc.defaultView = { addEventListener: (type, said) => { if (type === "pagehide") gone.push(said); } };
  const away = () => gone.forEach((said) => said({ type: "pagehide", persisted: true }));
  let draws = 0;
  const draw = () => { draws += 1; SettingsPaint.write(doc, room, `<div data-setting-room><div data-setting-list>${make().html()}</div></div>`); };
  const hands = new SettingsHands(); hands.join({ tableOf: (el) => (room.contains(el) ? { view, draw } : null) }); hands.bind(doc);
  doc.addEventListener("input", ({ target }) => { const id = target.dataset.v; if (!id) return; heard.push([id, target.value]); store[id] = SettingNumber.bare(target.value) || undefined; draw(); });
  const box = (id) => doc.hit(`[data-setting-row="${id}"] .sr-field input`);
  const press = (selector) => { const el = doc.hit(selector); el.focus(); return doc.fire("click", { target: el }); };
  const finger = (id, pointerType, pointerId, timeStamp) => doc.finger(`[data-setting-row="${id}"] [data-setting-slide]`, { pointerType, pointerId, timeStamp });
  return { doc, view, heard, store, box, press, finger, hands, draw, draws: () => draws, room, make, away };
})()'''
PINS += [
    pin("slide", f'''(() => {{ const s = {HANDS}; const range = s.doc.hit('[data-setting-row="u-01"] [data-setting-slide]'); range.focus(); range.value = "4.9"; s.doc.fire("input", {{ target: range }}); const after = [range.value, s.box("u-01").value, s.doc.activeElement === range];
        const key = (name) => {{ let stopped = false; s.doc.fire("keydown", {{ target: range, key: name, preventDefault: () => {{ stopped = true; }} }}); return [stopped, s.store["u-01"]]; }}; return {{ heard: [...s.heard], after, keys: [key("ArrowRight"), key("ArrowLeft"), key("Home"), key("End"), key("a")] }}; }})()''',
        {"heard": [["u-01", "131072"]], "after": ["5", "131 072", True], "keys": [[True, "262144"], [True, "131072"], [True, "4096"], [True, "262144"], [False, "262144"]]},
        "ползунок ставит точку шкалы в поле, и поле говорит о ней как о набранном слове; ручка и клавиатура остаются на месте, стрелки ведут по точкам"),
    pin("press_where_it_stands", f'''(() => {{ const s = {HANDS}; s.press('[data-setting-row="u-01"] [data-setting-slide]'); const first = [...s.heard]; s.press('[data-setting-row="u-01"] [data-setting-slide]'); return [first, s.heard.length]; }})()''',
        [[["u-01", "262144"]], 1], "нажали ползунок там, где он уже стоит: число, которое пришло бы само, стало заданным; второе нажатие ничего не меняет"),
    pin("press_of_a_mouse", "(() => { const s = " + HANDS + """; const range = s.doc.hit('[data-setting-row="u-01"] [data-setting-slide]'), had = [s.doc.activeElement === range]; s.doc.fire("pointerdown", { target: range }); had.push(s.doc.activeElement === range);
        s.doc.holds = null; s.doc.fire("click", { target: s.doc.hit('[data-setting-row="u-08"] [data-setting-clear]') }); return [had, s.doc.activeElement === s.box("u-08")]; })()""",
        [[False, True], True], "ползунок под мышью и поле рядом с «×» берут клавиатуру и там, где браузер по нажатию мыши не даёт её никому"),
    # ── палец и перо на ползунке: браузер двигает его уже при касании, а чей это жест, решает позже ──
    pin("a_finger_scrolls_the_table", "(() => { const said = {}; for (const by of ['touch', 'pen']) for (const id of ['u-08', 'u-01', 'u-09']) { const s = " + HANDS + """; const field = s.box("u-03"); field.focus(); s.doc.type('[data-setting-row="u-03"] .sr-field input', ""); s.heard.length = 0; const drawn = s.draws(), f = s.finger(id, by), was = [s.box(id).value, f.range.value].join();
        f.down("0.31"); f.go(3, -9); f.go(4, -22, "0.4"); f.taken(); (said[JSON.stringify([s.heard, [s.box(id).value, f.range.value].join() === was, s.doc.activeElement === field, s.view.stays, s.draws() - drawn])] ??= []).push(`${by} ${id}`); } return said; })()""",
        {'[[],true,true,{"id":"u-03","place":"group g-a"},0]': ["touch u-08", "touch u-01", "touch u-09", "pen u-08", "pen u-01", "pen u-09"]},
        "палец или перо встали на ползунок и пролистали таблицу: заданное число, пустое поле и сам ползунок прежние, о жесте не сказано ни слова, а поле, которое правили, держит и курсор, и место своей строки"),
    pin("a_finger_taps", "(() => { const s = " + HANDS + """; const f = s.finger("u-08"), empty = s.finger("u-01"); f.down("1.9"); const touched = [...s.heard]; f.up(); const one = [touched, [...s.heard], s.box("u-08").value, s.doc.activeElement === f.range]; empty.down("4.9"); empty.up(); return [...one, s.heard.slice(1), s.box("u-01").value]; })()""",
        [[], [["u-08", "1.9"]], "1.9", True, [["u-01", "131072"]], "131 072"], "палец коснулся ползунка и поднялся: число стало тем, на которое он встал, и в пустом поле тоже; клавиатура — у ползунка"),
    pin("a_finger_on_the_hand", "(() => ['u-08', 'u-01'].map((id) => { const s = " + HANDS + """; const f = s.finger(id), was = s.box(id).value; f.down(); f.up(); return [s.heard, s.box(id).value === was, s.store[id] ?? null]; }))()""",
        [[[], True, "0.7"], [[], True, None]], "палец встал на саму ручку и поднялся, ползунок не сдвинулся: число стоит, пустое поле пустое, ни слова не сказано"),
    pin("a_finger_draws", "(() => [[1, '1.4', '1.6', '1.8'], [-1, '1', '0.8', '0.6']].map(([way, ...words]) => { const s = " + HANDS + """; const f = s.finger("u-08"), said = []; f.down("1.2"); said.push(s.heard.length); for (const [x, y] of [[16, 16], [30, 40], [44, 40]]) { f.go(way * x, y, words.shift()); said.push(s.heard.at(-1)?.[1], s.doc.activeElement === f.range); } f.up(); return [said, s.heard.length]; }))()""",
        [[[0, "1.4", True, "1.6", True, "1.8", True], 3], [[0, "1", True, "0.8", True, "0.6", True], 3]],
        "палец пошёл вдоль ползунка, в любую сторону и хоть наискось: число идёт за ним с первого шага и до конца, куда бы он потом ни отклонился; клавиатура — у ползунка"),
    pin("a_finger_across_and_lifted", "(() => { const s = " + HANDS + """; const f = s.finger("u-08"); f.down("1.2"); f.go(6, -20, "1.25"); f.go(9, -60, "1.31"); const across = [...s.heard]; f.up(); return [across, s.heard]; })()""",
        [[], [["u-08", "1.3"]]], "палец пошёл поперёк, а листать было нечего и браузер жест не забрал: число молчит, пока палец на ползунке, и стоит там, где он поднялся"),
    pin("a_finger_draws_and_is_taken", "(() => ['u-08', 'u-01'].map((id) => { const s = " + HANDS + """; const f = s.finger(id), was = [s.box(id).value, f.range.value].join(); f.down("1.2"); f.go(16, 5, "1.4"); const drawn = s.heard.length; f.taken(); f.up(); return [drawn, s.heard.length - drawn, s.store[id] ?? null, [s.box(id).value, f.range.value].join() === was]; }))()""",
        [[1, 1, "0.7", True], [1, 1, None, True]], "ползунок уже вели, и тут браузер забрал жест: вернулось слово, которое стояло до касания, а пустое поле снова пустое"),
    pin("a_drawing_under_a_finger", "(() => { const s = " + HANDS + """; const f = s.finger("u-08"), was = f.range.value; f.down("1.9"); s.draw(); const under = f.range.value === was; f.up(); return [under, s.heard]; })()""",
        [True, [["u-08", "1.9"]]], "таблицу нарисовали заново, пока палец стоял на ползунке: ползунок вернулся на место, а число — то, на которое палец встал"),
    pin("a_finger_stops_the_table", "(() => { const of = (id, { before = 'pointercancel', at, on = 'room', other = null, late = null, line = null, ways = () => {} }) => { const s = " + HANDS + """; const f = s.finger(id), was = [s.box(id).value, f.range.value].join(), aside = s.doc.body.appendChild(s.doc.createElement("div")), roll = (timeStamp, target = s[on]) => s.doc.fire("scroll", { target, timeStamp });
        s.doc.fire("pointerdown", { type: "pointerdown", target: s.room, pointerId: 9, pointerType: "touch", timeStamp: 100 }); s.doc.fire(before, { type: before, target: s.room, pointerId: 9, pointerType: "touch" }); if (at) roll(at); if (other) roll(other, aside); f.down("1.2"); if (late) roll(late); if (line) roll(line, aside); ways(f); f.up(); s.doc.fire("click", { target: f.range });
        return [s.heard.map(([, word]) => word), [s.box(id).value, f.range.value].join() === was, (f.down("1.8"), f.up(), s.heard.at(-1)?.[1])]; };
        return { flies: [of("u-08", { at: 990 }), of("u-01", { at: 801 }), of("u-08", { at: 1010 }), of("u-08", { at: 300, late: 1040 }), of("u-08", { at: 990, line: 1040 })], stands: [of("u-08", { at: 800 }), of("u-08", { at: 300, line: 1040 }), of("u-08", { at: 990, before: "pointerup" }), of("u-08", { at: 300, before: "pointerup", late: 1040 }), of("u-08", { other: 990 }), of("u-08", { at: 300, other: 990 })],
          page: [of("u-08", { at: 990, on: "doc" }), of("u-08", { at: 300, late: 1040, on: "doc" })], along: of("u-08", { at: 990, ways: (f) => f.go(20, 3, "1.6") }) }; })()""",
        {"flies": [[[], True, "1.8"], [[], True, "16384"], [[], True, "1.8"], [[], True, "1.8"], [[], True, "1.8"]], "stands": [[["1.2"], False, "1.8"]] * 6, "page": [[[], True, "1.8"]] * 2, "along": [["1.6"], False, "1.8"]},
        "палец бросил таблицу, она летит, другой палец её остановил и попал на ползунок: число и пустое поле прежние, и после «click» тоже, а следующее касание — уже ответ; так же, когда летит вся страница; таблица простояла 0,2 с, едет не она, "
        "а строка команды или ряд шагов, который бросили до касания (#772), или сдвинула её сама страница — касание меняет число; остановил и пошёл вдоль — тоже"),
    pin("a_mouse_made_up_of_a_finger", "(() => { const s = " + HANDS + """; const range = s.finger("u-08").range, field = s.box("u-03"), told = (kind, target) => { let stopped = false; s.doc.fire("pointerdown", { type: "pointerdown", target, pointerId: 1, pointerType: kind }); s.doc.fire("pointerup", { type: "pointerup", target, pointerId: 1 });
        s.doc.fire("mousedown", { target, preventDefault: () => { stopped = true; } }); return stopped; }; return [told("touch", range), told("pen", range), told("mouse", range), told(undefined, range), told("touch", field)]; })()""",
        [True, True, False, False, False], "после пальца браузер досылает мышь: ползунок она не двигает; настоящая мышь двигает, а поле под пальцем работает как всегда"),
    pin("a_pen_of_a_computer", "(() => { const s = " + HANDS + """; const f = s.finger("u-08", "pen"), was = s.box("u-08").value; f.down(); let stopped = false; s.doc.fire("mousedown", { target: f.range, preventDefault: () => { stopped = true; } });
        const goes = (to) => { if (stopped) return; f.range.value = to; s.doc.fire("input", { target: f.range }); }; goes("1.9"); const down = [...s.heard]; f.up(); s.doc.fire("click", { target: f.range }); return [was, stopped, down, s.heard, s.box("u-08").value]; })()""",
        ["0.7", False, [], [["u-08", "1.9"]], "1.9"], "перо на компьютере двигает ползунок мышью, которую браузер шлёт, пока перо ещё стоит (#772): её никто не отменяет, и число — то, на которое перо встало, когда его подняли"),
    pin("a_finger_leaves_with_the_page", "(() => { const s = " + HANDS + """; const drawn = s.finger("u-08", "touch", 1), put = s.finger("u-01", "touch", 2), was = [s.box("u-08").value, drawn.range.value, put.range.value].join(); drawn.down("1.2"); drawn.go(16, 5, "1.4"); put.down("4.9"); const busy = [s.hands.busy]; s.away(); busy.push(s.hands.busy);
        const back = [s.box("u-08").value, drawn.range.value, put.range.value].join() === was, said = s.heard.length; drawn.up(); put.up(); return [busy, back, s.heard.length - said, s.store["u-08"], s.store["u-01"] ?? null]; })()""",
        [[True, False], True, 0, "0.7", None], "палец держали на ползунке, а страница ушла: о том, что его подняли, браузер ей не скажет (#772); страницу вернули кнопкой «назад» — доску больше никто не держит, а числа те, что были до касания"),
    pin("two_fingers", "(() => { const s = " + HANDS + """; const one = s.finger("u-08", "touch", 1), two = s.finger("u-01", "touch", 2), busy = [s.hands.busy]; one.down("1.9"); two.down("4.9"); busy.push(s.hands.busy); two.taken(); busy.push(s.hands.busy); one.up(); busy.push(s.hands.busy); return [s.heard, busy]; })()""",
        [[["u-08", "1.9"]], [False, True, True, False]], "два пальца на двух ползунках: каждый отвечает за свой; пока хоть один на ползунке, страница ждёт с перерисовкой"),
    pin("a_mouse_draws", "(() => { const s = " + HANDS + """; const f = s.finger("u-08", "mouse"), said = []; f.down("1.2"); said.push(s.heard.at(-1), s.doc.activeElement === f.range, s.hands.busy); f.go(2, -40, "1.4"); said.push(s.heard.at(-1)); f.taken(); return [...said, s.heard.length]; })()""",
        [["u-08", "1.2"], True, False, ["u-08", "1.4"], 2], "мышь — как раньше: число меняется уже при нажатии, куда бы её ни вели, и назад не возвращается"),
    pin("nudge_from_nonsense", "(() => { const s = " + HANDS + """; s.doc.type('[data-setting-row="u-02"] .sr-field input', "-5"); s.press('[data-setting-row="u-02"] [data-setting-nudge="1"]'); return s.store["u-02"]; })()""", "1", "набрано отрицательное: «+» ставит 1"),
    pin("nudge", f'''(() => {{ const s = {HANDS}; const plus = '[data-setting-row="u-02"] [data-setting-nudge="1"]', minus = '[data-setting-row="u-02"] [data-setting-nudge="-1"]'; s.press(plus); const one = s.store["u-02"]; s.press(plus); s.press(plus); const three = s.store["u-02"]; s.press(minus); s.press(minus); return [one, three, s.store["u-02"], s.doc.activeElement.dataset.settingNudge, s.doc.hit(minus).disabled]; }})()''',
        ["1", "3", "1", "1", True], "«+» без значения ставит 1; «−» дошла до 1 и закрылась — клавиатура перешла на «+», а не на страницу"),
    pin("clear_press", f'''(() => {{ const s = {HANDS}; s.press('[data-setting-row="u-08"] [data-setting-clear]'); return [s.store["u-08"] ?? null, s.doc.activeElement === s.box("u-08"), s.doc.querySelector('[data-setting-row="u-08"] [data-setting-clear]')]; }})()''',
        [None, True, None], "«×» убирает значение сразу и уходит сама, курсор стоит в поле"),
    pin("typing", f'''(() => {{ const s = {HANDS}; s.store["u-01"] = "262144"; s.hands.hosts[0].tableOf(s.room).draw(); const box = s.box("u-01"), rest = box.value; box.focus(); s.doc.fire("focusin", {{ target: box }}); const under = box.value; s.doc.type('[data-setting-row="u-01"] .sr-field input', "13107"); const typed = [s.box("u-01") === box, box.value, s.doc.activeElement === box]; s.doc.fire("focusout", {{ target: box, relatedTarget: null }}); return [rest, under, typed, box.value]; }})()''',
        ["262 144", "262144", [True, "13107", True], "13 107"], "под курсором пробелов нет, в покое есть; пока печатают, поле остаётся тем же и набранное не переписано"),
    pin("a_row_stays_under_the_hand", f'''await (async () => {{ const s = {HANDS}; const row = () => s.doc.querySelector('[data-setting-row="u-03"]'); const box = s.box("u-03"); s.doc.holds = box; s.doc.fire("focusin", {{ target: box }}); s.doc.type('[data-setting-row="u-03"] .sr-field input', ""); const erased = !!row(); s.doc.fire("pointerdown", {{ target: s.room }}); s.doc.fire("focusout", {{ target: box, relatedTarget: null }}); s.doc.holds = null; await settle(); const held = !!row(); s.doc.fire("pointerup", {{}}); await settle(); await settle(); return [erased, held, !!row()]; }})()''',
        [True, True, False], "число стёрли, чтобы набрать другое: строка не уходит из-под курсора, а потом — только когда нажатие, которое забрало курсор, закончилось"),
    pin("tab_inside_a_row", "await (async () => { const s = " + HANDS + """; const minus = '[data-setting-row="u-03"] '; s.box("u-03").focus(); s.doc.type(minus + ".sr-field input", ""); const drawn = s.draws(); s.doc.hit(minus + ".cws-star").focus(); await settle(); const inside = [s.view.stays?.id, s.draws() - drawn];
        s.doc.hit('[data-setting-row="u-08"] .cws-star').focus(); await settle(); return [inside, s.view.stays, s.draws() - drawn, !!s.doc.querySelector('[data-setting-row="u-03"]')]; })()""",
        [["u-03", 0], None, 1, False], "Tab с поля на звезду той же строки: строка остаётся на месте и не перерисована; ушли из строки — она уходит туда, где ей место"),
    pin("words_of_a_list", "(() => { const s = " + HANDS + """; const box = s.box("u-05"); box.focus(); box.value = "12345"; s.doc.hit(".cws-star").focus(); return box.value; })()""", "12345", "своё слово списка из одних цифр — слово, а не число: пробела в нём нет"),
    pin("search_lets_a_row_go", """(() => { const view = new SettingsView(), hands = new SettingsHands(), box = page('<input data-setting-find value="batch">').hit("input"); view.stays = { id: "u-03", place: "off" }; hands.join({ tableOf: () => ({ view, draw: () => {} }) }); hands.input(box); return [view.query, view.stays]; })()""",
        ["batch", None], "человек ищет: строка, которую он правил до этого, больше не держит прежнего места"),
    pin("light_over_a_drawing", "(() => { const s = " + HANDS + """; const line = s.doc.createElement("section"); s.room.appendChild(line); const write = () => { line.innerHTML = '<code class="setting-command-words"><span data-setting-words="u-08">b</span></code>'; }, lit = () => s.doc.querySelectorAll(".is-lit").map((one) => one.dataset.settingWords); write();
        s.doc.fire("pointerover", { target: s.doc.hit('[data-setting-row="u-08"] .sr-name') }); const was = lit(); write(); const lost = lit(); s.hands.drawn(s.room); return [was, lost, lit()]; })()""", [["u-08"], [], ["u-08"]], "шаг нарисован заново: слова строки под мышью снова светятся"),
    pin("tabs_and_search_by_hand", f'''(() => {{ const s = {HANDS}; const names = () => s.doc.querySelectorAll("[data-setting-row]").filter((r) => !r.classList.contains("is-away") && !r.closest(".is-away")).length; const start = names(); s.doc.body.appendChild(s.doc.createElement("div")).innerHTML = "";
        s.view.pick("all"); s.hands.hosts[0].tableOf(s.room).draw(); const all = names(); return [start, all, s.draws()]; }})()''',
        [8, 12, 1], "«Все» показывает все 12 настроек, «Заданные» — «Главное» и заданное"),
    pin("show_a_switched_off", f'''(() => {{ const s = {HANDS}; s.press('[data-setting-show="u-06"]'); return [s.view.offs, seen(s.doc.activeElement), s.doc.activeElement.closest("[data-setting-row]")?.dataset.settingRow, s.doc.brought.map((one) => one.dataset.settingRow)]; }})()''',
        [True, "off", "u-06", ["u-06"]], "имя выключенной раскрывает группу, строка стоит на виду, клавиатура — на том, что она говорит"),
    pin("fit_watches", """(() => { const seen = []; class Observer { constructor(heard) { this.heard = heard; } observe(el) { seen.push(el.classes[0]); } disconnect() { seen.push("off"); } } const doc = page(table(rowsOf({})).html()), fit = new SettingsFit(Observer), room = doc.hit("[data-setting-room]"), list = doc.hit("[data-setting-list]");
        list.setAttribute("class", "one"); doc.body.setAttribute("class", "stage"); fit.measure(room); fit.measure(room); const first = seen.splice(0); const next = doc.createElement("div"); next.setAttribute("data-setting-list", ""); next.setAttribute("class", "two"); list.remove(); room.appendChild(next); fit.measure(room); return [first, seen]; })()""",
        [["off", "one", "stage"], ["off", "two", "stage"]], "за шириной списка и блока следят дальше: за каждым один раз, а пришёл новый список — за ним"),
    pin("fit", '''(() => { const doc = page(table(rowsOf({})).html()), either = doc.querySelector("[data-setting-either]"), fit = new SettingsFit(null); let room = 200, words = 230; doc.wide = (el) => (el.classes.includes("ui-seg") ? words : el.classes.includes("sr-field") ? room : 0); fit.measure(doc.body); const narrow = [either.classList.contains("is-list"), [...fit.lists]]; room = words = 0; fit.measure(doc.body); const hidden = either.classList.contains("is-list"); room = words = 230; fit.measure(doc.body); return [narrow, hidden, either.classList.contains("is-list"), [...fit.lists]]; })()''',
        [[True, ["u-05"]], True, False, []], "ряд кнопок шире колонки — стоит список, влез — кнопки; меряют настоящую ширину, а у скрытой таблицы прежнее остаётся"),
    pin("whole_room", '''(() => { const doc = page(table(rowsOf({})).html()), stage = doc.createElement("div"), room = doc.createElement("section"), fit = new SettingsFit(null); room.setAttribute("class", "settings-room"); stage.appendChild(room); doc.body.appendChild(stage);
        let wide = 1187; doc.wide = (el) => (el === stage ? wide : 0); const at = (w, h) => { wide = w; stage.clientHeight = h; fit.measure(room); return fit.whole; };
        const sizes = [[1187, 490], [1568, 361], [1568, 360], [1130, 274], [561, 488], [560, 900], [860, 487], [861, 487], [860, 488]].map(([w, h]) => at(w, h)); at(1130, 274);
        const said = () => room.getAttribute("class"), low = [said(), fit.roomClass]; wide = 0; fit.measure(room); const hidden = fit.whole; at(1187, 490); return [sizes, low, hidden, said(), fit.roomClass]; })()''',
        [[False, False, True, True, False, True, True, False, False], ["settings-room is-whole", "settings-room is-whole"], True, "settings-room", "settings-room"],
        "низкий блок, узкий и телефон шаг листает целиком: до 360 px высоты, до 560 px ширины, до 860 × 487 px; меряют сам блок, скрытый сохраняет прежний ответ, а следующая отрисовка говорит его сразу"),
    pin("light", f'''(() => {{ const s = {HANDS}; const line = s.doc.createElement("section"); line.innerHTML = '<code class="setting-command-words"><span data-setting-words="u-01">a</span><span data-setting-words="u-08">b</span></code>'; s.room.appendChild(line); const lit = () => s.doc.querySelectorAll(".is-lit").map((one) => one.dataset.settingWords); s.doc.fire("pointerover", {{ target: s.doc.hit('[data-setting-row="u-08"] .sr-name') }}); const over = lit(); s.doc.holds = s.box("u-01"); s.doc.fire("pointerover", {{ target: s.room }}); const caret = lit(); s.doc.holds = null; s.doc.fire("pointerover", {{ target: s.room }}); return [over, caret, lit()]; }})()''',
        [["u-08"], ["u-01"], []], "строка под мышью подсвечивает свои слова в команде; мышь ушла — светятся слова строки с курсором, нет и её — ничего"),
    pin("light_in_sight", '''(() => { const at = (wide, left, own) => { const line = { offsetLeft: 200, offsetTop: 0, clientWidth: wide, scrollLeft: 7 }; SettingsHands.scroll(line, own === null ? null : { offsetLeft: 200 + left, offsetTop: 0, offsetWidth: own }, false); return line.scrollLeft; }; return [at(600, 500, 140), at(600, 40, 140), at(105, 90, 80), at(105, 90, 200), at(105, 90, null)]; })()''',
        [440, 0, 85, 90, 0], "свёрнутая команда прокручена так, что слова настройки видны целиком: перед ними остаётся до 60 px, на узкой — сколько есть, а длиннее строки — видно их начало; без строки — начало команды"),
    pin("light_in_sight_open", '''(() => { const at = (top) => { const line = { offsetLeft: 0, offsetTop: 100, clientWidth: 600, clientHeight: 90, scrollLeft: 0, scrollTop: 60 }; SettingsHands.scroll(line, top === null ? null : { offsetLeft: 0, offsetTop: 100 + top, offsetWidth: 140, offsetHeight: 20 }, true); return line.scrollTop; }; return [60, 130, 131, 59, 400, null].map(at); })()''',
        [60, 60, 103, 31, 372, 60], "раскрытая команда: слова настройки на виду — она стоит; они ниже или выше края — встают под первую её строку; без строки она не двигается"),
    pin("scroll_place", f'''(() => {{ const s = {HANDS}; const list = s.doc.querySelector("[data-setting-list]"); const of = (whole) => {{ s.room.scrollHeight = whole ? 900 : 300; const at = whole ? s.room : list, other = whole ? list : s.room; at.scrollTop = 100; other.scrollTop = 0; let shift = 0;
        s.doc.placed = (el) => {{ const n = s.doc.querySelectorAll("[data-setting-row]").indexOf(el); return n < 0 ? {{ top: 0, bottom: 300 }} : {{ top: n * 32 - 100 + (el.dataset.settingRow === "u-01" ? 0 : shift), bottom: n * 32 - 68 + shift, height: 32 }}; }};
        s.hands.hosts[0].tableOf(s.room).draw(); const still = at.scrollTop, kept = SettingsPaint.anchors(s.doc, s.room); shift = 64; SettingsPaint.back(s.room, kept); return [still, at.scrollTop, other.scrollTop]; }}; return [of(false), of(true)]; }})()''',
        [[100, 164, 0], [100, 164, 0]], "перерисовка держит место прокрутки по строке, которая была на виду: в таблице, а на малом блоке, где шаг листается целиком, — в нём"),
    pin("scroll_by_the_hand", "(() => { const s = " + HANDS + """; const list = s.doc.querySelector("[data-setting-list]"), ids = s.doc.querySelectorAll("[data-setting-row]").map((one) => one.dataset.settingRow); s.room.scrollHeight = 300; const at = Object.fromEntries(ids.map((id, n) => [id, n * 32]));
        s.doc.placed = (el) => { const top = at[el.dataset.settingRow]; return top === undefined ? { top: 0, bottom: 300 } : { top, bottom: top + 32, height: 32 }; }; s.box("u-08").focus(); const held = SettingsPaint.anchors(s.doc, s.room), first = held[0].id; list.scrollTop = 100; at["u-08"] += 50; SettingsPaint.back(s.room, held);
        const hand = list.scrollTop; const gone = held.map((one) => (one.id === "u-08" ? { ...one, place: "off" } : one)); list.scrollTop = 100; at["u-01"] += 7; SettingsPaint.back(s.room, gone); return [first, hand, list.scrollTop, gone[1].id]; })()""",
        ["u-08", 150, 107, "u-01"], "под рукой держится её строка, а не верхняя; строка ушла в другую группу — держится следующая из тех, что были на виду"),
    pin("another_stage", """(() => { const doc = page(table(rowsOf({})).html()), stage = doc.body, was = stage.querySelectorAll("[data-setting-row]").length; return [was > 0, SettingsPaint.over(doc, stage, '<section class="launch-stage"><p>Another step</p></section>'), stage.querySelectorAll("[data-setting-row]").length === was,
        SettingsPaint.over(new Page("<p>x</p>"), new Page("<p>x</p>").body, "<div data-setting-room ></div>")]; })()""", [True, False, True, False], "на месте пишется только шаг «Настройки» поверх шага «Настройки»: другой шаг доска рисует целиком"),
    pin("held_words", """(() => { const of = (type, value, said) => HeldControl.holds(page(`<div data-setting-row="u" data-setting-type="${type}"><input value="${value}"></div>`).hit("input"), said); return [of("number", "0.", "0"), of("number", "1.0", "1"), of("number", "262 144", "262144"), of("number", "", "0"), of("number", "0", ""), of("list", "1.0", "1"), of("list", " f16 ", "f16"), of("number", "7", "8")]; })()""",
        [True, True, True, False, False, False, True, False], "поле под курсором держит то же число в записи человека: «0.» — это 0, а пустое поле — не 0; слово списка «1.0» — другое слово"),
    pin("held_over_a_state", """(() => { const markup = (state) => `<section data-setting-room><button>first</button><button data-t="picker" data-t-id="c1" data-t-state="${state}">E1</button></section>`, doc = new Page(markup("closed")); doc.hit('[data-t="picker"]').focus(); const held = HeldControl.in(doc); doc.body.innerHTML = markup("open");
        return [held.back(doc), seen(doc.activeElement), doc.activeElement.dataset.tState]; })()""", [True, "E1", "open"], "блок написан целиком: клавиатура остаётся на той же кнопке, хотя её состояние теперь другое"),
    pin("seek", f'''(() => {{ const s = {HANDS}; const list = s.doc.querySelector("[data-setting-list]"); list.firstElementChild.setAttribute("data-in-place", "picker"); const of = (whole) => {{ s.room.scrollHeight = whole ? 900 : 300; const at = whole ? s.room : list; at.scrollTop = 400; s.doc.placed = (el) => (el.dataset.inPlace === "picker" ? {{ top: -380, bottom: 90 }} : {{ top: 20, bottom: 320 }}); SettingsPaint.seek(s.room, "picker"); return at.scrollTop; }};
        const at = [of(false), of(true)]; SettingsPaint.seek(s.room, "nothing"); return [...at, s.room.scrollTop]; }})()''',
        [0, 0, 0], "часть, которую открыли нажатием в другом месте шага, встаёт в начало того, что листается; части нет — ничего не листается"),
]


def main():
    return js_run("settings-step", "_tmp_settings_step.mjs", PREAMBLE, PINS)


if __name__ == "__main__":
    sys.exit(main())
