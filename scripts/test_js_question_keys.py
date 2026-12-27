#!/usr/bin/env python3
"""The keyboard of the question window (static/js/question-keys.js, over the real dialogs.js and the window's real markup), issue #772.

What a person met: Enter held on «Start» opened the question and answered it by itself; Tab left the window for the page under it, where something could be pressed
unseen; and after nearly every question the keyboard stood at the top of the page. The page of these pins hears keys as a browser gives them (_js_dom.mjs `key`): Enter
presses the button that has the keyboard, once for every time the key repeats, and Tab goes on from stop to stop. test_js_engine_rows_chrome.py does the same with the
keys of a real browser.

And the keyboard of every other window of a page (#787): Enter held on a button opened its window, pressed the ✕ there and opened it again, as long as it was held; Tab left
the window of /hf for the page under it. test_js_hf_page_chrome.py does the second in a real browser.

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
const D = await j("dialogs.js"), { UiMenus } = await j("ui-menus.js"), { AliasWindow } = await j("alias-window.js"), { HfDialog } = await j("hf-dialog.js");
new UiMenus(doc).bind();

/** A person at the page: what they press, and where the keyboard is. */
const on = (hook) => doc.hit(`[data-t="${hook}"]`);
const at = () => { const el = doc.activeElement; return el === doc.body ? "nowhere" : el.id || el.dataset.t; };
const open = () => !doc.getElementById("confirmOverlay").hidden;
const hold = (key, times = 8) => { doc.key(key); for (let i = 0; i < times; i++) doc.key(key, { repeat: true }); };
const walk = (times, how) => Array.from({ length: times }, () => { doc.key("Tab", how); return at(); });
/** Backspace held down in the field that has the keyboard: the letter before the caret goes with every press the page lets through. */
const erase = (times) => { for (let i = 0; i < times; i++) { const el = doc.activeElement; if (doc.told("keydown", { target: el, key: "Backspace", code: "Backspace", repeat: i > 0 }).prevented) continue; el.value = el.value.slice(0, -1); doc.fire("input", { target: el }); } };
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

    ("held_enter_before_the_window_has_the_keyboard", "", """await (async () => { const real = globalThis.requestAnimationFrame, frames = [], out = []; globalThis.requestAnimationFrame = (fn) => frames.push(fn);
        try { for (const question of [start, stop]) { reset(); const seen = asks("toggle", question); on("toggle").focus(); hold("Enter", 3); const early = [open(), at(), seen.asked]; frames.splice(0).forEach((fn) => fn());
            for (let i = 0; i < 3; i++) doc.key("Enter", { repeat: true }); await settle(); out.push([...early, at(), structuredClone(seen)]); } return out; } finally { globalThis.requestAnimationFrame = real; } })()""",
     said([[True, "toggle", 1, "confirmDelete", {"asked": 1, "answers": []}], [True, "toggle", 1, "confirmCancel", {"asked": 1, "answers": []}]]),
     "Окно берёт клавиатуру со следующим кадром, а удержанный Enter приходит раньше, ещё на кнопку, которая спросила: второго вопроса нет, и на первый он не отвечает"),

    ("held_enter_sends_no_prompt", "", """await (async () => { const seen = asks("toggle", () => D.appPrompt("Name", { value: "old" })); on("toggle").focus(); hold("Enter"); await settle(); const out = [open(), at(), [...seen.answers]]; doc.key("Enter"); await settle(); return [...out, seen.answers]; })()""",
     said([True, "confirmInput", [], ["old"]]), "То же у вопроса с полем: удержанный Enter не отправляет то, что в поле стояло"),

    ("held_key_of_the_window_repeats", "", """(() => { D.appPrompt("Name", { value: "a long name" }); const goes = (key, repeat) => !doc.told("keydown", { target: doc.activeElement, key, code: key, repeat }).prevented; return [goes("Backspace", false), goes("Backspace", true), goes("ArrowLeft", false), goes("ArrowLeft", true)]; })()""",
     said([True, True, True, True]), "negative: клавиша, нажатая уже в окне, повторяется как обычно: стереть слово удержанным Backspace можно"),

    ("another_key_does_not_free_the_held_one", "", """await (async () => { const seen = asks("toggle", start); on("toggle").focus(); doc.key("Enter"); doc.key("Shift"); doc.key("Enter", { repeat: true }); await settle(); return [open(), structuredClone(seen)]; })()""",
     said([True, {"asked": 1, "answers": []}]), "Enter держат и нажали Shift: удержанный Enter по-прежнему ничего не отвечает"),

    ("a_held_enter_answers_one_field_not_the_next", "", """await (async () => { const seen = asks("toggle", async () => [await D.appPrompt("One", { value: "1" }), await D.appPrompt("Two", { value: "2" })]); on("toggle").focus(); doc.key("Enter"); await settle();
        doc.key("Enter"); await settle(); const out = [open(), at(), doc.activeElement.value]; doc.key("Shift"); for (let i = 0; i < 3; i++) { doc.key("Enter", { repeat: true }); await settle(); } out.push(open(), [...seen.answers]); doc.key("Enter"); await settle(); return [...out, seen.answers]; })()""",
     said([True, "confirmInput", "2", True, [], [["1", "2"]]]), "Два вопроса подряд с одним и тем же полем: Enter, который держат с ответа на первый, второй не отправляет, и Shift его не отпускает; новое нажатие отправляет"),

    ("held_escape_shuts_only_the_question", "", """(() => { escapes = 0; D.appConfirm("Sure?"); hold("Escape"); const held = [open(), escapes]; doc.key("Escape"); return [...held, escapes]; })()""",
     said([False, 0, 1]), "Esc держат: закрылся вопрос, а то, что стоит под ним, — нет. Новое нажатие Esc страница слышит"),

    ("held_enter_of_the_page_is_the_pages", "", """(() => { let pressed = 0; on("last").onclick = () => { pressed++; }; on("last").focus(); hold("Enter", 3); return pressed; })()""",
     said(4), "negative: кнопка, которая ни о чём не спрашивает, живёт как жила"),

    ("held_key_as_a_late_question_opens", "", """await (async () => { on("find").focus(); doc.key("Enter"); const seen = []; start().then((answer) => seen.push(answer)); for (let i = 0; i < 4; i++) doc.key("Enter", { repeat: true }); await settle(); return [open(), [...seen], at()]; })()""",
     said([True, [], "confirmDelete"]), "Вопрос открылся сам, под удержанной клавишей: она на него не отвечает"),

    ("held_tab_walks_on", "", """(() => { on("toggle").focus(); hold("Tab", 2); const page = at(); D.appConfirm("Sure?"); hold("Tab", 2); return [page, at()]; })()""",
     said(["last", "confirmDelete"]), "negative: удержанный Tab идёт дальше с остановки на остановку — по странице и в окне: он не остаётся там, где его нажали"),

    ("held_enter_of_two_buttons_without_a_hook", "", """(() => { let pressed = 0; const [one, two] = ["one", "two"].map((id) => { const el = doc.createElement("button"); el.setAttribute("id", id); doc.body.appendChild(el); return el; });
        one.onclick = () => two.focus(); two.onclick = () => { pressed++; }; one.focus(); hold("Enter", 3); const held = [at(), pressed]; hold("Enter", 1); return [...held, pressed]; })()""",
     said(["two", 0, 2]), "Две кнопки без имени — не одна и та же: клавиатура перешла с одной на другую, и удержанный Enter вторую не нажимает; свою она слышит"),

    # ── a window of its own, `<dialog>` (alias-window.js and every other one): the browser gives the keyboard to its first control, the ✕
    ("held_enter_opens_a_window_once_and_shuts_it_once", "", """(() => { const win = new AliasWindow(doc), out = []; let opened = 0, pressed = 0;
        const show = () => { opened++; win.open({ title: "Name", body: '<input data-t="name">', foot: '<button data-t="save">Save</button>', hook: "win", closeHook: "win-close", click: (el) => { if (el.dataset.t === "save") pressed++; } }); };
        on("toggle").onclick = show; on("toggle").focus(); hold("Enter"); out.push([win.isOpen, opened, at()]); hold("Enter"); out.push([win.isOpen, opened, at()]); hold("Enter", 1); out.push([win.isOpen, opened, at()]);
        on("save").focus(); hold("Enter", 2); out.push([win.isOpen, pressed]); win.close(); out.push(at()); return out; })()""",
     said([[True, 1, "win-close"], [False, 1, "toggle"], [True, 2, "win-close"], [True, 3], "toggle"]),
     "Б11 (#787): Enter держат на кнопке — её окно открылось один раз и стоит, хотя клавиатура в нём на «×»; Enter держат на «×» — окно закрылось и не открывается снова. Новое нажатие открывает его опять; "
     "negative: кнопка внутри окна, которая окна не закрывает, повторяется, как на странице"),

    # The windows of /engines draw their body anew on every letter («Install an engine», «+ Engine ID»): the field the key went down on is off the page by the next press.
    ("a_held_key_writes_on_in_a_field_drawn_anew", "", """(() => { const win = new AliasWindow(doc), out = []; for (const hook of ["link", ""]) { let link = "a long link";
        const field = () => win.dialog.querySelector("input"), body = () => `<input ${hook && `data-t="${hook}"`} value="${link}">`;
        win.open({ title: "Install", body: body(), hook: "win", closeHook: "win-close", input: (el) => { link = el.value; win.paint({ body: body() }); field().focus(); } });
        field().focus(); const first = field(); erase(5); out.push([link, doc.activeElement === field(), first.isConnected]); erase(20); out.push(link); win.close(); } return out; })()""",
     said([["a long", True, False], ""] * 2),
     "Окно рисует своё тело заново на каждую букву: удержанный Backspace стирает поле до конца, хотя поля, на котором он пошёл вниз, на странице уже нет. Поле с именем и без него"),

    ("a_held_enter_presses_nothing_in_a_window_whose_opener_is_gone", "", """(() => { const win = new AliasWindow(doc); let pressed = 0;
        on("toggle").onclick = () => { win.open({ title: "Install", body: '<button data-t="toggle" data-t-id="c1:power">Go</button>', hook: "win", closeHook: "win-close", click: () => { pressed++; } }); doc.querySelector('[data-t="toggle"]').remove(); win.find('[data-t="toggle"]').focus(); };
        on("toggle").focus(); hold("Enter"); const held = [win.isOpen, at(), pressed]; hold("Enter", 0); win.close(); return [...held, pressed]; })()""",
     said([True, "toggle", 0, 1]),
     "negative: кнопка открыла окно и ушла со страницы, а в окне стоит кнопка с тем же именем: удержанный Enter её не нажимает, новое нажатие нажимает"),

    ("a_held_key_of_one_window_is_no_press_of_the_next", "", """(() => { const win = new AliasWindow(doc), out = []; let sent = 0;
        const next = () => win.open({ title: "Two", body: '<button data-t="send">Send</button>', hook: "win-two", closeHook: "win-two-close", click: (el) => { if (el.dataset.t === "send") sent++; } });
        win.open({ title: "One", body: '<button data-t="next">Next</button>', hook: "win-one", closeHook: "win-one-close", click: (el) => { if (el.dataset.t === "next") next(); } }); on("next").focus(); doc.key("Enter"); on("send").focus();
        doc.key("Enter", { repeat: true }); out.push(at(), sent); doc.key("Enter"); out.push(sent); return out; })()""",
     said(["send", 0, 1]), "Окно сменило другое под удержанной клавишей: в новом она ничего не нажимает, новое нажатие — нажимает"),

    ("a_held_escape_shuts_one_window", "", """(() => { const win = new AliasWindow(doc); escapes = 0; on("toggle").focus(); win.open({ title: "Name", body: "", hook: "win", closeHook: "win-close" }); hold("Escape"); const held = [win.isOpen, at(), escapes]; doc.key("Escape"); return [...held, escapes]; })()""",
     said([False, "toggle", 1, 2]), "Esc держат: закрылось окно, а страница под ним удержанную клавишу не слышит; новое нажатие слышит"),

    # The window of /system that frees the disk goes on to its question and back in one `<dialog>`, and gives the keyboard to a button of each step.
    ("a_held_enter_goes_through_no_steps_of_a_window", "", """(() => { const win = new AliasWindow(doc), steps = []; const LIST = '<button data-t="free">Free</button>', SURE = '<button data-t="back">Back</button>';
        const go = (el) => { if (!["free", "back"].includes(el.dataset.t)) return; steps.push(el.dataset.t); win.paint({ body: el.dataset.t === "free" ? SURE : LIST }); on(el.dataset.t === "free" ? "back" : "free").focus(); };
        win.open({ title: "Free", body: LIST, hook: "win", closeHook: "win-close", click: go }); on("free").focus(); hold("Enter"); const once = [[...steps], at()]; hold("Enter"); return [once, steps, at()]; })()""",
     said([[["free"], "back"], ["free", "back"], "free"]), "Окно с шагами: удержанный Enter делает один шаг, а не ходит по кругу между списком и вопросом"),

    ("a_held_enter_stays_with_a_button_drawn_anew", "", """(() => { let pressed = 0; const more = () => { pressed++; on("more").outerHTML = '<button data-t="more" data-t-id="c1">+</button>'; on("more").onclick = more; on("more").focus(); };
        on("last").outerHTML = '<button data-t="more" data-t-id="c1">+</button>'; on("more").onclick = more; on("more").focus(); hold("Enter", 3); const same = pressed;
        on("more").onclick = () => { pressed++; on("more").outerHTML = '<button data-t="more" data-t-id="c2">+</button>'; on("more").onclick = more; on("more").focus(); }; hold("Enter", 3); return [same, pressed]; })()""",
     said([4, 5]), "negative: кнопку нарисовали заново на том же месте — для удержанного Enter она та же; встала кнопка другой строки — её он не нажимает"),

    ("a_key_held_since_before_the_page", "", """(() => { let pressed = 0; on("last").onclick = () => { pressed++; }; on("last").focus(); doc.key("F9", { repeat: true }); doc.key("NumpadEnter"); return [doc.told("keydown", { target: on("last"), key: "x", code: "KeyX", repeat: true }).prevented, pressed]; })()""",
     said([True, 0]), "Клавишу держат с прошлой страницы: эта не слышала, как её нажали, и удержанная ничего на ней не нажимает"),

    # ── the window /hf writes itself (hf-dialog.js)
    ("the_window_of_hf_keeps_tab_and_the_held_key", "", """await (async () => { const H = new HfDialog(doc), out = [], seen = []; const ask = (danger, long = false) => { H.confirm("Go?", "body", "Go", danger).then((answer) => seen.push(answer)); if (!long) doc.hit(".hf-confirm-body").scrollHeight = 0; };
        const shut = () => !doc.querySelector(".hf-confirm-overlay");
        for (const danger of [false, true]) { on("toggle").onclick = () => ask(danger); on("toggle").focus(); hold("Enter"); await settle(); out.push([at(), [...seen]]); out.push(walk(3), walk(2, { shiftKey: true })); doc.key("Escape"); await settle(); out.push([shut(), at(), [...seen]]); }
        ask(false); hold("Enter"); await settle(); out.push([shut(), at(), [...seen]]); on("toggle").onclick = null; out.push(walk(2));
        ask(false, true); doc.key("Tab"); out.push(doc.activeElement.className, walk(2)); doc.key("Escape"); return out; })()""",
     said([["hf-confirm-ok", []], ["hf-confirm-cancel", "hf-confirm-ok", "hf-confirm-cancel"], ["hf-confirm-ok", "hf-confirm-cancel"], [True, "toggle", [False]],
           ["hf-confirm-cancel", [False]], ["hf-confirm-ok", "hf-confirm-cancel", "hf-confirm-ok"], ["hf-confirm-cancel", "hf-confirm-ok"], [True, "toggle", [False, False]],
           [True, "toggle", [False, False, True]], ["find", "menu"], "hf-confirm-body", ["hf-confirm-cancel", "hf-confirm-ok"]]),
     "Б20 (#787): окно вопроса на /hf держит клавиатуру так же: Tab и Shift+Tab ходят по его кнопкам по кругу и на страницу под ним не выходят; Enter, который держат с открытия, ничего не отвечает, а который держат после ответа — "
     "не спрашивает снова; ответ возвращает клавиатуру на кнопку, с которой спросили; текст длиннее своего места — тоже остановка: его прокручивают стрелками; negative: окна нет — Tab идёт по странице"),

    ("a_held_escape_answers_one_question_of_hf", "", """await (async () => { const H = new HfDialog(doc), seen = [], ask = (words) => { H.confirm(words, "", "Go").then((answer) => seen.push([words, answer])); }, stands = () => doc.querySelectorAll(".hf-confirm-overlay").length;
        escapes = 0; ask("One?"); hold("Escape"); await settle(); const out = [stands(), [...seen], escapes]; doc.key("Escape"); ask("Two?"); for (let i = 0; i < 3; i++) doc.key("Escape", { repeat: true }); await settle(); out.push(stands(), seen.length, escapes);
        doc.key("Escape"); await settle(); return [...out, stands(), seen.length, escapes]; })()""",
     said([0, [["One?", False]], 0, 1, 1, 1, 0, 2, 1]), "Esc держат в окне на /hf: ответил один раз, и страница под окном его не слышит. Вопрос открылся сам под удержанным Esc — он на него не отвечает; новое нажатие отвечает"),

    ("tab_walks_in_the_window_of_hf_on_top", "", """(() => { const H = new HfDialog(doc); H.confirm("Read", "", "OK", false, { notice: true }); H.confirm("Go?", "", "Go"); const out = [at(), walk(3)]; doc.key("Escape"); return [...out, doc.querySelectorAll(".hf-confirm-overlay").length]; })()""",
     said(["hf-confirm-cancel", ["hf-confirm-ok", "hf-confirm-cancel", "hf-confirm-ok"], 0]), "Два окна на /hf одно над другим: Tab ходит в верхнем"),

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
