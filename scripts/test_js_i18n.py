#!/usr/bin/env python3
"""Snapshot of static/js/i18n.js — translation and applying language/theme to the page.

What's pinned by value. `t` — the key in the current language, else English,
else the key itself; substitutions via replaceAll (a placeholder can appear
twice); a count (`{n, plural, …}`, i18n-data.js Counting, issue #135) in the
figures of the string's language and the form its word takes for the number,
in all six languages, written only from a number. `fieldHelp` — by language, then English, then empty. `applyLanguage`
— every family of attributes: data-i18n (text), placeholder, title+aria,
aria-only, field tooltips IN PLACE (without rebuilding inputs — that would
lose unsaved edits), then the `caravan:langchange` event for composite text
and redrawing the dropdown. `setLang` — an unknown code or the same one does
nothing; otherwise the language table loads, the code is saved, the page
repaints, the page's own hook is called. The dropdown: open/close, picking,
clicking outside, Escape, missing elements. Theme — the root's attribute and
the active button.

The real module, real i18n-data (language tables load dynamically). The DOM
is a dict, by id and by selector.

Run: python3 scripts/test_js_i18n.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402


def _table(code):
    """Every one-string line of a language file — a pin quotes the page's own words, not a copy of them that can drift."""
    import re
    out = {}
    for key, raw in re.findall(r'^  "?([\w.-]+)"?: (".*"),$', (ROOT / f"static/js/i18n/{code}.js").read_text(encoding="utf-8"), re.M):
        try:
            out[key] = json.loads(raw)
        except ValueError:
            continue
    return out


def _said(table, key, kw):
    text = table[key]
    for name, value in kw.items():
        text = text.replace("{" + name + "}", str(value))
    return text


def en(key, **kw):
    return _said(_table("en"), key, kw)


def ru(key, **kw):
    """The same words in Russian: an English literal left in the code says the English words there too."""
    return _said(_table("ru"), key, kw)


def sign_in_pages():
    """/login and /setup as the controller gives them: the one shell, and what routes/auth.rs changes in it for the first run. A change whose words the shell does
    not hold would be no change, and the first run would call itself a sign-in: it is named here."""
    import re
    admin = ROOT / "rust/crates/admin/src"
    shell, auth = (admin / "web/page_shell.html").read_text(encoding="utf-8"), (admin / "routes/auth.rs").read_text(encoding="utf-8")
    body = auth[auth.index("fn setup_page()"):auth.index("fn login(")]
    setup = shell
    for old, new in re.findall(r'\.replace\(\s*("(?:[^"\\]|\\.)*"),\s*("(?:[^"\\]|\\.)*"),?\s*\)', body):
        setup = setup.replace(json.loads(old), json.loads(new)) if json.loads(old) in setup else f"not in the shell: {old}"
    return {"login": shell, "setup": setup}


STUBS = "form"

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
localStorage.clear();
globalThis.__events = []; globalThis.dispatchEvent = (ev) => { globalThis.__events.push(ev.type); return true; };
globalThis.__q = {}; document.querySelectorAll = (sel) => globalThis.__q[sel] || [];
const docListeners = {}; document.addEventListener = (t, fn) => { (docListeners[t] ||= []).push(fn); };
const m = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
const D = await import(pathToFileURL(process.env.JS_ROOT + "/i18n-data.js").href);
const S = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
const cls = () => { const s = new Set(); return { add: (...c) => c.forEach((x) => s.add(x)), remove: (...c) => c.forEach((x) => s.delete(x)), toggle: (c, on) => (on ? s.add(c) : s.delete(c)), has: (c) => s.has(c) } };
const mkEl = (props = {}) => ({ textContent: "", placeholder: "", title: "", innerHTML: "", hidden: true, attrs: {}, dataset: {}, classList: cls(), listeners: {}, setAttribute(k, v) { this.attrs[k] = v; }, addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); }, querySelector(sel) { return sel === ".tooltip" ? (this.tip ||= mkEl()) : null; }, contains(x) { return x === this; }, ...props });
const F = () => globalThis.__fields;
const reset = () => { localStorage.clear(); m.onLangChange(null); globalThis.__events.length = 0; globalThis.__q = {}; globalThis.__fields = {}; document.documentElement = { dataset: {}, lang: "" }; S.setState(null); };
reset();
const out = {};
"""

PINS = [
    ("t_lookup_fallback_and_key", '', '[m.t("saved"), m.t("noSuchKey"), m.t("gcFreed", { gb: "1.2" })]', '["Saved.","noSuchKey","1.2\u00a0GB freed"]', "перевод: английский по умолчанию; неизвестный ключ — сам ключ; подстановка"),
    ("t_replaces_repeated_placeholder", '', '(s => [(s.match(/ZZQ/g) || []).length, s.includes("{port}")])(m.t("scoutFindNone", { networks: "x", port: "ZZQ" }))', '[2,false]', "плейсхолдер, встречающийся дважды, подставляется оба раза"),
    ("t_uses_current_language_with_english_fallback", '', 'await (async () => { await m.setLang("ru"); D.messages.en.__probeKey = "probe-en"; const a = [m.lang, m.t("saved") !== "Saved.", m.t("noSuchKey"), m.t("__probeKey")]; delete D.messages.en.__probeKey; await m.setLang("en"); return [...a, m.t("saved")]; })()', '["ru",true,"noSuchKey","probe-en","Saved."]',
     "на русском — русская строка; ключ, которого нет ни в одной таблице, — сам ключ; ключ только в английской таблице — английский текст (в настоящих таблицах такого нет: гвард полного покрытия, поэтому проба); обратно на английский"),
    # Issue #167: the controller's refusal of a start reached the operator as a toast of its English sentence. An answer that names its
    # refusal by a key (rules::AppError::said) is now said by the page in the reader's language — and a key the tables do not hold is still
    # the sentence it was said with, never the bare key and never nothing.
    ("error_words_of_a_refusal_the_page_has", '',
     'await (async () => { const err = { message: "MiniCPM/o loads with its own Python code", data: { error: "MiniCPM/o loads with its own Python code", '
     'key: "startCodeRefused", params: { model: "MiniCPM/o", field: "TRUST_REMOTE_CODE" } } };'
     ' const r = [m.errorWords(err)]; await m.setLang("ru"); r.push(m.errorWords(err)); await m.setLang("en"); return r; })()',
     json.dumps([en("startCodeRefused", model="MiniCPM/o", field="TRUST_REMOTE_CODE"),
                 ru("startCodeRefused", model="MiniCPM/o", field="TRUST_REMOTE_CODE")], ensure_ascii=False),
     "issue #167: отказ, названный ключом, для которого у страниц есть слова, — этими словами языка читателя, с params подставленными "
     "(модель и поле доверия из ответа контроллера)"),
    ("error_words_of_a_refusal_the_page_lacks", '',
     '[m.errorWords({ message: "no such cell", data: { error: "no such cell", key: "noSuchKeyAnywhere", params: {} } }),'
     ' m.errorWords({ message: "no such cell", data: { error: "no such cell" } }), m.errorWords(new Error("gateway said this")),'
     ' m.errorWords({ error: "said on the wire" }), m.errorWords("a plain word")]',
     '["no such cell","no such cell","gateway said this","said on the wire","a plain word"]',
     "negative: ключа нет в таблицах — та фраза, которой отказали (ни голого ключа, ни пустоты вместо причины); отказ без ключа; бросок api() "
     "без ответа контроллера (страница шлюза); ответ без Error; строка вместо ошибки — всё как было до ключей"),
    # N103: while the caravan has not read its settings file, a change on any page is refused with this key, and most pages show an error by its
    # message. The words are put in where the error is made (utils.js api), for all of them at once.
    ("unread_settings_are_said_by_the_error_itself",
     'globalThis.__fetchReply["/api/pools/create"] = { __status: 409, error: "the caravan did not read its settings file", key: "settingsUnread", params: { file: "admin.json", why: "the file is empty" } };'
     ' globalThis.__fetchReply["/api/start"] = { __status: 409, error: "loads with its own Python code", key: "startCodeRefused", params: { model: "M", field: "F" } };',
     'await (async () => { const { api } = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href);'
     ' const said = async (path) => { try { await api(path, { method: "POST", body: {} }); return "no throw"; } catch (e) { return [e.message, e.status, e.data.key]; } };'
     ' const r = [await said("/api/pools/create")]; await m.setLang("ru"); r.push(await said("/api/pools/create"), await said("/api/start")); await m.setLang("en"); return r; })()',
     json.dumps([[en("settingsUnread", file="admin.json", why="the file is empty"), 409, "settingsUnread"],
                 [ru("settingsUnread", file="admin.json", why="the file is empty"), 409, "settingsUnread"],
                 [ru("startCodeRefused", model="M", field="F"), 409, "startCodeRefused"]], ensure_ascii=False),
     "Отказ из-за настроек и другой известный отказ приходят на языке страницы. Код ответа и ключ сохранены."),
    ("the_same_words_for_both_refusals_inside_and_outside_api", "",
     """await (async () => {
       const u = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href);
       const result = [];
       for (const lang of ["ru", "ar"]) {
         await m.setLang(lang);
         for (const [status, key, params] of [[409, "settingsUnread", {file:"admin.json", why:"EOF"}],
                                               [502, "driverOtherMachine", {host:"Studio", other:"Lab"}],
                                               [502, "scoutRolledBack", {host:"Studio"}]]) {
           const answer = {error:"wire", key, params};
           globalThis.__fetchReply["/api/start"] = {__status: status, ...answer};
           const words = u.refusalSaid(answer);
           const direct = u.answerSaid({ response: { ok: false }, data: answer });
           let thrown, refused;
           try { await u.api("/api/start"); } catch (e) { thrown = e; }
           try { u.agreed(answer); } catch (e) { refused = e; }
           result.push([words, [direct.error, thrown.message, refused.message].every(text => text === words),
                        thrown.status, thrown.data.error, thrown.data.key, refused.refused]);
         }
       }
       await m.setLang("en");
       return result;
     })()""",
     json.dumps([[_said(_table(lang), key, params), True, status, "wire", key, True]
                 for lang in ("ru", "ar") for status, key, params in (
                     (409, "settingsUnread", {"file": "admin.json", "why": "EOF"}),
                     (502, "driverOtherMachine", {"host": "Studio", "other": "Lab"}),
                     (502, "scoutRolledBack", {"host": "Studio"}))], ensure_ascii=False),
     "Отказы #769 и #771 видны на языке страницы через api, answerSaid и agreed. Исходный ответ остаётся в ошибке."),
    # Issue #772: a start refused because its machine has no whole version of the engine (rust EngineUse::refusal) was an English sentence on every page.
    ("a_start_refused_for_its_version_is_said_in_every_language", "",
     """await (async () => {
       const params = { engine: "strata", machine: "Studio", version: "v0.2.28" }, out = []; let english;
       for (const lang of ["en", "ru", "de", "es", "zh", "ar"]) {
         await m.setLang(lang);
         const said = ["engineStartNotWhole", "engineStartNoneInUse", "engineStartNotSaid", "engineStartNoSource"].map((key) => m.errorWords({ error: "wire", key, params }));
         if (lang === "en") english = said;
         out.push([new Set([...said, "wire"]).size, said.filter((words) => english.includes(words)).length, said.map((words) => [...Object.values(params).filter((one) => words.includes(one)), words.includes("{")])]);
       }
       await m.setLang("en");
       return out;
     })()""",
     json.dumps([[5, own, [["strata", "Studio", "v0.2.28", False], ["strata", "Studio", "v0.2.28", False], ["strata", "Studio", False], ["strata", False]]] for own in (4, 0, 0, 0, 0, 0)]),
     "Отказ пуска без целой версии движка сказан на каждом языке: четыре причины — четыре разные фразы, в них движок, машина и версия, и ни одна не осталась английской"),
    ("has_key_only_for_words_the_tables_hold", '',
     '[D.hasKey("en", "startCodeRefused"), D.hasKey("ru", "startCodeRefused"), D.hasKey("ru", "saved"), D.hasKey("en", "noSuchKeyAnywhere"),'
     ' D.hasKey("en", undefined), D.hasKey(undefined, "saved")]',
     '[true,true,true,false,false,true]',
     "hasKey — то, по чему errorWords решает: свои слова, английские (как читает translate), чужого языка ключ, ключа нет ни в одной таблице, "
     "ключа нет вовсе; языка нет — те же английские слова, что и у translate, а не false под его ответом"),
    # Issue #135: a string that counts is written by the page's language — its figures and the form its word takes for the number — by one
    # rule (i18n-data.js Counting) every page asks through t(). «Обученное окно: 131,072 токенов» was the browser's figures and no form.
    ("count_in_the_page_language", '',
     'await (async () => { const r = []; for (const code of ["en", "zh", "es", "de", "ru", "ar"]) { await m.setLang(code); r.push(m.t("launchTrained", { n: 131072 })); } await m.setLang("en"); return r; })()',
     '["Trained window: 131,072 tokens","训练窗口：131,072 个词元","Ventana entrenada: 131.072 tokens","Trainiertes Fenster: 131.072 Tokens","Обученное окно: 131\\u00a0072 токена","نافذة التدريب: 131,072 رمزاً"]',
     "issue #135: окно обучения — цифрами языка страницы (131 072 по-русски, 131.072 по-немецки и по-испански, арабский — латинскими цифрами, как его таблица), "
     "слово — в форме числа (131 072 — «токена», по-арабски 72 на конце — «رمزاً»); negative: «131,072 токенов» — цифры браузера и одна форма на все числа"),
    ("count_form_follows_the_number", '',
     'await (async () => { const tail = (s) => s.slice(s.indexOf(": ") + 2); const run = async (code, ns) => { await m.setLang(code); return ns.map((n) => tail(m.t("launchTrained", { n }))); }; const r = [await run("ru", [1, 2, 5, 11, 21, 22, 111, 1.5]), await run("ar", [0, 1, 2, 3, 11, 100, 102]), await run("en", [1, 2]), await run("es", [1, 1000000])]; await m.setLang("en"); return r; })()',
     '[["1 токен","2 токена","5 токенов","11 токенов","21 токен","22 токена","111 токенов","1,5 токена"],["0 رمز","رمز واحد","رمزان","3 رموز","11 رمزاً","100 رمز","102 رمز"],["1 token","2 tokens"],["1 token","1.000.000 tokens"]]',
     "форма слова — по правилу языка для этого числа: по-русски 1 и 21 — «токен», 2 и 22 — «токена», 5, 11 и 111 — «токенов», дробь — «токена»; по-арабски все шесть форм; "
     "по-испански миллион — своя форма many; negative: число 11 не берёт формы 1, а 111 — формы 11 не по последней цифре"),
    ("the_limit_in_a_refusal_is_a_count", '',
     'm.errorWords({ data: { key: "bvTextLength", params: { n: "160" } } })',
     '"Text of 1 to 160 characters, no control characters."', "the wire sends a string, the sentence takes a number"),
    ("a_count_written_in_figures_is_a_count", '',
     '[m.t("launchTrained", { n: "1" }), m.t("launchTrained", { n: "131072" }), m.errorWords({ data: { key: "answersShort", params: { n: "8" } } }), m.errorWords({ data: { key: "trainKv", params: { arch: "qwen4", version: "0.6", kv: "fp8", slots: "1" } } })]',
     '["Trained window: 1 token","Trained window: 131,072 tokens","The password is shorter than 8 characters.","qwen4 on 0.6 does not support --kv fp8 with 1 slot."]',
     "issue #787: число, записанное одними цифрами, — число: так его присылает контроллер в отказе и так его передают страницы; negative: отказ «пароль короче» выходил с заготовкой "
     "«{n, plural, one …}» вместо слов — число из ответа переводили в число для одного отказа из двух"),
    ("a_count_nobody_knows", '',
     'await (async () => { const r = [m.t("launchTrained", { n: "?" }), m.t("pbQueueChipTitle", { busy: "0", slots: "?", n: "0" }), m.t("pbQueueChipTitle", { busy: "1", slots: "1", n: "0" })]; await m.setLang("ru"); r.push(m.t("pbQueueChipTitle", { busy: "0", slots: "?", n: "0" }), m.t("hardwareMeasureMemory", { threads: "?", seconds: "?" })); await m.setLang("en"); return r; })()',
     '["Trained window: ? tokens","The model\'s queue: 0 of ? slots busy, 0 waiting","The model\'s queue: 1 of 1 slot busy, 0 waiting",'
     '"Очередь модели: занято 0 из ? слотов, ждут 0","Память, копирование ? ядрами, ?\\u00a0с"]',
     "issue #787: число, которого страница не знает, она пишет знаком «?» — слово рядом стоит как при многих, заготовка строки на страницу не выходит; "
     "по-русски это слово — форма `other` обеих строк, где неизвестно целое число: «из ? слотов», а не «из ? слота»"),
    ("count_needs_a_number", '',
     '[m.t("launchTrained", { n: "131,072" }), m.t("launchTrained"), m.t("launchTrained", { n: NaN }), m.t("gcFreed", { gb: 1234.5 })]',
     '["Trained window: {n, plural, one {# token} other {# tokens}}","Trained window: {n, plural, one {# token} other {# tokens}}","Trained window: {n, plural, one {# token} other {# tokens}}","1234.5\u00a0GB freed"]',
     "negative: счёт пишется только из числа — уже отформатированная строка (то, что давал toLocaleString), отсутствующее и NaN оставляют блок как написан, "
     "ничего не угадано; простая подстановка {gb} числа не форматирует — порты и прочие числа строк не тронуты"),
    ("count_in_the_strings_own_language", '',
     'await (async () => { D.messages.en.__probeCount = "{n, plural, one {# thing} other {# things}}"; await m.setLang("ru"); D.messages.ru.__probeOther = "{n, plural, other {# штук}}"; const r = [m.t("__probeCount", { n: 131072 }), m.t("__probeOther", { n: 1 }), D.Counting.of("ar-EG").figure(131072)]; delete D.messages.en.__probeCount; delete D.messages.ru.__probeOther; await m.setLang("en"); return r; })()',
     '["131,072 things","1 штук","131,072"]',
     "строка, которой нет на языке страницы, считается по правилам своего языка — английскими цифрами и формами; форма, которую блок не назвал, — other "
     "(в настоящих таблицах такого нет: гвард check_messages_i18n требует все формы языка); цифры латинские и там, где ICU по умолчанию дал бы арабско-индийские (ar-EG)"),
    ("count_of_exactly_one", '',
     'await (async () => { D.messages.en.__probeOne = "{v, plural, =1 {version} other {versions}} {names}"; await m.setLang("ru"); D.messages.ru.__probeOne = "{v, plural, =1 {старая версия} other {старые версии}} {names}";'
     ' const says = (v) => m.t("__probeOne", { v, names: "0.8.0" }), r = [1, 2, 5, 11, 21, 31, 1.5, 0].map(says); await m.setLang("en"); r.push(says(1), says(21)); delete D.messages.en.__probeOne; delete D.messages.ru.__probeOne; return r; })()',
     '["старая версия 0.8.0","старые версии 0.8.0","старые версии 0.8.0","старые версии 0.8.0","старые версии 0.8.0","старые версии 0.8.0","старые версии 0.8.0","старые версии 0.8.0","version 0.8.0","versions 0.8.0"]',
     "issue #760: «=1 {…} other {…}» — один или несколько: слово, рядом с которым стоит не число, а имена, говорит о двадцати одной то же, что о двух, "
     "хотя у русского языка 21 форма та же, что у 1"),
    ("count_leaves_no_key_alone", '', '[m.t(undefined) === undefined, m.t(null) === null]', '[true,true]',
     "negative: ключ, которого не назвали, отвечает как прежде — undefined, без исключения: правило счёта не трогает того, что не строка "
     "(страница машины зовёт t() с ключом, которого нет, и на это опирается — 11 пинов test_js_topology_nodes.py падали на «includes» у undefined)"),
    ("set_lang_noops", '', 'await (async () => { await m.setLang("zz"); const a = m.lang; await m.setLang(""); await m.setLang("en"); return [a, m.lang, localStorage.getItem("llamacppAdminLang")]; })()', '["en","en",null]', "negative: неизвестный, пустой и тот же код — ничего, в хранилище ничего"),
    ("set_lang_persists_applies_and_calls_hook", '', 'await (async () => { let hooked = 0; m.onLangChange(() => hooked++); await m.setLang("de"); const r = [localStorage.getItem("llamacppAdminLang"), document.documentElement.lang, hooked, [...globalThis.__events]]; await m.setLang("en"); return r; })()', '["de","de",1,["caravan:langchange"]]',
     "смена языка: сохранена, применена к корню, хук страницы вызван, событие для составных текстов отправлено"),
    ("init_language_loads_stored", '', 'await (async () => { localStorage.setItem("llamacppAdminLang", "fr"); const r = await m.initLanguage(); return [r, m.lang]; })()', '["en","en"]',
     "as-is: initLanguage грузит ТЕКУЩИЙ `lang` (прочитанный при импорте модуля), а не значение из хранилища на момент вызова"),
    ("draft_gpu_message", '',
     'await (async () => { const result = []; for (const lang of ["en","ru","de","es","zh","ar"]) { await m.setLang(lang); result.push(m.t("trainDraftMismatch").includes(m.t("rackTrain"))); } await m.setLang("en"); return result; })()',
     '[true,true,true,true,true,true]', "The draft GPU refusal names the control where the user can change that GPU in every language."),
    ("a_language_is_a_translation_only", '',
     'await (async () => { await m.setLang("ar"); const r = [document.documentElement.lang, document.documentElement.dir ?? "unset", D.LANGS.some((l) => "dir" in l)]; await m.setLang("en"); return [...r, document.documentElement.lang]; })()',
     '["ar","unset",false,"en"]',
     "язык — только перевод: арабский применён (lang=ar), а направление страницы не тронуто, и ни у одного языка в LANGS его нет; negative: уход на английский "
     "возвращает lang=en (владелец, 2026-11-07: «пусть просто будет перевод… не надо ломать интерфейс»)"),
    ("field_help_fallbacks", '', '[typeof m.fieldHelp("THREADS"), m.fieldHelp("THREADS").length > 0, m.fieldHelp("NOPE_FIELD")]', '["string",true,""]', "подсказка поля: строка на языке или английская; неизвестное поле — пусто"),
    # #447: the words a package says of a field it names (`words.fields.<FIELD>`, #443) reach every page through fieldHelp, from the registry
    # rows the page already holds: the one way the page learns of them is setState, so a pin that sets the state is the pin of the wiring.
    ("field_help_says_the_package_words_first", '',
     'await (async () => { S.setState({ runners: [{ id: "x", words: { fields: { THREADS: { en: "The package\'s own words", ru: "Слова пакета" }, NEW_FIELD: { en: "Only the package knows" } } } }] });'
     ' const r = [m.fieldHelp("THREADS"), m.fieldHelp("NEW_FIELD")]; await m.setLang("ru"); r.push(m.fieldHelp("THREADS"), m.fieldHelp("NEW_FIELD")); await m.setLang("de"); r.push(m.fieldHelp("THREADS")); await m.setLang("en"); return r; })()',
     '["The package\'s own words","Only the package knows","Слова пакета","Only the package knows","The package\'s own words"]',
     "#447: подсказка поля — сначала слова пакета (язык страницы, затем английский), потом словарь; поле, которое знает только пакет, имеет подсказку; "
     "негатив: язык без слов пакета читает английские слова пакета, а не словарную строку"),
    ("field_help_without_package_words_is_the_dictionary", '',
     '(() => { const before = [m.fieldHelp("THREADS"), m.fieldHelp("NOPE_FIELD")];'
     ' S.setState({ runners: [{ id: "x", words: { name: { en: "x" } } }, { id: "y" }] }); const named = [m.fieldHelp("THREADS"), m.fieldHelp("NOPE_FIELD")];'
     ' S.setState({ runners: [{ id: "x", words: { fields: { THREADS: { en: "gone" } } } }] }); S.setState({ runners: [] }); const gone = [m.fieldHelp("THREADS")];'
     ' return [before[0].length > 0, before[1], JSON.stringify(named) === JSON.stringify(before), gone[0] === before[0]]; })()',
     '[true,"",true,true]',
     "#447 negative: пакеты без слов полей (или без `words` совсем) ничего не меняют — словарная подсказка, неизвестное поле — пусто; "
     "когда ответ контроллера сменился и слов поля там больше нет, их нет и на странице (реестр заменяется целиком, не копится)"),
    ("readiness_help_warns_about_the_first_request", "",
     r"""await (async () => {
       const { readFileSync } = await import("node:fs");
       const html = readFileSync(process.env.JS_ROOT + "/../index.html", "utf8");
       const missed = [];
       if (!html.includes('data-i18n="cmdHealthOffNote">' + m.t("cmdHealthOffNote") + '<')) missed.push("initial note");
       for (const [lang, early, wait] of [
         ["ru", "до загрузки модели", "дождаться"], ["en", "before the model loads", "wait"],
         ["de", "bevor das Modell geladen ist", "warten"], ["es", "antes de que se cargue el modelo", "esperar"],
         ["zh", "模型加载完成前", "等待"], ["ar", "قبل تحميل النموذج", "لانتظار"]
       ]) {
         const {default: words} = await import(pathToFileURL(process.env.JS_ROOT + "/i18n/" + lang + ".js").href);
         const tip = words.cmdHealthOffNote;
         if (![early, wait, "HTTP"].every(word => tip.includes(word))) missed.push(lang);
       }
       return missed;
     })()""", "[]", "#772: a readiness path lets a custom command wait for the model instead of serving early"),
    ("engine_notes_name_the_installation_page", "",
     r"""await (async () => {
       const { readFileSync } = await import("node:fs");
       const html = readFileSync(process.env.JS_ROOT + "/../index.html", "utf8");
       const missing = [];
       for (const lang of ["ru", "en", "de", "es", "zh", "ar"]) {
         const {default: words} = await import(pathToFileURL(process.env.JS_ROOT + "/i18n/" + lang + ".js").href);
         for (const key of ["runnerPrismBenefits", "runnerVllmMinus", "runnerInferssdMinus", "runnerPersonaplexMinus", "runnerLfmAudioMinus",
                            "runnerStepAudio2Minus", "runnerQwen3OmniMinus", "runnerQwen3TtsMinus", "runnerMinicpmOmniMinus",
                            "vllmPanelNote", "voiceClonePanelNote", "TTS_ENGINE"]) {
           const note = key === "TTS_ENGINE" ? words.fieldHelp[key] : words[key];
           if (lang === "en" && key.endsWith("PanelNote") && !html.includes(">" + note + "<")) missing.push(["initial", key]);
           if (!note?.includes(words.engineCatalogTitle) || note.includes("venv")) missing.push([lang, key]);
         }
       }
       return missing;
     })()""", "[]", "#772: all twelve notes in each language direct the reader to Engines before starting the build"),
    ("apply_language_note_takes_the_package_words_by_field", '',
     'await (async () => { const note = () => mkEl({ dataset: { i18n: "saved", wordsField: "NEW_FIELD" } }); const plain = mkEl({ dataset: { i18n: "saved" } });'
     ' const run = (els) => { globalThis.__q = { "[data-i18n]": els }; m.applyLanguage(); return els.map((e) => e.textContent); };'
     ' const none = run([note(), plain]); S.setState({ runners: [{ id: "x", words: { fields: { NEW_FIELD: { en: "Said by the package", ru: "Сказано пакетом" } } } }] });'
     ' const said = run([note(), plain]); await m.setLang("ru"); const ru = run([note()]); await m.setLang("de"); const de = run([note()]); await m.setLang("en"); return [none, said, ru, de]; })()',
     '[["Saved.","Saved."],["Said by the package","Saved."],["Сказано пакетом"],["Said by the package"]]',
     "#447: заметка панели, названная полем (`data-words-field`), говорит слова пакета об этом поле, а пока пакет их не сказал — слово словаря, которое называет "
     "(та же строка, что была); заметка без поля — как прежде; язык без слов пакета — английские слова пакета"),
    ("apply_language_field_tips_follow_the_package_words", '',
     '(() => { S.setState({ runners: [{ id: "x", words: { fields: { THREADS: { en: "Package threads" } } } }] }); const fh = mkEl({ dataset: { fieldhelp: "THREADS" } }); const fht = mkEl({ dataset: { fieldhelpText: "THREADS" } });'
     ' globalThis.__q = { "[data-fieldhelp]": [fh], "[data-fieldhelp-text]": [fht] }; m.applyLanguage(); return [fh.tip.textContent, fh.attrs["aria-label"], fht.textContent, m.labelWithTip("THREADS").includes("Package threads")]; })()',
     '["Package threads","THREADS: Package threads","Package threads",true]',
     "#447: уже нарисованные подсказки полей и новая разметка берут слова пакета — одна дорога, fieldHelp"),
    ("panel_notes_of_a_field_name_that_field_in_the_page", '',
     'await (async () => { const { readFileSync } = await import("node:fs"); const html = readFileSync(process.env.JS_ROOT + "/../index.html", "utf8");'
     ' return [...html.matchAll(/data-i18n="(\\w+)" data-words-field="(\\w+)"/g)].map((m) => m.slice(1)); })()',
     '[["strataDsFilesNote","STRATA_ENGRAM_FILE"],["pmImageInputHelp","BASALT_VISION"],["voiceClonePanelNote","TTS_ENGINE"]]',
     "#447: три заметки панели ячейки — про поле Strata DS, про ввод картинок Basalt и про движок голосового клона — названы своим полем в index.html, и только они: "
     "пакет, который скажет слова этого поля (`words.fields`), заменит заметку, а без слов пакета остаётся слово словаря, как было; "
     "negative: заметка, у которой поле снято из разметки, не читает слова пакета, и пин краснеет"),
    ("label_with_tip_markup", '', '(h => [h.includes(\'<label for="THREADS">THREADS</label>\'), h.includes(\'data-fieldhelp="THREADS"\'), h.includes("aria-label=\\"THREADS: "), h.includes(\'<span class="tooltip" role="tooltip">\')])(m.labelWithTip("THREADS"))', '[true,true,true,true]', "подпись поля с кнопкой-подсказкой и tooltip"),
    ("help_tip_escapes", '', '(h => [h.includes(\'data-i18n-tip="saved"\'), h.includes("aria-label=\\"Saved.\\""), (h.match(/Saved\\./g) || []).length])(m.helpTip("saved"))', '[true,true,2]', "инлайн-подсказка по ключу: текст в aria и в tooltip"),
    ("apply_theme", '', '(() => { const a = mkEl({ dataset: { themeChoice: "dark" } }); const b = mkEl({ dataset: { themeChoice: "light" } }); globalThis.__q["[data-theme-choice]"] = [a, b]; m.applyTheme(); return [document.documentElement.dataset.theme, a.classList.has("active"), b.classList.has("active")]; })()', '["dark",true,false]', "тема: атрибут корня и активная кнопка"),
    ("apply_language_attribute_families", '', '(() => { const el = { i18n: mkEl({ dataset: { i18n: "saved" } }), ph: mkEl({ dataset: { i18nPlaceholder: "saved" } }), title: mkEl({ dataset: { titleI18n: "saved" } }), aria: mkEl({ dataset: { i18nAria: "saved" } }), fh: mkEl({ dataset: { fieldhelp: "THREADS" } }), fht: mkEl({ dataset: { fieldhelpText: "THREADS" } }), tip: mkEl({ dataset: { i18nTip: "saved" } }) }; globalThis.__q = { "[data-i18n]": [el.i18n], "[data-i18n-placeholder]": [el.ph], "[data-title-i18n]": [el.title], "[data-i18n-aria]": [el.aria], "[data-fieldhelp]": [el.fh], "[data-fieldhelp-text]": [el.fht], "[data-i18n-tip]": [el.tip] }; m.applyLanguage(); return [el.i18n.textContent, el.ph.placeholder, el.title.title, el.title.attrs["aria-label"], el.aria.attrs["aria-label"], "title" in el.aria.attrs || el.aria.title !== "", el.fh.tip.textContent === m.fieldHelp("THREADS"), el.fh.attrs["aria-label"].startsWith("THREADS: "), el.fht.textContent === m.fieldHelp("THREADS"), el.tip.tip.textContent, el.tip.attrs["aria-label"], [...globalThis.__events], document.documentElement.lang]; })()',
     '["Saved.","Saved.","Saved.","Saved.","Saved.",false,true,true,true,"Saved.","Saved.",["caravan:langchange"],"en"]',
     "применение языка: текст, placeholder, title+aria, только aria (без title), подсказки полей на месте, i18n-tip, событие, lang корня"),
    ("apply_language_composite_title", '',
     '(() => { const two = mkEl({ dataset: { titleI18n: "topologyModelsLabel modelsPageSub" } }); const same = mkEl({ dataset: { titleI18n: "saved saved" } }); globalThis.__q = { "[data-title-i18n]": [two, same] }; m.applyLanguage(); return [two.title, two.attrs["aria-label"], same.title]; })()',
     '["Models — Everything the controller can serve — sizes, which assemblies use what, and cleanup of the rest.","Models — Everything the controller can serve — sizes, which assemblies use what, and cleanup of the rest.","Saved."]',
     "issue #76: подсказка из нескольких ключей (через пробел) — подпись страницы, потом зачем она; одно и то же — один раз; имя для чтеца — то же"),
    ("the_tab_says_the_head_of_the_page_in_its_language", '',
     'await (async () => { const head = mkEl({ dataset: { i18n: "engineCatalogTitle" } }); globalThis.__q = { "[data-i18n]": [head] };'
     ' document.querySelector = (sel) => (sel === ".page-title" ? head : null); document.title = "Engines — Lama Caravan"; const said = [];'
     ' for (const code of ["en", "ru", "de", "zh", "es", "ar"]) { await m.setLang(code); m.applyLanguage(); said.push(document.title); }'
     ' await m.setLang("en"); document.querySelector = () => null; return said; })()',
     json.dumps([f"{_table(code)['engineCatalogTitle']} — Lama Caravan" for code in ("en", "ru", "de", "zh", "es", "ar")], ensure_ascii=False),
     "#787: вкладка браузера говорит то же, что заголовок страницы, на её языке, и меняется вместе с ним; прежде стояло английское из HTML на всех языках"),
    ("the_tab_keeps_a_name_and_a_page_with_no_head", '',
     'await (async () => { const head = mkEl({ textContent: "  alpha-pc ", dataset: {} }); document.querySelector = (sel) => (sel === ".page-title" ? head : null); const said = [];'
     ' await m.setLang("ru"); m.applyLanguage(); said.push(document.title); head.textContent = " "; m.applyLanguage(); said.push(document.title);'
     ' document.querySelector = () => null; document.title = "Sign in"; m.applyLanguage(); said.push(document.title); await m.setLang("en"); return said; })()',
     '["alpha-pc — Lama Caravan","alpha-pc — Lama Caravan","Sign in"]',
     "#787: имя машины в заголовке её страницы ключа не имеет — смена языка его не трогает; negative: пустой заголовок и страница без него оставляют вкладке, что было"),
    ("the_sign_in_page_says_its_tab_in_the_language", '',
     '(() => { const said = {}; for (const [name, html] of Object.entries(' + json.dumps(sign_in_pages(), ensure_ascii=False).replace("</", "<\\/") + ')) {'
     ' const worded = [...html.matchAll(/<(\\w+)[^>]*\\sdata-i18n="(\\w+)"/g)].map(([, tag, key]) => ({ tag, dataset: { i18n: key }, textContent: "" }));'
     ' const tab = worded.find(({ tag }) => tag === "title") ?? { textContent: html.match(/<title>([^<]*)/)?.[1] };'
     ' const start = new Function("document", "localStorage", html.match(/<script>([\\s\\S]*)<\\/script>/)?.[1] ?? "");'
     ' said[name] = ["en", "ru", "de", "zh", "es", "ar"].map((code) => { const list = { appendChild() {}, addEventListener() {} };'
     ' start({ documentElement: {}, createElement: () => ({}), getElementById: (id) => (id === "lang" ? list : null), querySelectorAll: (sel) => (sel === "[data-i18n]" ? worded : []) },'
     ' { getItem: () => code, setItem() {} }); return tab.textContent; }); } return said; })()',
     json.dumps({"login": [f"LAMA CARAVAN — {word}" for word in ("sign in", "вход", "Anmeldung", "登录", "inicio de sesión", "تسجيل الدخول")],
                 "setup": [f"LAMA CARAVAN — {word}" for word in ("first run", "первый запуск", "erster Start", "首次运行", "primer arranque", "التشغيل الأول")]}, ensure_ascii=False),
     "#794: вкладка страницы входа и первого запуска говорит на языке страницы; прежде стояла по-английски на всех шести"),
    ("render_lang_select", '', '(() => { globalThis.__fields = { langTriggerEmoji: mkEl(), langTriggerCode: mkEl(), langMenu: mkEl() }; m.renderLangSelect(); const h = F().langMenu.innerHTML; const heard = (row) => row.replace(/<span[^>]*aria-hidden="true"[^>]*>([^<]*)<\\/span>/g, "[$1] ").replace(/<[^>]*>/g, ""); return [F().langTriggerCode.textContent, F().langTriggerEmoji.textContent, h.includes("<svg"), h.split("</li>").slice(0, -1).map(heard), h.includes(\'lang-option selected" role="option" data-lang="en" aria-selected="true"\'), (h.match(/aria-selected="true"/g) || []).length]; })()',
     '["EN","",false,["[☕] English","[🐼] 中文","[🥘] Español","[🥨] Deutsch","[🪆] Русский","[🕌] العربية"],true,1]',
     "выпадашка (#700): у каждого языка своя картинка, скрытая от программы чтения, и название, которое она скажет один раз; одинакового значка в строках нет; "
     "кнопка прежняя — код языка и её значок из разметки; порядок прежний, отмечен ровно текущий"),
    ("render_lang_select_without_menu", '', '(() => { globalThis.__fields = { langTriggerCode: mkEl() }; m.renderLangSelect(); return F().langTriggerCode.textContent; })()', '"EN"', "negative: без меню — только триггер обновлён, без исключения"),
    ("setup_lang_select_open_close_pick", '', 'await (async () => { const root = mkEl({ contains: (x) => x === "inside" }); const trigger = mkEl(); const menu = mkEl(); globalThis.__fields = { langSelect: root, langTrigger: trigger, langMenu: menu, langTriggerCode: mkEl(), langTriggerEmoji: mkEl() }; m.setupLangSelect(); let stopped = 0; trigger.listeners.click[0]({ stopPropagation: () => stopped++ }); const opened = [menu.hidden, trigger.attrs["aria-expanded"]]; docListeners.click.at(-1)({ target: "outside" }); const closedOutside = menu.hidden; trigger.listeners.click[0]({ stopPropagation: () => stopped++ }); docListeners.keydown.at(-1)({ key: "Escape" }); const closedEsc = menu.hidden; trigger.listeners.click[0]({ stopPropagation: () => stopped++ }); menu.listeners.click[0]({ target: { closest: () => ({ dataset: { lang: "de" } }) } }); await new Promise((r) => setImmediate(r)); await new Promise((r) => setImmediate(r)); const r = [stopped, ...opened, closedOutside, closedEsc, menu.hidden, m.lang, trigger.attrs["aria-expanded"]]; await m.setLang("en"); return r; })()',
     '[3,false,"true",true,true,true,"de","false"]', "выпадашка: клик открывает (aria-expanded), клик вне и Escape закрывают, выбор опции закрывает и переключает язык"),
    ("setup_lang_select_missing_elements", '', '(() => { const before = (docListeners.click || []).length; globalThis.__fields = { langSelect: mkEl() }; m.setupLangSelect(); return (docListeners.click || []).length - before; })()', '0', "negative: без триггера/меню слушатели не вешаются"),
    ("menu_click_outside_option", '', '(() => { const root = mkEl(); const trigger = mkEl(); const menu = mkEl(); globalThis.__fields = { langSelect: root, langTrigger: trigger, langMenu: menu }; m.setupLangSelect(); trigger.listeners.click[0]({ stopPropagation() {} }); menu.listeners.click[0]({ target: { closest: () => null } }); return [menu.hidden, m.lang]; })()', '[false,"en"]', "negative: клик по меню мимо опции ничего не меняет"),
    ("theme_default_from_storage", '', '[m.theme, m.lang]', '["dark","en"]', "умолчания при пустом хранилище: тёмная тема, английский"),
    ("sign_in_page_says_a_missing_answer_as_every_page_does", "",
     r"""await (async () => { const { readFileSync } = await import("node:fs");
        const script = readFileSync(process.env.JS_ROOT + "/../../rust/crates/admin/src/web/page_shell.html", "utf8").match(/<script>([^]*)<\/script>/)[1];
        const run = async (lang, form, fetch) => {
          const els = {}, el = (id) => (els[id] ??= { value: "some-words", heard: {}, addEventListener(type, f) { this.heard[type] = f; }, appendChild() {} });
          const doc = { documentElement: {}, createElement: () => ({}), querySelectorAll: () => [], getElementById: (id) => (/Form$/.test(id) && id !== form ? null : el(id)) };
          const page = {}, log = [];
          new Function("document", "localStorage", "fetch", "window", "console", script)(doc, { getItem: () => lang }, fetch, page, { error: (e) => log.push(e.message) });
          els[form].heard.submit({ preventDefault() {} });
          for (let i = 0; i < 5; i++) await new Promise((done) => setImmediate(done));
          return [els[form === "loginForm" ? "e" : "se"].textContent, page.location ?? "", log.length]; };
        const says = (text, init) => async () => new Response(text, init);
        const ways = [async () => { throw new TypeError("Failed to fetch"); }, says("<html>Bad Gateway</html>", { status: 502 }), says("", { status: 504 }), says('{"ok": tr'), says(""),
          async () => ({ ok: true, status: 200, text: async () => { throw new TypeError("network error"); } }), says('{"ok": true}'), says('{"ok": false, "error": "own words"}', { status: 400 })];
        const out = {};
        for (const lang of ["en", "ru", "de", "es", "zh", "ar"]) out[lang] = await Promise.all(["loginForm", "setupForm"].map((form) => Promise.all(ways.map((way) => run(lang, form, way)))));
        return out; })()""",
     json.dumps({lang: [[[_table(lang)["caravanSilent"], "", 1], [_table(lang)["caravanSilent"] + " (502)", "", 1], [_table(lang)["caravanSilent"] + " (504)", "", 1]]
                        + [[_table(lang)["caravanCut"], "", 1]] * 3 + [["", "/board", 0], ["own words", "", 0]]] * 2 for lang in ("en", "ru", "de", "es", "zh", "ar")}),
     "#787, В2 и В3: страница входа и страница первой учётной записи говорят «Караван не ответил» и «Ответ оборвался» на шести языках теми же словами, что и остальные; "
     "раньше там стояло «TypeError: Failed to fetch». Слова браузера уходят в его журнал. negative: вход принят — на доску, отказ говорит своё"),
]


_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 16:
        print(f"js i18n FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js i18n: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0

    def blocks(pins, sink):
        return [f"try {{ reset(); {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} "
                f"catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}"
                for pid, setup, expr, _exp, _msg in pins]

    # Pins don't depend on each other: the same set run in reverse order
    # must give the same values.
    probe = (PREAMBLE + "\n".join(blocks(PINS, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(PINS)), "rev"))
             + emit("{ out, rev }"))
    harness = ROOT / "scripts" / "_js_harness.mjs"
    path = ROOT / "scripts" / ".probe_js_i18n.tmp.mjs"
    path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS,
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(
            probe_args(node, harness, path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout); print(run.stderr)
        print(f"js i18n FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("i18n: перевод, подстановки, применение к DOM, переключатель языка:")
    for pid, _s, _e, expected, msg in PINS:
        want, have = json.loads(expected), got.get(pid, "\0missing")
        check(have == want, msg if have == want else
              f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:200]}"
              f"\n        получено  {json.dumps(have, ensure_ascii=False)[:200]}")
        if have != rev.get(pid, "\0missing"):
            _fail.append(f"пин {pid} зависит от порядка")
    print(f"порядок: {len(PINS)} пинов дают те же значения в обратном порядке" if not _fail else "")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print(f"js i18n OK: настоящий модуль в node, {len(PINS)} пинов i18n значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
