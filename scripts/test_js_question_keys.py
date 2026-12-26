#!/usr/bin/env python3
"""The keyboard of the question window (static/js/question-keys.js, over the real dialogs.js and the window's real markup), issue #772.

What a person met: Enter held on «Start» opened the question and answered it by itself; Tab left the window for the page under it, where something could be pressed
unseen; and after nearly every question the keyboard stood at the top of the page. The page of these pins hears keys as a browser gives them (_js_dom.mjs `key`): Enter
presses the button that has the keyboard, once for every time the key repeats, and Tab goes on from stop to stop. test_js_engine_rows_chrome.py does the same with the
keys of a real browser.

    python3 scripts/test_js_question_keys.py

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
/** The window as the pages have it, and a page around it: a switch, a field, a menu, one more control after them. */
const QUESTION = readFileSync(process.env.JS_ROOT + "/../routing.html", "utf8").match(/<div id="confirmOverlay"[^]*?\n  <\/div>/)[0];
const PAGE = '<button data-t="toggle" data-t-id="c1:power">Start</button><input data-t="find"><div class="ui-menu"><button data-ui-menu-toggle data-t="menu" data-t-id="c1">more</button>'
  + '<div class="ui-menu-list" hidden><button class="ui-menu-item" data-t="delete" data-t-id="c1">Delete</button></div></div><button data-t="last">Last</button>' + QUESTION;
const doc = globalThis.document = new Page(PAGE);
globalThis.requestAnimationFrame = (fn) => { fn(); return 0; };
const { ui } = await j("state.js");
const D = await j("dialogs.js"), { UiMenus } = await j("ui-menus.js");
new UiMenus(doc).bind();

/** A person at the page: what they press, and where the keyboard is. */
const on = (hook) => doc.hit(`[data-t="${hook}"]`);
const at = () => { const el = doc.activeElement; return el === doc.body ? "nowhere" : el.id || el.dataset.t; };
const open = () => !doc.getElementById("confirmOverlay").hidden;
const hold = (key, times = 8) => { doc.key(key); for (let i = 0; i < times; i++) doc.key(key, { repeat: true }); };
const walk = (times, how) => Array.from({ length: times }, () => { doc.key("Tab", how); return at(); });
const settle = () => new Promise((done) => setImmediate(done));
/** The control `hook` asks `question()` when it is pressed: how many times it was asked, and what was answered. */
const asks = (hook, question, seen = { asked: 0, answers: [] }) => { on(hook).onclick = () => { seen.asked++; question().then((answer) => seen.answers.push(answer)); }; return seen; };
const start = () => D.appConfirm("Start?", { danger: false }), stop = () => D.appConfirm("Stop?");
const reset = () => {
  D.settleAppConfirm(false);
  doc.body.innerHTML = PAGE; doc.holds = null; doc.brought = []; for (const text of ["confirmText", "confirmPath"]) doc.getElementById(text).scrollHeight = 0;
  // As each page wires the window.
  doc.getElementById("confirmCancel").onclick = () => D.settleAppConfirm(false);
  doc.getElementById("confirmDelete").onclick = () => ui.pendingConfirm?.();
};
// The page's own Escape, heard after the window's: how many times it came to the page with no question open.
let escapes = 0;
doc.addEventListener("keydown", (event) => { if (event.key !== "Escape") return; if (open()) D.settleAppConfirm(false); else escapes++; });
"""


def said(value):
    return json.dumps(value, ensure_ascii=False)


PINS = [
    # ── a key held down
    ("held_enter_answers_nothing", "", """await (async () => { const out = []; for (const question of [start, stop]) { reset(); const seen = asks("toggle", question); on("toggle").focus(); hold("Enter"); await settle(); out.push([open(), at(), { ...seen, answers: [...seen.answers] }]);
        hold("Enter"); await settle(); out.push([open(), at(), seen]); } return out; })()""",
     said([[True, "confirmDelete", {"asked": 1, "answers": []}], [False, "toggle", {"asked": 1, "answers": [True]}], [True, "confirmCancel", {"asked": 1, "answers": []}], [False, "toggle", {"asked": 1, "answers": [False]}]]),
     "Enter держат на «Старт» и на «Стоп»: вопрос открылся один раз и ждёт ответа. Ответили, а клавишу ещё держат: вопрос не открывается снова, клавиатура на своей кнопке"),

    ("held_enter_sends_no_prompt", "", """await (async () => { const seen = asks("toggle", () => D.appPrompt("Name", { value: "old" })); on("toggle").focus(); hold("Enter"); await settle(); const out = [open(), at(), [...seen.answers]]; doc.key("Enter"); await settle(); return [...out, seen.answers]; })()""",
     said([True, "confirmInput", [], ["old"]]), "То же у вопроса с полем: удержанный Enter не отправляет то, что в поле стояло"),

    ("held_key_of_the_window_repeats", "", """(() => { D.appPrompt("Name", { value: "a long name" }); const goes = (key, repeat) => !doc.told("keydown", { target: doc.activeElement, key, code: key, repeat }).prevented; return [goes("Backspace", false), goes("Backspace", true), goes("ArrowLeft", false), goes("ArrowLeft", true)]; })()""",
     said([True, True, True, True]), "negative: клавиша, нажатая уже в окне, повторяется как обычно: стереть слово удержанным Backspace можно"),

    ("another_key_does_not_free_the_held_one", "", """await (async () => { const seen = asks("toggle", start); on("toggle").focus(); doc.key("Enter"); doc.key("Shift"); doc.key("Enter", { repeat: true }); await settle(); return [open(), structuredClone(seen)]; })()""",
     said([True, {"asked": 1, "answers": []}]), "Enter держат и нажали Shift: удержанный Enter по-прежнему ничего не отвечает"),

    ("held_escape_shuts_only_the_question", "", """(() => { escapes = 0; D.appConfirm("Sure?"); hold("Escape"); const held = [open(), escapes]; doc.key("Escape"); return [...held, escapes]; })()""",
     said([False, 0, 1]), "Esc держат: закрылся вопрос, а то, что стоит под ним, — нет. Новое нажатие Esc страница слышит"),

    ("held_enter_of_the_page_is_the_pages", "", """(() => { let pressed = 0; on("last").onclick = () => { pressed++; }; on("last").focus(); hold("Enter", 3); return pressed; })()""",
     said(4), "negative: кнопка, которая ни о чём не спрашивает, живёт как жила"),

    ("held_key_as_a_late_question_opens", "", """await (async () => { on("find").focus(); doc.key("Enter"); const seen = []; start().then((answer) => seen.push(answer)); for (let i = 0; i < 4; i++) doc.key("Enter", { repeat: true }); await settle(); return [open(), [...seen], at()]; })()""",
     said([True, [], "confirmDelete"]), "Вопрос открылся сам, под удержанной клавишей: она на него не отвечает"),

    # ── Tab
    ("tab_goes_round_in_the_window", "", """(() => { const out = []; on("toggle").focus(); D.appConfirm("Sure?"); out.push(at(), walk(3), walk(3, { shiftKey: true })); D.settleAppConfirm(false); D.appConfirm("Read", { danger: false, notice: true }); out.push(walk(2)); D.settleAppConfirm(true);
        D.appConfirmTyped("Sure?", "box"); out.push(walk(3)); doc.type("#confirmInput", "box"); out.push(walk(3)); return out; })()""",
     said(["confirmCancel", ["confirmDelete", "confirmCancel", "confirmDelete"], ["confirmCancel", "confirmDelete", "confirmCancel"], ["confirmDelete", "confirmDelete"], ["confirmCancel", "confirmInput", "confirmCancel"], ["confirmCancel", "confirmDelete", "confirmInput"]]),
     "Tab и Shift+Tab ходят по кнопкам окна по кругу и на страницу под ним не выходят. Выключенная и спрятанная кнопка — не остановка"),

    ("tab_goes_through_what_the_question_asks", "", """(() => { const out = []; D.appConfirmFields("Q", { fields: [{ key: "dir", label: "Folder" }, { key: "budget", label: "Limit", kind: "number" }] }); out.push(walk(4)); D.settleAppConfirm(false);
        D.appConfirmChecks("Q", { choices: [{ value: "a", label: "A" }, { value: "b", label: "B" }] }); out.push(walk(4)); D.settleAppConfirm(false); D.appPrompt("Name", { placeholder: "hotel" }); doc.key("Tab"); out.push(at(), on("confirm-input").value, walk(3)); return out; })()""",
     said([["confirm-field", "confirmCancel", "confirmDelete", "confirm-field"], ["confirmDelete", "confirm-check", "confirm-check", "confirmCancel"], "confirmInput", "hotel", ["confirmCancel", "confirmDelete", "confirmInput"]]),
     "Поля и галочки вопроса — такие же остановки. Tab, который берёт подсказку поля, остаётся в поле, следующий идёт дальше"),

    ("tab_stops_at_a_long_text", "", """(() => { doc.getElementById("confirmText").scrollHeight = 900; D.appConfirm("Long"); return [walk(4), walk(2, { shiftKey: true })]; })()""",
     said([["confirmDelete", "confirmText", "confirmCancel", "confirmDelete"], ["confirmCancel", "confirmText"]]), "Текст длиннее своего места: Tab заходит и на него, чтобы прокрутить его стрелками"),

    ("tab_of_the_page_is_the_pages", "", """(() => { on("menu").focus(); return walk(2); })()""", said(["last", "toggle"]), "negative: вопроса нет — Tab идёт по странице"),

    # Seven openers write the window's fields themselves (a backup, an account, a group of cables): the window is theirs too, and it has not taken the keyboard.
    ("tab_comes_into_a_window_opened_by_hand", "", """(() => { const by_hand = () => { doc.getElementById("confirmOverlay").hidden = false; }, out = []; on("last").focus(); by_hand(); out.push(at(), walk(2)); D.settleAppConfirm(false); out.push(at()); by_hand(); out.push(walk(1, { shiftKey: true })); D.settleAppConfirm(false); return [...out, at()]; })()""",
     said(["last", ["confirmCancel", "confirmDelete"], "last", ["confirmDelete"], "last"]), "Окно открыли в обход общего пути: Tab заводит клавиатуру в него, а ответ возвращает её на место"),

    # ── the keyboard after the answer
    ("the_keyboard_goes_back", "", """await (async () => { const out = []; for (const [hook, question] of [["toggle", stop], ["last", () => D.appPrompt("Name")], ["find", () => D.appConfirmChecks("Q", { choices: [] })]]) { on(hook).focus(); const el = on(hook), { focus } = el, how = []; el.focus = (said) => { how.push(said); focus.call(el); }; question(); out.push(at()); doc.key("Escape"); out.push([at(), ...how]); } return out; })()""",
     said(["confirmCancel", ["toggle", {"preventScroll": True}], "confirmInput", ["last", {"preventScroll": True}], "confirmCancel", ["find", {"preventScroll": True}]]), "Любой вопрос возвращает клавиатуру туда, где она была, и страницу не листает: кнопку называть не надо"),

    ("the_caret_stays_in_its_field", "", """(() => { doc.type('[data-t="find"]', "strata"); on("find").setSelectionRange(2, 4); D.appConfirm("Sure?"); D.settleAppConfirm(true); return [at(), on("find").value, on("find").selectionStart, on("find").selectionEnd]; })()""",
     said(["find", "strata", 2, 4]), "Человек печатал в поиске, а вопрос открылся сам: поле получает клавиатуру обратно с тем же выделением"),

    ("the_keyboard_finds_the_button_drawn_anew", "", """(() => { const out = []; for (const [into, tag] of [['<button data-t="toggle" data-t-id="c2:power">x</button><button data-t="toggle" data-t-id="c1:power">Stop</button>', "c1:power"], ['<button data-t="toggle" data-t-id="c2:power">x</button>', ""]]) { reset(); on("toggle").focus();
        D.appConfirm("Sure?"); on("toggle").outerHTML = into; D.settleAppConfirm(true); out.push([at(), doc.activeElement.dataset.tId ?? "", tag]); } return out; })()""",
     said([["toggle", "c1:power", "c1:power"], ["nowhere", "", ""]]), "Страницу под вопросом нарисовали заново: клавиатура на той же кнопке той же строки. Такой строки больше нет — на чужую она не встаёт"),

    ("the_keyboard_goes_to_the_button_of_the_menu", "", """(() => { const out = []; for (const over of [false, true]) { reset(); if (over) doc.hit(".ui-menu-list").setAttribute("popover", "manual"); asks("delete", stop); on("menu").focus(); doc.key("Enter"); on("delete").focus(); doc.key("Enter"); out.push([doc.hit(".ui-menu-list").hidden, open()]);
        doc.getElementById("confirmCancel").focus(); doc.key("Enter"); out.push([open(), at()]); } return out; })()""",
     said([[True, True], [False, "menu"], [True, True], [False, "menu"]]), "Вопрос задал пункт меню «⋯», а меню закрылось: клавиатура на кнопке этого меню, как после Esc"),

    ("a_question_over_a_question", "", """(() => { on("toggle").focus(); D.appConfirm("One?"); D.appConfirm("Two?"); D.settleAppConfirm(true); return at(); })()""", said("toggle"),
     "Второй вопрос открылся поверх первого: клавиатура возвращается туда, откуда её взял первый"),

    ("one_question_after_another", "", """await (async () => { const seen = asks("toggle", async () => (await stop()) && D.appPrompt("Name", { value: "x" })); on("toggle").focus(); doc.key("Enter"); on("confirm-accept").focus(); hold("Enter"); await settle(); const out = [open(), at(), [...seen.answers]]; doc.key("Enter"); await settle(); return [...out, seen, at()]; })()""",
     said([True, "confirmInput", [], {"asked": 1, "answers": ["x"]}, "toggle"]), "Ответ открыл следующий вопрос, а Enter ещё держат: следующий вопрос ждёт. После него клавиатура на кнопке, с которой всё началось"),

    ("nothing_had_the_keyboard", "", """(() => { D.appConfirm("Sure?"); D.settleAppConfirm(true); on("last").focus(); D.appConfirm("Sure?"); on("last").remove(); D.settleAppConfirm(true); return at(); })()""", said("nowhere"),
     "negative: клавиатуры ни у кого не было или её кнопки больше нет — окно не отдаёт её никому"),
]


if __name__ == "__main__":
    sys.exit(run("test_js_question_keys", ".probe_question_keys.tmp.mjs", PREAMBLE, PINS))
