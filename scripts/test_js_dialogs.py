#!/usr/bin/env python3
"""Snapshot of static/js/dialogs.js — appConfirm/appPrompt as promises over one modal.

Every dangerous action on the board goes through `appConfirm` (14 modules
import it), and this primitive had not had a single test. What's pinned by
VALUE is the contract every caller relies on: a promise settles only through
`settleAppConfirm`, confirming gives true/false, input gives a string or null
on cancel; settling again with no pending dialog gives false, not an
exception; once settled the modal is hidden and `ui.pendingConfirm` is
cleared. The styling that protects the operator: a "danger" tone by default,
and "ask" for input or `danger:false`; a passphrase input field is
type=password and autocomplete=off (a password manager must not offer to
save it); the button's default caption is the translated "OK", not an empty
string.

The DOM is the `globalThis.__fields` dict (see scripts/_js_globals.mjs): the
modal's elements are described by exactly the fields this module touches.

Run: python3 scripts/test_js_dialogs.py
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

STUBS = ("canvas,polling,topology-dnd,topology-render,topology-modals,topology-nodes,charts,cables,cloud,history,"
         "favorites,config-locator,system-panels,onboarding,usage-stats,dialog-llamas,models-page,system-page,"
         "onboarding-tours,memory,command-preview,llama-edit,remote-cells,routers,topology-activity,topology-proxies,"
         "model-meta,form")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
st.setState({ config: {} });
const m = await import(pathToFileURL(process.env.JS_ROOT + "/dialogs.js").href);
const cls = () => { const s = new Set(); return { add: (c) => s.add(c), remove: (c) => s.delete(c), toggle: (c, on) => (on ? s.add(c) : s.delete(c)), has: (c) => s.has(c) }; };
const focusLog = [];
const node = (name) => ({ name, textContent: "", hidden: false, value: "", type: "text", autocomplete: "", placeholder: "", onkeydown: null, innerHTML: "", dataset: {}, classList: cls(), focus() { focusLog.push(name); }, select() { this.range = "all"; }, setSelectionRange(from, to) { this.range = [from, to]; } });
// The meta box of a prompt with choices: its buttons are read back from the
// markup the module wrote, once per markup, so a click handler set on one
// stays on it.
const metaNode = () => {
  const n = node("meta");
  let cache = { html: null, list: [] };
  // The boxes of a dialog with checks, read back the same way: the "all" box and the rest,
  // each with its checked and disabled state, so a handler set on one stays on it.
  let boxes = { html: null, all: null, list: [] };
  const readBoxes = () => {
    if (boxes.html !== n.innerHTML) {
      const found = [...n.innerHTML.matchAll(/<input type="checkbox" data-check(-all)?(?:="([^"]*)")? data-t="[^"]*"(?: data-t-id="[^"]*")?( checked)?( disabled)?><span>([^<]*)<\/span>/g)]
        .map((x) => ({ all: !!x[1], dataset: { check: x[2] }, checked: !!x[3], disabled: !!x[4], label: x[5], onchange: null }));
      boxes = { html: n.innerHTML, all: found.find((b) => b.all) || null, list: found.filter((b) => !b.all) };
    }
    return boxes;
  };
  // The boxes of a dialog that asks words, read back the same way: key, type, value and placeholder as the markup
  // wrote them, with the entities undone as a browser undoes them; a box that takes focus says so in the log.
  let fields = { html: null, list: [] };
  const plain = (s) => s.replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&quot;", '"').replaceAll("&#39;", "'").replaceAll("&amp;", "&");
  const readFields = () => {
    if (fields.html !== n.innerHTML) {
      fields = { html: n.innerHTML, list: [...n.innerHTML.matchAll(/<input type="(text|number)"([^>]*) data-field="([^"]*)" data-t="confirm-field" data-t-id="[^"]*" value="([^"]*)" placeholder="([^"]*)">/g)]
        .map((x) => ({ type: x[1], extra: x[2], dataset: { field: plain(x[3]) }, value: plain(x[4]), placeholder: plain(x[5]), onkeydown: null,
          focus() { focusLog.push("field:" + this.dataset.field); } })) };
    }
    return fields.list;
  };
  n.querySelector = (sel) => (sel === "[data-check-all]" ? readBoxes().all : null);
  n.querySelectorAll = (sel) => {
    if (sel === "[data-check]") return readBoxes().list;
    if (sel === "[data-field]") return readFields();
    if (cache.html !== n.innerHTML) {
      cache = { html: n.innerHTML, list: [...n.innerHTML.matchAll(/data-choice="([^"]*)"\s*aria-checked="(true|false)">([^<]*)</g)]
        .map((x) => ({ dataset: { choice: x[1] }, label: x[3], attrs: { "aria-checked": x[2] }, onclick: null,
          setAttribute(k, v) { this.attrs[k] = v; } })) };
    }
    return cache.list;
  };
  return n;
};
// The boxes as the operator sees them now: [value or "all", checked, disabled, label].
const ticks = () => { const meta = F().confirmMeta; const all = meta.querySelector("[data-check-all]");
  return [...(all ? [["all", all.checked, all.disabled, all.label]] : []), ...meta.querySelectorAll("[data-check]").map((b) => [b.dataset.check, b.checked, b.disabled, b.label])]; };
const POOLS = { choiceLabel: "Pools", allLabel: "All pools, new ones too", emptyLabel: "No pools yet",
  choices: [{ value: "std", label: "Standart" }, { value: "eco", label: "Econom" }, { value: "big", label: "Big Brain" }] };
const chips = () => F().confirmMeta.querySelectorAll().map((b) => [b.dataset.choice, b.attrs["aria-checked"], b.label]);
const HOLDS = { choiceLabel: "Unload when unused for", choice: "-1",
  choices: [{ value: "900", label: "15 min" }, { value: "3600", label: "1 h" }, { value: "-1", label: "until I unload it" }] };
// The window that turns a machine's cache on: its folder and its limit, asked with the question.
const CACHE = { danger: false, title: "Turn the model cache on?", confirmLabel: "Turn on",
  fields: [{ key: "dir", label: "Folder", value: "/mnt/ssd/cache", placeholder: "/mnt/ssd/llama-model-cache" },
           { key: "budget", label: "Limit", value: 50, kind: "number", suffix: "GB", placeholder: "keeps 3" }] };
const boxes = () => F().confirmMeta.querySelectorAll("[data-field]");
const fieldRows = () => boxes().map((b) => [b.dataset.field, b.type, b.value, b.placeholder]);
const build = () => {
  const modal = { dataset: {} };
  globalThis.__fields = {
    confirmOverlay: { hidden: true, dataset: {}, querySelector: (sel) => (sel === ".modal" ? modal : null) },
    confirmTitle: node("title"), confirmText: node("text"), confirmMeta: metaNode(), confirmPath: node("path"),
    confirmInput: node("input"), confirmInputHint: node("hint"), confirmInputWhy: node("why"), confirmDelete: node("ok"), confirmCancel: node("cancel"),
  };
  return modal;
};
const F = () => globalThis.__fields;
// Every promise a check started has answered once this resolves: setImmediate runs after the microtasks, and unlike the harness's
// setTimeout (unref'd) it keeps node alive until it does.
const flush = () => new Promise((r) => setImmediate(r));
const modalOf = () => F().confirmOverlay.querySelector(".modal");
// Фокус модуль ставит через requestAnimationFrame; планировщик — дело харнесса,
// здесь кадр наступает сразу, и лог фокуса читается синхронно.
globalThis.requestAnimationFrame = (fn) => { fn(); return 0; };
const reset = () => { build(); focusLog.length = 0; st.ui.pendingConfirm = null; m.settleAppConfirm(false); build(); focusLog.length = 0; };
reset();
const out = {};
"""

PINS = [
    ("confirm_resolves_true_on_ok", '',
     'await (async () => { const p = m.appConfirm("Delete it?"); const pending = typeof st.ui.pendingConfirm === "function"; const shown = F().confirmOverlay.hidden === false; const settled = m.settleAppConfirm(true); return [await p, pending, shown, settled, F().confirmOverlay.hidden, st.ui.pendingConfirm === null]; })()',
     '[true,true,true,true,true,true]',
     "подтверждение: промис даёт true; пока ждёт — модал показан и pendingConfirm поставлен; после — скрыт и снят"),
    ("confirm_resolves_false_on_cancel", '',
     'await (async () => { const p = m.appConfirm("Delete it?"); m.settleAppConfirm(false); return await p; })()',
     'false', "negative: отмена даёт false, а не null и не «висящий» промис"),
    ("confirm_default_tone_is_danger_and_focus_on_cancel", '',
     '(() => { m.appConfirm("Stop the cell?"); return [modalOf().dataset.tone, F().confirmDelete.classList.has("danger"), [...focusLog], F().confirmTitle.textContent, F().confirmText.textContent]; })()',
     '["danger",true,["cancel"],"Confirm the action","Stop the cell?"]',
     "опасный тон по умолчанию: красная кнопка, фокус на «Отмена», заголовок переведён, текст — сообщение"),
    ("confirm_ask_tone_focuses_ok", '',
     '(() => { m.appConfirm("Adopt?", { danger: false, confirmLabel: "Adopt" }); return [modalOf().dataset.tone, F().confirmDelete.classList.has("danger"), [...focusLog], F().confirmDelete.textContent]; })()',
     '["ask",false,["ok"],"Adopt"]',
     "danger:false — тон «ask», кнопка не красная, фокус на подтверждении, своя подпись"),
    ("notice_has_nothing_to_cancel", '',
     'await (async () => { const cancel = () => F().confirmCancel.hidden; const p = m.appConfirm("Read", { danger: false, notice: true }); const shown = [cancel(), [...focusLog]]; m.settleAppConfirm(false); const after = cancel(); m.appConfirm("Sure?"); return [shown, await p, after, cancel()]; })()',
     '[[true,["ok"]],false,false,false]', "сообщение (notice, #762): без «Отмены», клавиатура на OK; после него «Отмена» снова на месте"),
    ("confirm_default_label_is_translated_ok", '',
     '(() => { m.appConfirm("x"); return F().confirmDelete.textContent; })()',
     '"OK"', "подпись кнопки без confirmLabel — переведённое OK, не пустая строка (так и терялся перевод)"),
    ("confirm_warning_starts_at_top", '',
     '(() => { m.appConfirm("First"); F().confirmText.scrollTop = 203; m.settleAppConfirm(false); m.appConfirm("Second"); return F().confirmText.scrollTop; })()',
     '0', "a second warning opens at its first line even if the previous one was read to the end (#733)"),
    ("confirm_detail_and_scene", '',
     '(() => { m.appConfirm("x", { detail: "/var/x.json", scene: "delete" }); const a = [F().confirmPath.textContent, F().confirmOverlay.dataset.dlgScene]; m.settleAppConfirm(false); m.appConfirm("y"); return [...a, "dlgScene" in F().confirmOverlay.dataset]; })()',
     '["/var/x.json","delete",false]', "detail попадает в путь; сцена ламы ставится и снимается на следующем открытии"),
    ("prompt_resolves_entered_text", '',
     'await (async () => { const p = m.appPrompt("Name the agent", { value: "old" }); const before = [F().confirmInput.hidden, F().confirmInput.value, F().confirmTitle.textContent, modalOf().dataset.tone]; F().confirmInput.value = "hotel"; m.settleAppConfirm(true); return [await p, ...before, F().confirmInput.hidden]; })()',
     '["hotel",false,"old","Name the agent","ask",true]',
     "ввод: промис даёт введённую строку; поле показано с префиллом, сообщение — заголовок, тон «ask»; после — поле скрыто"),
    ("prompt_cancel_is_null", '',
     'await (async () => { const p = m.appPrompt("Name"); F().confirmInput.value = "typed"; m.settleAppConfirm(false); return await p; })()',
     'null', "negative: отмена ввода — null, даже если что-то напечатано"),
    ("prompt_password_hides_and_blocks_autofill", '',
     '(() => { m.appPrompt("Passphrase", { password: true }); const a = [F().confirmInput.type, F().confirmInput.autocomplete]; m.settleAppConfirm(false); m.appPrompt("Plain"); return [...a, F().confirmInput.type, F().confirmInput.autocomplete]; })()',
     '["password","off","text",""]', "парольная фраза: type=password и autocomplete=off; обычный ввод — text без запрета"),
    ("prompt_enter_submits", '',
     'await (async () => { const p = m.appPrompt("Name"); F().confirmInput.value = "v"; let prevented = false; F().confirmInput.onkeydown({ key: "Enter", preventDefault: () => { prevented = true; } }); return [await p, prevented]; })()',
     '["v",true]', "Enter в поле ввода = подтверждение, и событие погашено"),
    ("prompt_other_key_does_nothing", '',
     '(() => { m.appPrompt("Name"); F().confirmInput.onkeydown({ key: "a", preventDefault: () => {} }); return F().confirmOverlay.hidden; })()',
     'false', "negative: обычная клавиша диалог не закрывает"),
    ("prompt_focuses_input", '',
     '(() => { m.appPrompt("Name"); return [...focusLog]; })()',
     '["input"]', "фокус при вводе — в поле"),
    ("settle_without_pending_is_false", '',
     '(() => { F().confirmOverlay.hidden = false; const r = m.settleAppConfirm(true); return [r, F().confirmOverlay.hidden, modalOf().dataset.tone]; })()',
     '[false,true,"danger"]', "negative: оседание без ожидающего диалога — false, но модал всё равно прибран и тон возвращён легаси-открывалкам"),
    ("settle_twice_second_is_false", '',
     'await (async () => { const p = m.appConfirm("x"); const a = m.settleAppConfirm(true); const b = m.settleAppConfirm(true); return [a, b, await p]; })()',
     '[true,false,true]', "boundary: второе оседание того же диалога — false, промис не переоседает"),
    ("pending_confirm_hook_settles_true", '',
     'await (async () => { const p = m.appConfirm("x"); st.ui.pendingConfirm(); return await p; })()',
     'true', "ui.pendingConfirm (клавиша Enter на оверлее) подтверждает"),
    ("meta_cleared_on_open", '',
     '(() => { F().confirmMeta.hidden = false; F().confirmMeta.innerHTML = "<b>old</b>"; m.appConfirm("x"); return [F().confirmMeta.hidden, F().confirmMeta.innerHTML]; })()',
     '[true,""]', "мета-блок легаси-открывалок очищается при каждом открытии"),
    ("prompt_tab_takes_the_suggestion",
     '',
     'await (async () => { const p = m.appPrompt("Name", { placeholder: "hotel port" }); const shown = !F().confirmInputHint.hidden; let prevented = false; F().confirmInput.onkeydown({ key: "Tab", shiftKey: false, preventDefault: () => { prevented = true; } }); const after = [F().confirmInput.value, prevented, F().confirmInputHint.hidden, F().confirmOverlay.hidden]; m.settleAppConfirm(true); return [shown, after, await p]; })()',
     '[true,["hotel port",true,true,false],"hotel port"]',
     "positive: Tab в пустом поле подставляет подсказку из плейсхолдера, диалог остаётся открыт, клавиша-подсказка прячется; OK возвращает подставленное"),
    ("prompt_tab_moves_on_when_the_box_holds_it_or_something_else",
     '',
     '(() => { m.appPrompt("Name", { placeholder: "hotel port" }); const tab = () => { let prevented = false; F().confirmInput.onkeydown({ key: "Tab", shiftKey: false, preventDefault: () => { prevented = true; } }); return prevented; }; F().confirmInput.value = "hotel port"; const held = tab(); F().confirmInput.value = "other"; F().confirmInput.oninput(); const other = [tab(), F().confirmInput.value, F().confirmInputHint.hidden]; F().confirmInput.value = "hot"; F().confirmInput.oninput(); const prefix = [F().confirmInputHint.hidden, tab(), F().confirmInput.value]; m.settleAppConfirm(false); return [held, other, prefix]; })()',
     '[false,[false,"other",true],[false,true,"hotel port"]]',
     "boundary: поле уже держит подсказку или чужой текст — Tab идёт дальше по фокусу, ничего не меняя, клавиша скрыта; набранный префикс подсказки — клавиша видна и Tab дописывает её"),
    ("prompt_shift_tab_and_no_placeholder_pass_through",
     '',
     '(() => { m.appPrompt("Name", { placeholder: "hotel port" }); let a = false; F().confirmInput.onkeydown({ key: "Tab", shiftKey: true, preventDefault: () => { a = true; } }); const v1 = F().confirmInput.value; m.settleAppConfirm(false); m.appPrompt("Name"); const hidden = F().confirmInputHint.hidden; let b = false; F().confirmInput.onkeydown({ key: "Tab", shiftKey: false, preventDefault: () => { b = true; } }); const v2 = F().confirmInput.value; m.settleAppConfirm(false); return [a, v1, hidden, b, v2]; })()',
     '[false,"",true,false,""]',
     "negative: Shift+Tab — обычная навигация назад, поле не трогается; без плейсхолдера подсказки нет: клавиша скрыта, Tab не перехватывается"),
    ("confirm_mode_hides_the_tab_hint",
     '',
     '(() => { m.appPrompt("Name", { placeholder: "x" }); const shown = !F().confirmInputHint.hidden; m.settleAppConfirm(false); const afterSettle = F().confirmInputHint.hidden; m.appConfirm("Sure?"); const inConfirm = F().confirmInputHint.hidden; m.settleAppConfirm(false); return [shown, afterSettle, inConfirm]; })()',
     '[true,true,true]',
     "negative: клавиша видна только в открытом prompt: после закрытия и у обычного confirm она скрыта"),
    ("checks_show_boxes_and_ticks",
     '',
     '(() => { m.appConfirmChecks("Pools Hermes may call", { ...POOLS, danger: false, checked: ["eco"] }); return [F().confirmMeta.hidden, ticks(), /data-t="confirm-check-all"/.test(F().confirmMeta.innerHTML), /dlg-choices-label">Pools</.test(F().confirmMeta.innerHTML), F().confirmInput.hidden, modalOf().dataset.tone]; })()',
     '[false,[["all",false,false,"All pools, new ones too"],["std",false,false,"Standart"],["eco",true,false,"Econom"],["big",false,false,"Big Brain"]],true,true,true,"ask"]',
     "флажки: «все» первым, потом пулы; отмечено заданное; подпись над ними; поля ввода нет"),
    ("checks_settle_in_the_dialogs_order",
     '',
     'await (async () => { const p = m.appConfirmChecks("W", { ...POOLS, checked: ["eco"] }); const [std, eco, big] = F().confirmMeta.querySelectorAll("[data-check]"); big.checked = true; big.onchange(); std.checked = true; std.onchange(); eco.checked = false; eco.onchange(); m.settleAppConfirm(true); const a = await p; const q = m.appConfirmChecks("W", { ...POOLS, checked: ["eco"] }); m.settleAppConfirm(false); return [a, await q, F().confirmMeta.hidden, F().confirmMeta.innerHTML]; })()',
     '[["std","big"],null,true,""]',
     "отмеченное уходит в порядке окна, а не в порядке щелчков; negative: отмена — null, окно чистое"),
    ("checks_all_box_stands_for_every_pool",
     '',
     'await (async () => { const p = m.appConfirmChecks("W", { ...POOLS, checked: "all" }); const before = ticks(); m.settleAppConfirm(true); const all = await p; const q = m.appConfirmChecks("W", { ...POOLS, checked: "all" }); const box = F().confirmMeta.querySelector("[data-check-all]"); box.checked = false; box.onchange(); const after = ticks(); m.settleAppConfirm(true); return [before, all, after, await q]; })()',
     '[[["all",true,false,"All pools, new ones too"],["std",true,true,"Standart"],["eco",true,true,"Econom"],["big",true,true,"Big Brain"]],"all",[["all",false,false,"All pools, new ones too"],["std",false,false,"Standart"],["eco",false,false,"Econom"],["big",false,false,"Big Brain"]],[]]',
     "«все» отмечено — пулы отмечены и серые, ответ «all»; снятое «все» возвращает свой выбор (пусто) и пустой ответ, а не «all»"),
    ("checks_without_choices_or_all_box",
     '',
     'await (async () => { const p = m.appConfirmChecks("W", { emptyLabel: "No pools yet", choices: [] }); const html = F().confirmMeta.innerHTML; m.settleAppConfirm(true); const a = await p; const q = m.appConfirmChecks("W", { choices: POOLS.choices, checked: "all" }); const t = ticks(); m.settleAppConfirm(true); const r = m.appConfirm("Sure?"); m.settleAppConfirm(true); return [html.includes(\'dlg-checks-empty">No pools yet<\'), a, t.map((x) => x[1]), await q, await r]; })()',
     '[true,[],[false,false,false],[],true]',
     "negative: пустой список — сказано, что он значит, ответ — пустой; «all» без коробки «все» — не «all»: ничего не отмечено; следующий confirm снова отвечает true"),
    ("checks_escape_labels",
     '',
     '(() => { m.appConfirmChecks("W", { allLabel: "<i>all</i>", choices: [{ value: "a<b", label: "<b>1</b>" }] }); const h = F().confirmMeta.innerHTML; return [h.includes("<b>"), h.includes("&lt;b&gt;1&lt;/b&gt;"), h.includes("<i>"), h.includes(`data-check="a&lt;b"`)]; })()',
     '[false,true,false,true]',
     "negative: подписи и значения экранированы"),
    ("choice_shows_its_label_and_press",
     '',
     '(() => { m.appConfirmChoice("Keep for how long?", { ...HOLDS, danger: false }); return [F().confirmMeta.hidden, chips(), /data-t="confirm-choice"/.test(F().confirmMeta.innerHTML), /dlg-choices-label">Unload when unused for</.test(F().confirmMeta.innerHTML), F().confirmInput.hidden]; })()',
     '[false,[["900","false","15 min"],["3600","false","1 h"],["-1","true","until I unload it"]],true,true,true]',
     "выбор: варианты — кнопками в meta, нажат заданный (choice), подпись — над ними; поля ввода нет"),
    ("choice_click_moves_the_press",
     '',
     'await (async () => { const p = m.appConfirmChoice("W", HOLDS); const b = F().confirmMeta.querySelectorAll(); b[0].onclick(); const pressed = chips().map((c) => c[1]); m.settleAppConfirm(true); return [pressed, await p, F().confirmMeta.hidden, F().confirmMeta.innerHTML]; })()',
     '[["true","false","false"],"900",true,""]',
     "нажатие переносит выбор: нажат один, и ответ — он; после — meta скрыта и пуста"),
    ("choice_cancel_is_null_and_forgets",
     '',
     'await (async () => { const p = m.appConfirmChoice("W", HOLDS); F().confirmMeta.querySelectorAll()[1].onclick(); m.settleAppConfirm(false); const a = await p; const q = m.appConfirmChoice("W", { choices: [] }); m.settleAppConfirm(true); const r = m.appPrompt("Name"); F().confirmInput.value = "x"; m.settleAppConfirm(true); return [a, await q, await r]; })()',
     '[null,null,"x"]',
     "negative: отмена — null; выбор не переживает диалог: следующий без вариантов отвечает null "
     "(as-is: без вариантов «OK» и «отмена» неотличимы — такого окна доска не открывает), обычный prompt — строкой"),
    ("choice_forgotten_when_reopened_unsettled",
     '',
     'await (async () => { m.appConfirmChoice("W", HOLDS); F().confirmMeta.querySelectorAll()[0].onclick(); const q = m.appConfirmChoice("W2", { choices: [] }); m.settleAppConfirm(true); return await q; })()',
     'null',
     "negative: второй диалог открыт поверх неотвеченного первого — выбор первого ему не достаётся"),
    ("choice_unknown_default_is_first",
     '',
     '(() => { m.appConfirmChoice("W", { ...HOLDS, choice: "86400" }); return chips().map((c) => c[1]); })()',
     '["true","false","false"]',
     "boundary: заданного варианта нет среди кнопок — нажат первый, а не ни один"),
    ("choice_labels_escaped",
     '',
     '(() => { m.appConfirmChoice("W", { choiceLabel: "<i>x</i>", choices: [{ value: "a<b", label: "<b>1</b>" }] }); return [F().confirmMeta.innerHTML.includes("<b>"), F().confirmMeta.innerHTML.includes("&lt;b&gt;1&lt;/b&gt;"), F().confirmMeta.innerHTML.includes("<i>"), F().confirmMeta.innerHTML.includes(`data-choice="a&lt;b"`)]; })()',
     '[false,true,false,true]',
     "negative: подписи и значения экранированы — вариант не превращается в разметку"),
    ("no_prompt_choice_mode",
     '',
     '(() => { const kind = typeof m.appPromptChoice; m.appPrompt("Name", HOLDS); return [kind, F().confirmMeta.hidden, F().confirmInput.hidden]; })()',
     '["undefined",true,false]',
     "negative: окна «ввод + выбор» больше нет — оно служило загрузке модели в движок, а модель теперь берут через ячейку "
     "(2026-09-26); prompt с вариантами — просто prompt"),
    ("choice_not_in_plain_prompt",
     '',
     '(() => { m.appPrompt("Name", HOLDS); return [F().confirmMeta.hidden, F().confirmMeta.innerHTML]; })()',
     '[true,""]',
     "negative: обычный prompt вариантов не рисует, даже если их передали"),
    ("no_choose_mode",
     '',
     'await (async () => { const kind = typeof m.appChoose; const p = m.appConfirm("x", { options: [{ value: "a", label: "A" }] }); const shown = [F().confirmMeta.innerHTML, F().confirmMeta.hidden, F().confirmDelete.hidden]; m.settleAppConfirm("a"); return [kind, shown, await p]; })()',
     '["undefined",["",true,false],true]',
     "negative: режима с несколькими ответами нет (appChoose служил вопросу старта ячейки контроллера): options не рисуются кнопками, OK на месте, строка-ответ — просто «да»"),
    ("confirm_choice_shows_choices_without_input",
     '',
     '(() => { m.appConfirmChoice("Reserve cell :22022?", { danger: false, title: "Where", choiceLabel: "Runs in", choices: [{ value: "", label: "Caravan" }, { value: "ollama", label: "Ollama" }] }); return [F().confirmTitle.textContent, F().confirmText.textContent, F().confirmMeta.hidden, chips(), F().confirmInput.hidden, modalOf().dataset.tone, F().confirmDelete.classList.has("danger"), /class="dlg-choices"/.test(F().confirmMeta.innerHTML), [...focusLog]]; })()',
     '["Where","Reserve cell :22022?",false,[["","true","Caravan"],["ollama","false","Ollama"]],true,"ask",false,true,["ok"]]',
     "confirm с выбором (где работает новая ячейка): вопрос — текстом, варианты — кнопками, нажат первый; поля ввода нет; тон «спросить», фокус на кнопке подтверждения; раскладка — строкой"),
    ("confirm_choice_answer_is_the_value",
     '',
     'await (async () => { const two = [{ value: "", label: "Caravan" }, { value: "ollama", label: "Ollama" }]; const a = m.appConfirmChoice("Q", { danger: false, choices: two }); m.settleAppConfirm(true); const first = await a; const b = m.appConfirmChoice("Q", { danger: false, choices: two }); F().confirmMeta.querySelectorAll()[1].onclick(); m.settleAppConfirm(true); return [first, await b, F().confirmMeta.hidden, F().confirmMeta.innerHTML]; })()',
     '["","ollama",true,""]',
     "ответ — значение нажатого варианта строкой; пустое значение первого варианта — ответ, а не отмена; после — meta скрыта и пуста"),
    ("confirm_choice_cancel_is_null",
     '',
     'await (async () => { const a = m.appConfirmChoice("Q", { danger: false, choices: [{ value: "x", label: "X" }] }); m.settleAppConfirm(false); const r = m.appConfirm("Sure?"); m.settleAppConfirm(true); return [await a, await r]; })()',
     '[null,true]',
     "negative: отмена — null, а не пустая строка; следующий обычный confirm отвечает true, а не выбором"),
    ("confirm_choice_list_is_a_column",
     '',
     '(() => { m.appConfirmChoice("Q", { danger: false, list: true, choices: [{ value: "a", label: "A" }] }); return /class="dlg-choices dlg-choices-list"/.test(F().confirmMeta.innerHTML); })()',
     'true',
     "list: true — длинный список (модели движка) столбцом: класс dlg-choices-list"),
    ("cancel_label_shown_then_restored",
     '',
     'await (async () => { const p = m.appConfirmChoice("Q", { danger: false, cancelLabel: "Not now", choices: [{ value: "x", label: "X" }] }); const shown = F().confirmCancel.textContent; m.settleAppConfirm(false); const after = F().confirmCancel.textContent; m.appConfirm("Sure?"); const plain = F().confirmCancel.textContent; m.settleAppConfirm(true); return [shown, await p, after, plain]; })()',
     '["Not now",null,"Cancel","Cancel"]',
     "подпись отмены («Не сейчас» у окна новой модели) — на время окна; после закрытия и у обычного confirm снова «Cancel»"),
    ("cancel_label_restored_for_legacy_openers",
     '',
     '(() => { m.appConfirm("x", { cancelLabel: "Not now" }); F().confirmCancel.textContent = "Not now"; m.settleAppConfirm(true); return F().confirmCancel.textContent; })()',
     '"Cancel"',
     "negative: окно, закрытое с подписью, не оставляет её легаси-открывалкам — они пишут поля сами, а подпись отмены нет"),
    ("typed_confirm_opens_with_the_button_off",
     '',
     '(() => { m.appConfirmTyped("Disconnect Box?", "Box B", { detail: "Box B", confirmLabel: "Disconnect" }); const a = [F().confirmInput.hidden, F().confirmDelete.disabled, F().confirmPath.textContent, F().confirmInput.placeholder, F().confirmDelete.textContent, modalOf().dataset.tone, F().confirmDelete.classList.has("danger"), [...focusLog], F().confirmInput.type, F().confirmInput.autocomplete]; m.settleAppConfirm(false); return a; })()',
     '[false,true,"Box B","Type the name above to confirm","Disconnect","danger",true,["input"],"text","off"]',
     "owner 2026-10-14: a click is not enough — the box is shown, the confirm button is OFF, the name stands above the box, the box asks for it in words, red tone, focus in the box (not on Cancel)"),
    ("typed_confirm_waits_for_the_exact_name",
     '',
     '(() => { m.appConfirmTyped("x", "Box B"); const inp = F().confirmInput; const off = (v) => { inp.value = v; inp.oninput(); return F().confirmDelete.disabled; }; const r = ["", "Box", "Box B", "  Box B  ", "box b", "Box B2", "Box  B"].map(off); m.settleAppConfirm(false); return r; })()',
     '[true,true,false,false,true,true,true]',
     "the button is on only when what is typed IS the name (spaces round it do not count); a part of it, another case, more or a gap inside — it stays off"),
    ("typed_confirm_enter_needs_the_name",
     '',
     'await (async () => { const p = m.appConfirmTyped("x", "Box B"); const inp = F().confirmInput; inp.value = "Box"; inp.oninput(); let prevented = 0; inp.onkeydown({ key: "Enter", preventDefault: () => { prevented++; } }); const still = F().confirmOverlay.hidden; inp.value = "Box B"; inp.oninput(); inp.onkeydown({ key: "Enter", preventDefault: () => { prevented++; } }); return [still, await p, F().confirmOverlay.hidden, prevented]; })()',
     '[false,true,true,2]',
     "Enter in the box closes nothing while the name is not there, and confirms once it is; the key is taken both times"),
    ("typed_confirm_cannot_be_settled_without_the_name",
     '',
     'await (async () => { const p = m.appConfirmTyped("x", "Box B"); F().confirmInput.value = "nope"; const first = m.settleAppConfirm(true); st.ui.pendingConfirm(); const open = [F().confirmOverlay.hidden, st.ui.pendingConfirm !== null]; F().confirmInput.value = "Box B"; const second = m.settleAppConfirm(true); return [first, open, await p, second, F().confirmOverlay.hidden]; })()',
     '[true,[false,true],true,true,true]',
     "negative: neither a call of settleAppConfirm(true) nor ui.pendingConfirm gets past the gate — the dialog stays open and says one is pending; with the name the same call confirms"),
    ("typed_confirm_cancel_is_false_whatever_is_typed",
     '',
     'await (async () => { const p = m.appConfirmTyped("x", "Box B"); F().confirmInput.value = "Box B"; m.settleAppConfirm(false); return await p; })()',
     'false', "negative: Cancel (and Escape, and a click outside) answers false even with the right name typed"),
    ("typed_confirm_leaves_nothing_behind",
     '',
     '(() => { m.appConfirmTyped("x", "Box B"); m.settleAppConfirm(false); const a = [F().confirmDelete.disabled, F().confirmInput.hidden]; m.appConfirmTyped("x", "Box B"); m.appConfirm("y"); return [...a, F().confirmDelete.disabled, F().confirmInput.hidden, m.settleAppConfirm(true)]; })()',
     '[false,true,false,true,true]',
     "negative: after a typed dialog the next plain confirm has its button on and no box — also one opened over a typed dialog that never settled, and it confirms by a plain settle"),
    ("typed_confirm_has_no_tab_suggestion",
     '',
     '(() => { m.appConfirmTyped("x", "Box B", { placeholder: "Box B" }); const inp = F().confirmInput; let prevented = false; inp.onkeydown({ key: "Tab", shiftKey: false, preventDefault: () => { prevented = true; } }); return [inp.value, prevented, F().confirmInputHint.hidden, F().confirmDelete.disabled]; })()',
     '["",false,true,true]',
     "negative: Tab does not fill the name in, as it does for a prompt's suggestion — the name is typed, which is the point"),
    ("typed_confirm_takes_a_number_as_text",
     '',
     '(() => { m.appConfirmTyped("x", 22009); const inp = F().confirmInput; inp.value = "22009"; inp.oninput(); const r = F().confirmDelete.disabled; m.settleAppConfirm(false); return r; })()',
     'false', "boundary: a name that is a number is a string to type, and the same string matches"),
    ("plain_confirm_ignores_choices",
     '',
     'await (async () => { const p = m.appConfirm("x", { danger: false, choices: [{ value: "a", label: "A" }] }); const shown = [F().confirmMeta.hidden, F().confirmMeta.innerHTML]; m.settleAppConfirm(true); return [shown, await p]; })()',
     '[[true,""],true]',
     "negative: обычный confirm вариантов не рисует, даже если их передали, и отвечает true"),
    ("fields_show_boxes_with_their_words",
     '',
     '(() => { m.appConfirmFields("Copies of models are kept on this machine.", CACHE); const h = F().confirmMeta.innerHTML; return [F().confirmMeta.hidden, fieldRows(), (h.match(/data-t="confirm-field"/g) || []).length, h.includes(\'dlg-field-label">Folder<\'), h.includes(\'dlg-field-suffix">GB<\'), [/spellcheck="false" autocomplete="off"/.test(boxes()[0].extra), /min="1" step="1"/.test(boxes()[1].extra)], F().confirmInput.hidden, modalOf().dataset.tone, F().confirmDelete.classList.has("danger"), [...focusLog], F().confirmTitle.textContent, F().confirmText.textContent, F().confirmDelete.textContent]; })()',
     '[false,[["dir","text","/mnt/ssd/cache","/mnt/ssd/llama-model-cache"],["budget","number","50","keeps 3"]],2,true,true,[true,true],true,"ask",false,["field:dir"],"Turn the model cache on?","Copies of models are kept on this machine.","Turn on"]',
     "the window that turns a cache on (the owner, 2026-11-03): each box under its label with its words; the number box takes whole numbers from 1 with its unit after it; "
     "tone «ask», focus in the first box, no prompt box"),
    ("fields_settle_their_words_by_key",
     '',
     'await (async () => { const p = m.appConfirmFields("Q", CACHE); const [dir, budget] = boxes(); dir.value = "  /data/cache  "; budget.value = " 120 "; m.settleAppConfirm(true); return [await p, F().confirmMeta.hidden, F().confirmMeta.innerHTML, F().confirmOverlay.hidden]; })()',
     '[{"dir":"/data/cache","budget":"120"},true,"",true]',
     "OK answers what the boxes hold now, by key and trimmed; after it the meta is hidden and empty"),
    ("fields_cancel_is_null",
     '',
     'await (async () => { const p = m.appConfirmFields("Q", CACHE); boxes()[0].value = "/elsewhere"; m.settleAppConfirm(false); const r = m.appConfirm("Sure?"); m.settleAppConfirm(true); return [await p, await r]; })()',
     '[null,true]',
     "negative: Cancel answers null whatever was typed; the next plain confirm answers true, not the boxes"),
    ("fields_enter_confirms",
     '',
     'await (async () => { const p = m.appConfirmFields("Q", CACHE); const budget = boxes()[1]; budget.onkeydown({ key: "a", preventDefault: () => {} }); const open = F().confirmOverlay.hidden; budget.value = "7"; let prevented = false; budget.onkeydown({ key: "Enter", preventDefault: () => { prevented = true; } }); const closed = F().confirmOverlay.hidden; if (!closed) m.settleAppConfirm(false); return [open, await p, prevented, closed]; })()',
     '[false,{"dir":"/mnt/ssd/cache","budget":"7"},true,true]',
     "Enter in a box confirms, as in a prompt, and the key is taken; another key closes nothing"),
    ("fields_escaped",
     '',
     '(() => { m.appConfirmFields("Q", { fields: [{ key: "k<1", label: "<b>x</b>", value: \'a"b<c\', suffix: "<i>u</i>" }] }); const h = F().confirmMeta.innerHTML; return [h.includes("<b>"), h.includes("&lt;b&gt;x&lt;/b&gt;"), h.includes("<i>"), h.includes(\'value="a&quot;b&lt;c"\'), boxes().map((b) => [b.dataset.field, b.value])]; })()',
     '[false,true,false,true,[["k<1","a\\"b<c"]]]',
     "negative: labels, words, keys and units are escaped — a folder with a quote in it stays the box's words, not markup"),
    ("fields_boundaries",
     '',
     'await (async () => { m.appConfirmFields("Q", { fields: [{ label: "no key" }, null, { key: "a", label: "A" }] }); const one = [modalOf().dataset.tone, [...focusLog], boxes().map((b) => b.dataset.field)]; m.settleAppConfirm(false); focusLog.length = 0; const p = m.appConfirmFields("Q", { danger: false, fields: [] }); const none = [F().confirmMeta.hidden, F().confirmMeta.innerHTML, [...focusLog]]; m.settleAppConfirm(true); return [one, none, await p]; })()',
     '[["danger",["field:a"],["a"]],[true,"",["ok"]],{}]',
     "boundary: a box without a key is not drawn; focus goes into the first box even in the red tone (it is there to be typed in); "
     "no boxes — nothing drawn, focus on OK, and OK answers an empty object (not null: OK and Cancel stay apart)"),
    ("fields_forgotten_by_the_next_dialog",
     '',
     'await (async () => { m.appConfirmFields("Q", CACHE); focusLog.length = 0; const r = m.appConfirm("y"); const meta = [F().confirmMeta.hidden, F().confirmMeta.innerHTML, [...focusLog]]; m.settleAppConfirm(true); const q = m.appPrompt("Name"); F().confirmInput.value = "x"; m.settleAppConfirm(true); return [meta, await r, await q]; })()',
     '[[true,"",["cancel"]],true,"x"]',
     "negative: a confirm opened over an unanswered fields dialog draws no boxes, puts the focus on its own Cancel (not into a box gone with the markup) "
     "and answers true, not their words; a prompt after it answers its string"),
    ("plain_confirm_ignores_fields",
     '',
     'await (async () => { const p = m.appConfirm("x", { danger: false, fields: CACHE.fields }); const shown = [F().confirmMeta.hidden, F().confirmMeta.innerHTML]; m.settleAppConfirm(true); return [shown, await p]; })()',
     '[[true,""],true]',
     "negative: a plain confirm draws no boxes even when given them, and answers true"),
    # Issue #119: a prompt whose box may not go back empty, and whose words its caller checks before the dialog settles (PromptGate).
    ("prompt_needed_holds_the_empty_box", '',
     'await (async () => { const p = m.appPrompt("Where?", { needed: "Type the path first." }); const why = F().confirmInputWhy; const before = [F().confirmDelete.disabled, why.hidden, why.textContent, why.dataset.tone]; const held = m.settleAppConfirm(true); const still = F().confirmOverlay.hidden; F().confirmInput.value = "  "; F().confirmInput.oninput(); const blank = [F().confirmDelete.disabled, m.settleAppConfirm(true), st.ui.pendingConfirm() ]; F().confirmInput.value = "/Volumes/x"; F().confirmInput.oninput(); const typed = [F().confirmDelete.disabled, why.hidden]; m.settleAppConfirm(true); return [before, held, still, blank, typed, await p]; })()',
     '[[true,false,"Type the path first.","needed"],true,false,[true,true,true],[false,true],"/Volumes/x"]',
     "needed: the button is off and the reason stands beside the empty box; a click, Enter or ui.pendingConfirm on an empty or blank box keeps the dialog open; typed, the button is on, the reason goes, and the words go back"),
    ("prompt_without_a_gate_is_as_it_was", '',
     'await (async () => { const p = m.appPrompt("Name"); const a = [F().confirmDelete.disabled, F().confirmInputWhy.hidden]; m.settleAppConfirm(true); return [...a, await p]; })()',
     '[false,true,""]',
     "negative: a prompt that asks for no gate keeps its button on, says nothing beside the box, and lets an empty box go back as before"),
    ("prompt_check_refuses_keeps_it_open_and_lets_the_next_words_go", '',
     'await (async () => { const asked = []; let answer = { ok: false, words: "No such folder on Box." }; const p = m.appPrompt("Where?", { needed: "x", checking: "Looking…", check: async (v) => { asked.push(v); return answer; } }); const why = F().confirmInputWhy; F().confirmInput.value = "/Volumes/nope"; F().confirmInput.oninput(); m.settleAppConfirm(true); const during = [F().confirmDelete.disabled, F().confirmInput.readOnly, why.textContent, why.dataset.tone]; const again = m.settleAppConfirm(true); await flush(); const after = [F().confirmOverlay.hidden, F().confirmDelete.disabled, F().confirmInput.readOnly, why.textContent, why.dataset.tone]; F().confirmInput.value = "/Volumes/models"; F().confirmInput.oninput(); const edited = why.hidden; answer = { ok: true }; m.settleAppConfirm(true); const got = await p; return [asked, during, again, after, edited, got, F().confirmOverlay.hidden, F().confirmInput.readOnly]; })()',
     '[["/Volumes/nope","/Volumes/models"],[true,true,"Looking…","checking"],true,[false,false,false,"No such folder on Box.","refused"],true,"/Volumes/models",true,false]',
     "check: while the caller is asked the button is off, the box read-only and the line says so, and a second press asks nothing more; a no keeps the dialog open with its words in the colour of what is wrong; new words take them away, and a yes settles with the words it was asked about"),
    ("prompt_check_answer_after_the_dialog_is_gone_settles_nothing", '',
     'await (async () => { let release; const late = new Promise((r) => { release = r; }); const p = m.appPrompt("Where?", { check: () => late }); F().confirmInput.value = "/Volumes/x"; F().confirmInput.oninput(); m.settleAppConfirm(true); m.settleAppConfirm(false); const cancelled = await p; const q = m.appPrompt("Name"); release({ ok: true }); await flush(); const open = F().confirmOverlay.hidden; F().confirmInput.value = "hotel"; m.settleAppConfirm(true); return [cancelled, open, await q]; })()',
     '[null,false,"hotel"]',
     "negative: stepped back while the caller was asked — null; its late yes is about a dialog that is gone and settles nothing: the next prompt stays open and answers its own words"),
    ("prompt_opened_over_a_check_is_its_own", '',
     'await (async () => { m.appPrompt("Where?", { check: () => new Promise(() => {}) }); F().confirmInput.value = "/x"; F().confirmInput.oninput(); m.settleAppConfirm(true); const during = F().confirmInput.readOnly; const q = m.appPrompt("Name"); const after = [F().confirmInput.readOnly, F().confirmDelete.disabled, F().confirmInputWhy.hidden]; m.settleAppConfirm(false); return [during, after, await q]; })()',
     '[true,[false,false,true],null]',
     "negative: a prompt opened over one whose check never answered can be typed in, its button is on, and nothing stands beside its box"),
    ("prompt_check_that_throws_is_a_refusal_in_its_words", '',
     'await (async () => { const p = m.appPrompt("Where?", { check: async () => { throw new Error("h1 unreachable"); } }); F().confirmInput.value = "/x"; F().confirmInput.oninput(); m.settleAppConfirm(true); await flush(); const a = [F().confirmOverlay.hidden, F().confirmInputWhy.textContent, F().confirmInput.readOnly]; m.settleAppConfirm(false); return [...a, await p]; })()',
     '[false,"h1 unreachable",false,null]',
     "negative: a check that throws keeps the dialog open with the error's words beside the box, which can be typed in again"),
    ("prompt_example_placeholder_is_not_taken", '',
     '(() => { m.appPrompt("Where?", { placeholder: "/Volumes/…", example: true }); const shown = !F().confirmInputHint.hidden; let prevented = false; F().confirmInput.onkeydown({ key: "Tab", shiftKey: false, preventDefault: () => { prevented = true; } }); const v = F().confirmInput.value; m.settleAppConfirm(false); return [shown, prevented, v, F().confirmInput.placeholder]; })()',
     '[false,false,"","/Volumes/…"]',
     "negative of the suggestion: an example placeholder shows no Tab keycap, and Tab moves on without writing it into the box — it stays an example"),
    ("gate_line_goes_with_its_dialog", '',
     '(() => { m.appPrompt("Where?", { needed: "Type it." }); const shown = !F().confirmInputWhy.hidden; m.appConfirmTyped("Reboot?", "box"); const typedDialog = [F().confirmInputWhy.hidden, F().confirmDelete.disabled]; m.settleAppConfirm(false); m.appConfirm("Sure?"); return [shown, typedDialog, F().confirmInputWhy.hidden, F().confirmDelete.disabled]; })()',
     '[true,[true,true],true,false]',
     "negative: the line beside the box is the gated prompt's: a confirm opened over it hides it and keeps its own button rule, and a plain confirm's button is on"),
    # Issue #676: a dialog takes the keyboard; the press it was asked from has it back, or a person stands at the top of the page after every question.
    ("confirm_gives_the_keyboard_back_to_its_press",
     'const toggle = (id) => ({ dataset: { t: "toggle", tId: id }, isConnected: true, focus(how) { focusLog.push([id, how?.preventScroll]); } }); const drawn = [toggle("c1:power"), toggle("c2:power")];'
     ' const asked = (opts, { held = opts.from, redrawn = null, over = false } = {}) => { document.activeElement = held; focusLog.length = 0; m.appConfirm("Stop?", opts); if (over) m.appConfirm("Another?");'
     ' if (redrawn) { opts.from.isConnected = false; document.querySelectorAll = (sel) => (sel === \'[data-t="toggle"]\' ? redrawn : []); } document.activeElement = null; m.settleAppConfirm(true);'
     ' document.querySelectorAll = () => []; delete document.activeElement; return focusLog.filter((one) => one !== "cancel"); };',
     '({ same: asked({ from: toggle("c2:power") }), redrawn: asked({ from: toggle("c2:power") }, { redrawn: drawn }), gone: asked({ from: toggle("c3:power") }, { redrawn: drawn }),'
     ' elsewhere: asked({ from: toggle("c2:power") }, { held: drawn[0] }), unnamed: asked({}, { held: drawn[0] }), over: asked({ from: toggle("c2:power") }, { over: true }) })',
     '{"same":[["c2:power",true]],"redrawn":[["c2:power",true]],"gone":[],"elsewhere":[],"unnamed":[],"over":[]}',
     "вопрос закрыт — клавиатура снова на кнопке, с которой его задали, а перерисованная страница — на той же кнопке той же строки; страница при этом не листается; negative: "
     "кнопки больше нет, клавиатура была не на ней, диалог её не назвал, поверх открылся другой вопрос — диалог клавиатуру никому не даёт"),
    # Issue #238: a rename's prompt chooses the last name of its path, and its refusal carries the server's sentence in the line's hover.
    ("prompt_select_chooses_part_of_its_words", '',
     '(() => { m.appPrompt("Rename", { value: "M/a/Q4/x.gguf", select: [7, 8] }); const a = F().confirmInput.range; m.settleAppConfirm(false); m.appPrompt("Name", { value: "hotel" }); const b = F().confirmInput.range; m.settleAppConfirm(false); m.appConfirmTyped("Reboot?", "box", { select: [1, 2] }); const c = F().confirmInput.range; m.settleAppConfirm(false); return [a, b, c]; })()',
     '[[7,8],"all","all"]',
     "select: a prompt chooses the part of its words it is told — the last name of a path, so that typing over it keeps the folders and the ending; "
     "a prompt without it chooses all, and a typed confirm, which starts empty, takes no such choice"),
    ("prompt_refusal_detail_stands_in_the_lines_hover", '',
     'await (async () => { let answer = { ok: false, words: "Something already lies at the new path.", detail: "M/a/Q8 is taken: M/a/Q8/y.gguf is there" }; const p = m.appPrompt("Rename", { check: async () => answer }); const why = F().confirmInputWhy; F().confirmInput.value = "M/a/Q8"; F().confirmInput.oninput(); m.settleAppConfirm(true); await flush(); const refused = [why.textContent, why.dataset.tone, why.title]; F().confirmInput.value = "M/a/Q9"; F().confirmInput.oninput(); const edited = [why.hidden, why.title]; answer = { ok: false, words: "No such folder." }; m.settleAppConfirm(true); await flush(); const plain = [why.textContent, why.title]; m.settleAppConfirm(false); await p; return [refused, edited, plain, why.title]; })()',
     '[["Something already lies at the new path.","refused","M/a/Q8 is taken: M/a/Q8/y.gguf is there"],[true,""],["No such folder.",""],""]',
     "detail: a refusal's words stand beside the box and its detail (the server's own sentence, with the names it gives) in their hover; new words take both "
     "away, a refusal with no detail has an empty hover, and a closed dialog leaves none"),
]


_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 14:
        print(f"js dialogs FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js dialogs: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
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
    path = ROOT / "scripts" / ".probe_js_dialogs.tmp.mjs"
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
        print(f"js dialogs FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("диалоги: подтверждение и ввод как промисы:")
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
    print(f"js dialogs OK: настоящий модуль в node, {len(PINS)} пинов диалогов значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
