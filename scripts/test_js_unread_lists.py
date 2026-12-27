#!/usr/bin/env python3
"""Actual unread-lists.js: a list of the board whose file the caravan has not read (issue #769).

A file that did not read was drawn as an empty list: «No clients yet: a client is made on the Main board». A person who believes that makes again what
is in the file. The module says, by the controller's `unreadLists`, which file did not read and why, in the place of the list; over the list while the
caravan still holds what the file said last. Its words are the real ones of en.js.

Pinned by value: nothing is said while every file reads, nor for an answer without the part; the words alone while nothing is known; the words over the held
list; the count that is no zero; several files in the order they are asked for; no word of a cause is markup; and every language says the file and the cause.
A file that was there and is gone has words of its own, in the list's place and in a refusal: no language advises to restart the caravan, which would begin
the list anew.
How the pages place it is held by test_js_pool_board.py, test_js_topology_render.py, test_js_provider_glances.py, test_js_routers.py and test_js_consumers.py.

Run: python3 scripts/test_js_unread_lists.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r'''
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const { UnreadLists } = await import(pathToFileURL(process.env.JS_ROOT + "/unread-lists.js").href);
const { isConflict, isUnread } = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href);
const { errorWords } = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
const gone = (file, known) => ({ error: "x", key: "settingsGone", params: { file }, known });
const WORDS = await Promise.all(["en", "ru", "de", "es", "zh", "ar"].map(async (code) => (await import(pathToFileURL(`${process.env.JS_ROOT}/i18n/${code}.js`).href)).default));
const said = (file, known, why = "trailing comma at line 1 column 27") => ({ error: "x", key: "settingsUnread", params: { file, why }, known });
const lists = (unreadLists) => new UnreadLists({ unreadLists });
const plain = (html) => html.replace(/<[^>]*>/g, "");
function reset() {}
'''

UNKNOWN = ("The caravan has not read agent-proxies.json: trailing comma at line 1 column 27. What is in it is not known, and a request that needs it is refused. "
           "Repair the file, and the caravan reads it by itself, or load the settings from a file on the System page.")
HELD = ("The caravan cannot read cloud-providers.json now: EOF while parsing. What it read last is in force: requests go by it, and changes are refused. "
        "Repair the file, and the caravan reads it by itself, or load the settings from a file on the System page.")

BACK = ("Put the file back, and the caravan reads it by itself, or load the settings from a file on the System page. "
        "Do not restart the caravan without this file: it would begin with an empty list.")
GONE = "agent-proxies.json is not in its place. What was in it is not known, and a request that needs it is refused. " + BACK
GONE_HELD = "cloud-providers.json is not in its place. What the caravan read last is in force: requests go by it, and changes are refused. " + BACK
GONE_REFUSAL = "The settings file agent-proxies.json is not in its place. Nothing was changed. " + BACK
# What the words of a broken file advise, by the language: «repair the file and restart the caravan».
RESTART = {"en": "and restart the caravan", "ru": "и перезапустите Караван", "de": "und starten Sie die Karawane neu", "es": "y reinicie la caravana",
           "zh": "并重启 Caravan", "ar": "وأعد تشغيل القافلة"}

PINS = [
    ("a_file_that_is_gone_has_words_of_its_own", 'const u = lists({ clients: gone("agent-proxies.json", false), pools: gone("cloud-providers.json", true) });',
     '[u.words("clients"), u.words("pools"), u.over("clients", "<b>none yet</b>") === u.html("clients"), u.over("pools", "<b>3</b>") === u.html("pools") + "<b>3</b>"]',
     json.dumps([GONE, GONE_HELD, True, True]),
     "пропавший файл: свои слова на месте списка и над списком, который действует, а не слова испорченного файла"),
    ("a_change_refused_for_it_says_so_and_is_no_conflict", "",
     '(() => { const refused = (key) => ({ status: 409, message: "x", data: { error: "x", key, params: { file: "agent-proxies.json", why: "EOF" } } });'
     ' return [errorWords(refused("settingsGone")), ["settingsGone", "settingsUnread", "other"].map((key) => [isUnread(refused(key).data), isConflict(refused(key))])]; })()',
     json.dumps([GONE_REFUSAL, [[True, False], [True, False], [False, True]]]),
     "отказ правке при пропавшем файле сказан его словами и не принят за чужую правку; negative: другой 409 — чужая правка"),
    ("no_language_advises_to_restart_without_the_file", "",
     '(() => { const codes = ["en", "ru", "de", "es", "zh", "ar"]; const advice = ' + json.dumps(RESTART, ensure_ascii=False) + ';'
     ' return codes.map((code, at) => [WORDS[at].settingsUnread.includes(advice[code]),'
     ' ["settingsGone", "listGone", "listGoneHeld"].some((key) => WORDS[at][key].includes(advice[code]) || !WORDS[at][key].includes("{file}"))]); })()',
     json.dumps([[True, False]] * 6),
     "ни на одном из 6 языков слова пропавшего файла не советуют перезапуск и все называют файл; negative: слова испорченного файла советуют"),
    ("every_file_reads", "",
     '[null, undefined, {}, { unreadLists: undefined }, { unreadLists: { keys: said("provider-secrets.json", false) } }].map((top) => { const u = new UnreadLists(top);'
     ' return [u.isUnknown("clients"), u.count("clients", 4), u.html("clients"), u.over("clients", "<b>4</b>")]; })',
     json.dumps([[False, "4", "", "<b>4</b>"]] * 5),
     "negative: файлы читаются, раздела в ответе нет или не читается другой файл — над списком ни слова, число стоит как есть"),
    ("nothing_is_known", 'const u = lists({ clients: said("agent-proxies.json", false) });',
     '[u.isUnknown("clients"), u.count("clients", 0), plain(u.html("clients")), u.over("clients", "<b>none yet</b>") === u.html("clients"),'
     ' u.html("clients").includes(\'data-t="unread-list" data-t-id="clients"\'), u.html("clients").includes(\'role="status"\')]',
     json.dumps([True, "?", UNKNOWN, True, True, True]),
     "файл не прочёлся ни разу: назван файл и причина, «пока нет» под словами не стоит, счёт — «?», а не 0"),
    ("the_last_one_is_held", 'const u = lists({ pools: said("cloud-providers.json", true, "EOF while parsing") });',
     '[u.isUnknown("pools"), u.count("pools", 3), plain(u.html("pools")), u.over("pools", "<b>3</b>") === u.html("pools") + "<b>3</b>"]',
     json.dumps([False, "3", HELD, True]),
     "файл испортился на ходу: слова стоят над списком, который действует, и счёт его"),
    ("drawn_out_of_the_file_only_when_known", 'const u = lists({ clients: said("agent-proxies.json", false), pools: said("cloud-providers.json", true, "EOF while parsing") });',
     '["clients", "pools", "keys"].map((name) => [u.whenKnown(name, "<b>1</b>"), u.words(name)])',
     json.dumps([["", UNKNOWN], ["<b>1</b>", HELD], ["<b>1</b>", ""]]),
     "что записано в файле, не прочитанном ни разу, не рисуется вовсе; испорченный на ходу и прочитанный — рисуется; те же слова даются текстом для уведомления"),
    ("several_files_in_the_order_asked", 'const u = lists({ keys: said("provider-secrets.json", false), pools: said("cloud-providers.json", true) });',
     '[...u.html("pools", "clients", "keys").matchAll(/data-t-id="(\\w+)"/g)].map((m) => m[1])', '["pools","keys"]',
     "учётки держат два файла: каждый непрочитанный сказан своей строкой в порядке вопроса; negative: прочитанный — нет"),
    ("a_cause_is_no_markup", "", 'lists({ clients: said("agent-proxies.json", false, \'<img src=x onerror="alert(1)">\') }).html("clients").includes("<img")', "false",
     "negative: причина — текст, а не разметка"),
    ("each_language_names_the_file_and_the_cause", "", 'WORDS.map((words) => ["listUnread", "listUnreadHeld"].every((key) => words[key].includes("{file}") && words[key].includes("{why}")))',
     json.dumps([True] * 6), "на каждом из 6 языков слова называют файл и причину"),
]

if __name__ == "__main__":
    sys.exit(run("js unread lists", ".probe_js_unread_lists.tmp.mjs", PREAMBLE, PINS))
