#!/usr/bin/env python3
"""The window that gives words away and stays (static/js/copy-out.js, over the real dialogs.js and the window's real markup), issue #786.

A client's key is shown once. A window of buttons that close it would take the key away with the first press, and the second thing to copy with it: here every button copies and the
window stays, says what is in the clipboard now, and goes by "Done" or Escape alone. The page of these pins hears presses and keys as a browser gives them (_js_dom.mjs).

    python3 scripts/test_js_copy_out.py

A script of procedures, not of objects: the pins are a table in _js_pins.py's form, and nothing here keeps a state.
"""

import json
import sys

from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { Page } from "./_js_dom.mjs";
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
/** The window as the board has it, and the button that opens it. */
const PAGE = '<button data-t="new-key">New key</button>' + readFileSync(process.env.JS_ROOT + "/../index.html", "utf8").match(/<div id="confirmOverlay"[^]*?\n  <\/div>/)[0];
const doc = globalThis.document = new Page(PAGE);
globalThis.requestAnimationFrame = (fn) => { fn(); return 0; };
const { ui } = await j("state.js"), en = (await j("i18n/en.js")).default, D = await j("dialogs.js");

const $ = (id) => doc.getElementById(id), hook = (name) => doc.querySelector(`[data-t="${name}"]`);
const at = () => { const el = doc.activeElement; return el === doc.body ? "nowhere" : el.dataset.t; };
const open = () => !$("confirmOverlay").hidden;
const settle = () => new Promise((done) => setImmediate(done));
/** What a person sees: the buttons in their order, what is said of the last copy, the line under the buttons, and the words left to be taken by hand. */
const buttons = () => $("confirmOverlay").querySelectorAll("button").filter((el) => !el.hidden).map((el) => el.textContent);
const said = () => [hook("confirm-said")?.textContent ?? null, hook("confirm-note")?.textContent ?? null, $("confirmPath").textContent];
const press = async (name) => { doc.press(`[data-t="${name}"]`); await settle(); };
/** The clipboard: what went into it, and how it answers. */
let taken = [], answer = async () => true;
const copy = async (text) => { taken.push(text); return answer(text); };
const TWO = [{ label: "Copy the key", text: "KEY", said: "Key copied" }, { label: "Copy the setting", text: "SETTING", said: "Setting copied" }];
const shows = (over = {}) => { const seen = []; D.appCopies("Give it these", { title: "Hermes", cancelLabel: "Done", copies: TWO, copy, note: "Where it goes", ...over }).then((said) => seen.push(said)); return seen; };
const reset = () => {
  D.settleAppConfirm(false);
  doc.body.innerHTML = PAGE; doc.holds = null; taken = []; answer = async () => true;
  for (const text of ["confirmText", "confirmPath"]) $(text).scrollHeight = 0;
  // As the board wires the window (main.js).
  $("confirmCancel").addEventListener("click", () => D.settleAppConfirm(false));
  $("confirmDelete").addEventListener("click", () => ui.pendingConfirm?.());
  $("confirmOverlay").addEventListener("click", (event) => { if (event.target.id === "confirmOverlay") D.settleAppConfirm(false); });
};
doc.addEventListener("keydown", (event) => { if (event.key === "Escape" && open()) D.settleAppConfirm(false); });
"""


def said(value):
    return json.dumps(value, ensure_ascii=False)


PINS = [
    ("a_button_for_each", "", """(() => { hook("new-key").focus(); shows(); const window = $("confirmOverlay").querySelector(".modal"); return [open(), buttons(), at(), said(), window.dataset.tone, $("confirmTitle").textContent, $("confirmText").textContent]; })()""",
     said([True, ["Done", "Copy the setting", "Copy the key"], "confirm-accept", ["", "Where it goes", ""], "ask", "Hermes", "Give it these"]),
     "Кнопка на каждое, главная последней и с клавиатурой на ней. Место для слов о скопированном есть сразу, пустое: кнопки не сдвинутся под вторым щелчком"),

    ("a_copy_leaves_the_window", "", """await (async () => { const seen = shows(); await press("confirm-accept"); const key = [open(), [...taken], said()[0]]; await press("confirm-copy"); const both = [open(), [...taken], said()[0], [...seen]];
        doc.press("#confirmCancel"); await settle(); return [key, both, open(), seen.length]; })()""",
     said([[True, ["KEY"], "Key copied"], [True, ["KEY", "SETTING"], "Setting copied", []], False, 1]),
     "Скопировали ключ, потом настройку: окно стоит и говорит, что сейчас в буфере. Закрывает его «Готово»"),

    ("escape_shuts_it_and_a_press_beside_does_not", "", """await (async () => { const seen = shows(); doc.press("#confirmOverlay"); await settle(); const beside = [open(), seen.length]; doc.key("Escape"); await settle(); return [beside, open(), seen.length]; })()""",
     said([[True, 0], False, 1]), "Щелчок мимо окна его не закрывает: ключ показан один раз. Esc закрывает"),

    ("an_ordinary_question_is_shut_beside", "", """await (async () => { shows(); D.settleAppConfirm(false); D.appConfirm("Sure?"); doc.press("#confirmOverlay"); const after = open(); shows(); D.appConfirm("Sure?"); const over = open(); doc.press("#confirmOverlay"); return [after, over, open()]; })()""",
     said([False, True, False]), "negative: обычный вопрос после него, и вопрос поверх него, закрывает щелчок мимо, как прежде"),

    ("nothing_of_it_is_left", "", """await (async () => { const none = () => [buttons(), ...said()]; shows(); await press("confirm-copy"); D.settleAppConfirm(false); D.appConfirm("Sure?", { confirmLabel: "Yes" }); const after = none(); D.settleAppConfirm(false); answer = async () => false; shows(); await press("confirm-copy"); D.appConfirm("Sure?", { confirmLabel: "Yes" }); return [after, none()]; })()""",
     said([[["Cancel", "Yes"], None, None, ""], [["Cancel", "Yes"], None, None, ""]]), "Следующему вопросу ничего от него не остаётся: ни кнопки, ни строк, ни слов — закрыли его или спросили поверх"),

    ("its_own_words_go_with_it", "", """(() => { const words = () => $("confirmText").textContent; shows(); const shown = words(); D.settleAppConfirm(false); const shut = [words(), open()]; shows(); D.appConfirm("Sure?"); return [shown, shut, words()]; })()""",
     said(["Give it these", ["", False], "Sure?"]), "Закрыли окно — его слова уходят вместе с ним. Вопрос поверх окна стоит со своими словами"),

    ("words_not_copied_stand_in_the_window", "", """await (async () => { shows(); answer = async () => false; await press("confirm-copy"); const refused = [open(), said()[0] === en.sysCopyFailed, said()[2], hook("confirm-said").dataset.tone]; answer = async () => true; await press("confirm-accept"); return [refused, said()[0], said()[2], hook("confirm-said").dataset.tone ?? ""]; })()""",
     said([[True, True, "SETTING", "refused"], "Key copied", "", ""]), "Браузер не скопировал: слова стоят в окне, и сказано взять их руками. Следующая удачная копия их убирает"),

    ("the_keyboard_stays", "", """await (async () => { shows(); hook("confirm-copy").focus(); answer = async () => { doc.holds = null; return true; }; doc.key("Enter"); await settle(); const back = [at(), said()[0]]; answer = async () => { $("confirmCancel").focus(); return true; }; doc.key("Enter"); await settle(); return [back, at()]; })()""",
     said([["confirm-copy", "Setting copied"], "confirm-cancel"]),
     "На странице без HTTPS копия идёт через своё поле, и оно забирает клавиатуру: она возвращается на нажатую кнопку. Человек сам ушёл дальше — его не возвращают"),

    ("tab_and_enter_at_three_buttons", "", """await (async () => { const seen = shows(), walk = (n, how) => Array.from({ length: n }, () => { doc.key("Tab", how); return at(); }); const enter = async () => { doc.key("Enter"); await settle(); return [open(), taken.join(" ")]; };
        return [walk(3), await enter(), walk(1, { shiftKey: true }), await enter(), walk(1, { shiftKey: true }), await enter(), seen.length]; })()""",
     said([["confirm-cancel", "confirm-copy", "confirm-accept"], [True, "KEY"], ["confirm-copy"], [True, "KEY SETTING"], ["confirm-cancel"], [False, "KEY SETTING"], 1]),
     "Tab обходит три кнопки по кругу. Enter на двух копирует, на «Готово» закрывает окно"),

    ("a_late_answer_is_for_nobody", "", """await (async () => { let done; answer = () => new Promise((answers) => { done = answers; }); shows(); doc.press('[data-t="confirm-accept"]'); D.settleAppConfirm(false); D.appConfirm("Sure?", { detail: "/a/path" }); done(false); await settle(); return [said(), $("confirmPath").textContent]; })()""",
     said([[None, None, "/a/path"], "/a/path"]), "Ответ буфера пришёл, когда окна уже нет: в чужой вопрос он ничего не пишет"),

    ("one_thing_to_copy", "", """await (async () => { shows({ copies: [TWO[0]], note: "" }); const drawn = [buttons(), said()]; await press("confirm-accept"); return [...drawn, open(), said()[0]]; })()""",
     said([["Done", "Copy the key"], ["", None, ""], True, "Key copied"]), "Копировать одно: второй кнопки и строки под кнопками нет, а окно стоит так же"),
]


if __name__ == "__main__":
    sys.exit(run("test_js_copy_out", ".probe_js_copy_out.tmp.mjs", PREAMBLE, PINS))
