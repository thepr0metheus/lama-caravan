#!/usr/bin/env python3
"""Value snapshot: what a page draws in the place of a value that only an administrator reads (static/js/hidden-words.js, issue #772).

The controller puts one mark there (`ViewerSight::MARK`, rust/crates/admin/src/config/shown/viewer.rs), and the page says it by a word of its reader's
language as it draws (`HtmlText.escape`, static/js/escape-html.js). Pinned with the real modules: the two sides hold the same mark; the word is said in
each of the page's languages, in the middle of a line, inside a translated sentence and over again; text that only looks like a mark stays what it is;
the refusal of a closed address is said in the same way, with no number in it; the variables of a build keep the card the page draws it on. Behind the word stands
a sign nobody sees: a field with it is not typed into, and the controller takes no save with it (`SentBack::SIGN`, .../config/shown/sent_back.rs).

Run: python3 scripts/test_js_hidden_words.py
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
from _js_pins import run  # noqa: E402

VIEWER = (ROOT / "rust/crates/admin/src/config/shown/viewer.rs").read_text(encoding="utf-8")
MARK = re.search(r'pub const MARK: &\'static str = "([^"]+)";', VIEWER).group(1)
BACK = (ROOT / "rust/crates/admin/src/config/shown/sent_back.rs").read_text(encoding="utf-8")
SIGN = chr(int(re.search(r'pub const SIGN: &\'static str = "\\u\{(\w+)\}";', BACK).group(1), 16))
CARD = re.findall(r'"(\w+)"', re.search(r"const CARD: \[&'static str; \d+\] = \[([^\]]+)\];", VIEWER).group(1))
HIDDEN = {lang: word + SIGN for lang, word in {"en": "hidden", "ru": "скрыто", "de": "verborgen", "es": "oculto", "zh": "已隐藏", "ar": "مخفي"}.items()}
SEES = {"en": "Only an administrator sees this", "ru": "Это видит только администратор", "de": "Das sieht nur ein Admin",
        "es": "Esto solo lo ve un administrador", "zh": "只有管理员可以查看", "ar": "لا يرى هذا إلا المسؤول"}

PREAMBLE = f"""
import "./_js_globals.mjs";
import {{ pathToFileURL }} from "node:url";
const load = (name) => import(pathToFileURL(`${{process.env.JS_ROOT}}/${{name}}.js`).href);
const {{ HiddenWords }} = await load("hidden-words"), U = await load("utils"), I = await load("i18n");
const {{ CardPin }} = await load("placement"), {{ _envDeviceState }} = await load("llama-edit"), {{ CellName }} = await load("cell-name");
const S = await load("state"), {{ BuildLineSources }} = await load("build-values"), {{ CellLines }} = await load("cell-lines");
const {{ HiddenFields }} = await load("hidden-fields"), {{ SettingRow }} = await load("settings-model"), {{ LaunchSetEditor }} = await load("launch-set-editor");
const MARK = {json.dumps(MARK)}, SIGN = HiddenWords.SIGN;
// A field of the page, and what an edit of it comes to: "made", or "stopped" before it is.
const edits = (value, note) => {{
  let hears; HiddenFields.watch({{ addEventListener: (kind, hand, early) => {{ if (kind === "beforeinput" && early) hears = hand; }} }});
  let made = "made"; hears({{ target: {{ value, matches: (selector) => note === true && selector.includes(".nsd-note-input") }}, preventDefault: () => {{ made = "stopped"; }} }});
  return made;
}};
const reset = () => {{}};
const inEach = async (say) => {{
  const said = {{}};
  for (const lang of {json.dumps(list(HIDDEN))}) {{ await I.setLang(lang); said[lang] = say(); }}
  await I.setLang("en");
  return said;
}};
"""

PINS = [
    ("a_failed_restart_keeps_both_messages_private", 'const { CellError } = await load("cell-error");',
     """Object.values(await inEach(() => {
        const crash = { reason: MARK, tail: MARK, startFailed: MARK }, said = CellError.fell({ lastError: MARK, crash });
        return [said.friendly === I.t("onlyAdminSees"), said.raw, CellError.stillDown(crash) === I.t("onlyAdminSees")];
     }))""", json.dumps([[True, "", True]] * len(HIDDEN)), "A failed restart and the original crash have the same visibility (#772)."),
    ("the_two_sides_hold_one_mark", "", "[HiddenWords.MARK, SIGN, /[\\s,=]/.test(HiddenWords.MARK + SIGN)]", json.dumps([MARK, SIGN, False], ensure_ascii=False),
     "пометка страницы и знак за её словом — те же, что у контроллера; negative: в них нет знаков, по которым страница режет переменные и слова команды"),
    ("the_word_is_the_reader_s", "", "await inEach(() => U.escapeHtml(`run ${MARK} & ${MARK}`))",
     json.dumps({lang: f"run {word} &amp; {word}" for lang, word in HIDDEN.items()}, ensure_ascii=False),
     "на месте каждой пометки — слово на языке страницы, остальное экранировано как всегда"),
    ("a_sentence_with_a_hidden_word_in_it", "",
     """[I.t("cwCrashDetail", { at: "12:00", reason: MARK }, true), U.escapeHtml(I.t("cwCrashDetail", { at: "12:00", reason: MARK })),
         I.t("cwCrashDetail", { at: "12:00", reason: MARK }), I.t("cwCrashDetail", { at: "12:00", reason: "gone" })]""",
     json.dumps([f"last at 12:00: hidden{SIGN}"] * 3 + ["last at 12:00: gone"], ensure_ascii=False),
     "пометка внутри переведённой фразы — тоже слово, как бы фразу ни рисовали: в разметке, в подсказке, в вопросе; negative: без пометки фраза прежняя"),
    ("only_the_mark_is_a_mark", "",
     """["hidden", "<hidden>", "‹", "", 0, null].map((one) => [U.escapeHtml(one), HiddenWords.is(one)])""",
     '[["hidden",false],["&lt;hidden&gt;",false],["‹",false],["",false],["0",false],["null",false]]',
     "negative: похожий текст, пустое место и число остаются собой"),
    ("a_whole_mark_is_told_from_a_word_with_one_inside", "", "[HiddenWords.is(MARK), HiddenWords.is(`bash ${MARK}`)]", "[true, false]",
     "скрытое целиком отличается от строки, где скрыта часть"),
    ("a_field_with_a_hidden_word_is_not_typed_into", "",
     """await inEach(() => [U.escapeHtml(`HF_TOKEN=${MARK}\\nDEVICE=cuda`), U.escapeHtml(MARK), HiddenWords.fields({ ENV: `A=${MARK}` }).ENV, MARK].map(edits))""",
     json.dumps({lang: ["stopped"] * 4 for lang in HIDDEN}, ensure_ascii=False),
     "поле, где на месте значения стоит слово, не правится: ни в разметке, ни в форме сборки, ни на одном языке"),
    ("a_mark_pasted_into_a_note_can_be_removed", "", "[edits(MARK, true), edits(MARK)]", '["made","stopped"]',
     "a note can be corrected, a field with a hidden key stays shut"),
    ("a_field_with_a_value_is_typed_into", "",
     """[...Object.values(await inEach(() => U.escapeHtml(MARK).replace(SIGN, ""))), "", "DEVICE=cuda", undefined].map(edits)""",
     json.dumps(["made"] * 9), "negative: то же слово, набранное человеком, пустое поле, значение и не поле вовсе правятся как прежде"),
    ("a_setting_with_a_hidden_value_has_no_control", "",
     """[[MARK, null], [undefined, { key: "aliasNotChoice", word: MARK }], ["4096", null], [undefined, null]].map(([value, refusal]) =>
        new SettingRow({ alias: { id: "u-key", template: { type: "text" } }, value, refusal, editable: true }).editable)""",
     "[false, false, true, true]", "настройка, значение которой скрыто, стоит словом, без поля; negative: известное значение и пустое место правятся"),
    ("a_set_keeps_a_hidden_value_out_of_its_controls", "",
     """[["boolean", MARK], ["number", MARK], ["text", MARK], ["number", 7]].map(([type, value]) => {
        const window = Object.assign(new LaunchSetEditor({}), { row: { values: { a: value } }, entries: [{ id: "a", group: "g", template: { type } }] });
        const input = window.input({ id: "a", name: "A", group: "g", template: { type } }), typed = /<input data-set-value[^>]*type="(\\w+)"[^>]*value="([^"]*)"/.exec(input);
        window.dialog = { querySelectorAll: (which) => [which.includes("include") ? { checked: true, dataset: { setInclude: "a" } } : { dataset: { setValue: "a" }, value: typed[2] }] };
        return [typed[1], window.readValues().a]; })""",
     json.dumps([["text", f"hidden{SIGN}"]] * 3 + [["number", 7]], ensure_ascii=False),
     "скрытое значение набора стоит словом и уходит словом, которое контроллер не примет, а не «включено» и не пустым числом; negative: число остаётся числом"),
    ("a_refused_save_is_said_in_words", "",
     """Object.values(await inEach(() => U.refusalSaid({ error: "x", key: "hiddenSentBack", params: { field: "config.ENV" } }))).map((words) => [words.includes("config.ENV"), words === "x"])""",
     json.dumps([[True, False]] * 6), "отказ в записи назван на языке читателя, с именем поля"),
    ("the_name_of_a_build_says_the_word_itself", "S.setState({ runners: [] });",
     """await inEach(() => { const named = new CellName({ cellId: "c1", slotConfig: { RUNNER: "custom", CELL_KIND: "command", COMMAND: `bash ${MARK}` } });
        return [named.shown, named.title, named.commandText]; })""",
     json.dumps({lang: [f"bash {word}"] * 3 for lang, word in HIDDEN.items()}, ensure_ascii=False),
     "имя сборки со своей командой: страница пишет его и в подсказки, мимо разметки, поэтому слово стоит уже в имени"),
    ("a_saved_build_is_named_by_its_line_as_it_is_shown", "S.setState({ runners: [] });",
     """[["exec run --api-key fake", "exec run --api-key ••••"], ["run --port 1", ""], ["", "/srv/serve --port 1"]].map(([COMMAND, savedCommand]) =>
        new CellName({ cellId: "c1", slotConfig: { RUNNER: "custom", CELL_KIND: "command", COMMAND }, savedCommand }).commandText)""",
     '["run --api-key ••••","run --port 1",""]',
     "имя сохранённой сборки со своей командой — её строка, как контроллер её показывает, с точками на месте ключа; новая сборка, ещё без строки "
     "контроллера, названа тем, что набрано; negative: сборку пакета без своей команды её длинной строкой запуска не называют"),
    ("a_closed_address_is_said_in_words", "",
     """await inEach(() => { const said = { error: "read-only account", key: "onlyAdminSees", params: { path: "/api/cell-log" } };
        return [new U.ApiRefusal({ status: 403, statusText: "Forbidden" }, said).message, U.refusalSaid(said), U.isAdminsOnly(said)]; })""",
     json.dumps({lang: [words, words, True] for lang, words in SEES.items()}, ensure_ascii=False),
     "закрытый адрес: страница говорит, кто это видит, на языке читателя и без номера ответа"),
    ("the_line_of_a_build_says_who_reads_it", "",
     """await inEach(() => { const said = { error: "read-only account", key: "onlyAdminSees", params: { path: "/api/llama-command-preview" } };
        return CellLines.gap(BuildLineSources.said(U.refusedLine({ data: said }), new Map(), [])); })""",
     json.dumps(SEES, ensure_ascii=False), "на месте строки запуска читатель видит, кто её видит, а не «контроллер не вернул команду»"),
    ("a_refused_line_keeps_its_own_words", "",
     """[{ data: { ok: false, error: "no room" } }, { data: { error: "read-only account" } }, { data: null }, new Error("no network"), null].map(U.refusedLine)""",
     '[{"ok":false,"error":"no room"},null,null,null,null]',
     "отказ самой строки говорит свои слова; negative: другой отказ, ответ не от контроллера и обрыв сети — «не спросить», как прежде"),
    ("another_refusal_is_not_that_one", "", """[U.isAdminsOnly({ error: "read-only account" }), U.isAdminsOnly(null), U.refusalSaid({ error: "read-only account" })]""",
     '[false, false, "read-only account"]', "negative: отказ без этого ключа — прежний отказ, и его слова прежние"),
    ("the_card_of_a_build_stays_told", "",
     """[`HF_TOKEN=${MARK},CUDA_VISIBLE_DEVICES=1`, `A=${MARK}\\nTTS_DEVICE=cuda`, `A=${MARK}\\nDEVICE=cpu`, `A=${MARK}\\nCUDA_VISIBLE_DEVICES=`, `A=${MARK}`]
        .map((env) => [CardPin.pin(env), _envDeviceState(env, `serve ${MARK}`)])""",
     json.dumps([["1", "auto"], ["", "gpu"], ["", "cpu"], ["", "cpu"], ["", "auto"]]),
     "карту сборки страница читает из её переменных, как и раньше: скрытые соседи этому не мешают; negative: карта не названа — страница её не выдумывает"),
    ("the_controller_leaves_those_variables", "", "null", json.dumps(None if set(CARD) == {"CUDA_VISIBLE_DEVICES", "TTS_DEVICE", "DEVICE"} else CARD),
     "контроллер оставляет открытыми ровно те переменные, по которым страница рисует карту"),
]


if __name__ == "__main__":
    sys.exit(run("js hidden-words", ".probe_js_hidden_words.tmp.mjs", PREAMBLE, PINS))
