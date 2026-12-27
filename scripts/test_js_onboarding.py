#!/usr/bin/env python3
"""Snapshot of static/js/onboarding.js — the tour engine, with no dependencies.

What's pinned by value. `createTour`: live steps are only the ones whose
anchor is visible (a hidden ancestor, zero size, visibility:hidden — the step
is dropped; a step with `center` always stays); the card — title, body, an
"n/N" counter, "Back" hidden on the first step, "Next" turning into "Done" on
the last; `go` never runs past the edges, past the last step it stops with
`finished=true`; Escape stops with `finished=false`; the arrow keys page
through; a second tour stops the first one (not a stack); `rebuildStep`
rebuilds the steps in place after a language change; a tour with no live
steps never starts. Where a step stands (tour-place.js, issue #669): the ring
holds a heading with its fields, so far as the rooms around them show it; the
step is brought into sight, and again after a late answer or another window,
until the person scrolls; the card stands beside the ring and never over it. `autoStartOnce`: an already-seen key does nothing; the
first real action taken BEFORE readiness cancels the tour and STILL RECORDS
the flag (a surprise on the next visit would be the same bug); readiness
starts the tour after a pause, if nothing was clicked during that pause; a
timeout exits quietly. `initTourButtons`: clicking [data-ob-tour] clears the
pulse and calls onClick; the decorator adds the caption and the pulse for as
long as the button goes unused; with no button in the markup, a floating one
appears after 4s.

The DOM is minimal elements with classList/style/listeners; timers are a
queue advanced by hand (`tick`), so nothing waits on a real second.

Run: python3 scripts/test_js_onboarding.py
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

STUBS = ""

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
// Таймеры — очередь с ручным продвижением: tick(ms) исполняет всё, что должно было сработать.
let now = 0; const timers = []; let tid = 0;
globalThis.setTimeout = (fn, ms) => { timers.push({ id: ++tid, at: now + (Number(ms) || 0), fn, every: 0 }); return tid; };
globalThis.setInterval = (fn, ms) => { timers.push({ id: ++tid, at: now + (Number(ms) || 1), fn, every: Number(ms) || 1 }); return tid; };
globalThis.clearTimeout = globalThis.clearInterval = (id) => { const i = timers.findIndex((t) => t.id === id); if (i >= 0) timers.splice(i, 1); };
const tick = (ms) => { const until = now + ms; for (;;) { const due = timers.filter((t) => t.at <= until).sort((a, b) => a.at - b.at)[0]; if (!due) break; now = due.at; if (due.every) due.at += due.every; else timers.splice(timers.indexOf(due), 1); due.fn(); } now = until; };
Date.now = () => 1_700_000_000_000 + now;
Object.defineProperty(globalThis, "performance", { value: { now: () => now } });
globalThis.requestAnimationFrame = (fn) => { fn(); return 0; };
globalThis.innerWidth = 1000; globalThis.innerHeight = 800;
const cls = () => { const s = new Set(); return { add: (...c) => c.forEach((x) => s.add(x)), remove: (...c) => c.forEach((x) => s.delete(x)), toggle: (c, on) => (on ? s.add(c) : s.delete(c)), has: (c) => s.has(c) } };
const mkEl = (props = {}) => { const e = { textContent: "", innerHTML: "", title: "", attrs: {}, style: {}, classList: cls(), listeners: {}, children: [], parent: null, hiddenAncestor: false, rect: { left: 100, top: 100, width: 50, height: 20 }, visibility: "visible", offsetHeight: 180, scrolled: 0, removed: false,
  addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); }, setAttribute(k, v) { this.attrs[k] = v; }, getBoundingClientRect() { const r = this.rect; return { ...r, right: r.left + r.width, bottom: r.top + r.height }; }, closest(sel) { return sel === "[hidden]" && this.hiddenAncestor ? this : null; },
  scrollIntoView() { this.scrolled += 1; }, remove() { this.removed = true; }, appendChild(c) { c.parent = this; this.children.push(c); }, querySelector(sel) { return this.q?.[sel] || null; }, ...props }; return e; };
globalThis.getComputedStyle = (el) => ({ visibility: el.visibility || "visible", display: "block", position: "static", overflow: "visible", ...el.css, getPropertyValue: (name) => el.css?.[name] || "auto" });
// Корень тура строится через innerHTML и потом ищется по классам — модель отдаёт ожидаемые узлы.
document.createElement = (tag) => { const e = mkEl({ tag }); if (tag === "div") { const parts = {}; for (const c of [".ob-spot", ".ob-card", ".ob-close", ".ob-title", ".ob-body", ".ob-back", ".ob-next", ".ob-count"]) parts[c] = mkEl({ cls: c }); e.q = parts; } globalThis.__created.push(e); return e; };
globalThis.__created = [];
globalThis.__anchors = {}; document.querySelector = (sel) => (Object.prototype.hasOwnProperty.call(globalThis.__anchors, sel) ? globalThis.__anchors[sel] : null);
globalThis.__all = []; globalThis.__many = {};
// The engine takes the first visible of all an anchor matches (several alike, or a selector list): one anchor answers [itself],
// `__many` gives a selector several elements.
document.querySelectorAll = (sel) => (sel === "[data-ob-tour]" ? globalThis.__all
  : Object.prototype.hasOwnProperty.call(globalThis.__many, sel) ? globalThis.__many[sel]
  : Object.prototype.hasOwnProperty.call(globalThis.__anchors, sel) && globalThis.__anchors[sel] ? [globalThis.__anchors[sel]] : []);
const docListeners = {}; document.addEventListener = (t, fn) => { (docListeners[t] ||= []).push(fn); }; document.removeEventListener = (t, fn) => { const l = docListeners[t] || []; const i = l.indexOf(fn); if (i >= 0) l.splice(i, 1); };
const winListeners = {}; globalThis.addEventListener = (t, fn) => { (winListeners[t] ||= []).push(fn); }; globalThis.removeEventListener = (t, fn) => { const l = winListeners[t] || []; const i = l.indexOf(fn); if (i >= 0) l.splice(i, 1); };
document.body = { appended: [], appendChild(e) { this.appended.push(e); } };
// Комната со своей прокруткой (#669): что в ней стоит, едет вместе с ней. Плавная прокрутка приходит через 300 мс (`slow` — длинная, до 1,5 с), о каждом сдвиге окно узнаёт в следующем кадре — как в браузере.
const box = (left, top, width, height) => ({ left, top, width, height });
const room = (rect, inside, props = {}) => {
  const at = { left: 0, top: 0 }, fit = (to) => Math.max(0, Math.min(to, el.most));
  const go = (left, top) => {
    const dx = fit(left) - at.left, dy = fit(top) - at.top;
    if (!dx && !dy) return;
    at.left += dx; at.top += dy;
    for (const one of inside) one.rect = { ...one.rect, left: one.rect.left - dx, top: one.rect.top - dy };
    setTimeout(() => (winListeners.scroll || []).forEach((fn) => fn({ target: el })), 16);
  };
  const el = mkEl({ rect, clientLeft: 0, clientTop: 0, clientWidth: rect.width, clientHeight: rect.height, most: 3000, slow: 300, went: [], ...props, css: { overflow: "auto", ...props.css },
    scrollTo({ left, top, behavior }) { el.went.push([behavior, left, top]); if (behavior === "instant") go(left, top); else setTimeout(() => go(left, top), el.slow); } });
  Object.defineProperties(el, { scrollLeft: { get: () => at.left, set: (to) => go(to, at.top) }, scrollTop: { get: () => at.top, set: (to) => go(at.left, to) } });
  for (const one of inside) one.parentElement ||= el;
  return el;
};
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const m = await import(pathToFileURL(process.env.JS_ROOT + "/onboarding.js").href);
const STEPS = () => [{ anchor: "#a", title: "A", body: "<b>a</b>" }, { anchor: "#gone", title: "G" }, { anchor: "#b", title: "B" }, { center: true, title: "C" }];
const LABELS = { back: "Назад", next: "Далее", done: "Готово", skip: "Закрыть" };
const root = () => globalThis.__created.filter((e) => e.tag === "div" && e.className === "ob-root").at(-1);
const part = (sel) => root().q[sel];
let stopped = []; const tours = [];
const reset = () => { for (const t of tours.splice(0)) { try { t.stop(); } catch {} } stopped = []; timers.length = 0; now = 0; localStorage.clear(); globalThis.__created.length = 0; globalThis.__anchors = { "#a": mkEl(), "#b": mkEl() }; globalThis.__all = []; globalThis.__many = {}; document.body.appended.length = 0; for (const k of Object.keys(docListeners)) delete docListeners[k]; for (const k of Object.keys(winListeners)) delete winListeners[k]; globalThis.innerWidth = 1000; globalThis.innerHeight = 800; };
reset();
const tourOf = (steps = STEPS()) => { const t = m.createTour({ steps: () => steps, labels: () => LABELS, onStop: (f) => stopped.push(f) }); tours.push(t); return t; };
// Где стоят рамка и карточка: края рамки и угол карточки, целыми пикселями.
const ring = () => { const s = part(".ob-spot").style, [l, u, w, h] = [s.left, s.top, s.width, s.height].map(parseFloat); return [l, u, l + w, u + h].map(Math.round); };
const card = () => { const s = part(".ob-card").style; return [s.left, s.top].map(parseFloat).map(Math.round); };
const run = (step) => { const t = tourOf([{ anchor: "#a", title: "A", ...step }]); t.start(); return t; };
// Заголовки одной колонки: первый — тот, на котором стоит подсказка.
const heads = (...tops) => { const all = tops.map((top) => mkEl({ rect: box(300, top, 600, 20) })); globalThis.__anchors["#a"] = all[0]; globalThis.__many[".head"] = [...all].reverse(); return all; };
const windowOf = (w, h) => { globalThis.innerWidth = w; globalThis.innerHeight = h; };
const out = {};
"""

PINS = [
    ("live_steps_skip_invisible_anchors", '', '(() => { const t = tourOf(); t.start(); return [t.active(), part(".ob-count").textContent, part(".ob-title").textContent, part(".ob-body").innerHTML]; })()', '[true,"1/3","A","<b>a</b>"]',
     "старт: шаг с отсутствующим якорем выпал (3 из 4), первый шаг на карточке: заголовок, тело, счётчик"),
    ("hidden_ancestor_zero_size_and_visibility_drop_steps", 'globalThis.__anchors["#a"].hiddenAncestor = true; globalThis.__anchors["#b"].rect = { left: 0, top: 0, width: 1, height: 1 };', '(() => { const t = tourOf(); t.start(); const a = part(".ob-count").textContent; t.stop(); globalThis.__anchors["#b"] = mkEl({ visibility: "hidden" }); globalThis.__anchors["#a"] = mkEl(); const t2 = tourOf(); t2.start(); return [a, part(".ob-count").textContent]; })()', '["1/1","1/2"]',
     "якорь под скрытым предком, нулевого размера или visibility:hidden — шаг выпадает; центрированный шаг остаётся всегда"),
    ("no_live_steps_no_tour", 'globalThis.__anchors = {};', '(() => { const t = tourOf([{ anchor: "#zzz", title: "Z" }]); t.start(); return [t.active(), globalThis.__created.length, stopped.length]; })()', '[false,0,0]', "negative: ни одного живого шага — тур не строится и не зовёт onStop"),
    ("navigation_labels_and_bounds", '', '(() => { stopped = []; const t = tourOf(); t.start(); const first = [part(".ob-back").style.visibility, part(".ob-next").innerHTML]; part(".ob-next").listeners.click[0](); const second = [part(".ob-count").textContent, part(".ob-back").style.visibility, part(".ob-title").textContent]; part(".ob-back").listeners.click[0](); part(".ob-back").listeners.click[0](); const back = part(".ob-count").textContent; part(".ob-next").listeners.click[0](); part(".ob-next").listeners.click[0](); const last = [part(".ob-count").textContent, part(".ob-next").textContent]; part(".ob-next").listeners.click[0](); return [...first, ...second, back, ...last, t.active(), stopped]; })()',
     '["hidden","Далее ⟦next⟧","2/3","visible","B","1/3","3/3","Готово",false,[true]]', "«Назад» скрыт на первом, назад за край не уводит, на последнем «Готово», и оно завершает тур с finished=true"),
    ("escape_stops_unfinished_arrows_navigate", '', '(() => { stopped = []; const t = tourOf(); t.start(); const key = docListeners.keydown.at(-1); key({ key: "ArrowRight", stopPropagation() {} }); const a = part(".ob-count").textContent; key({ key: "ArrowLeft", stopPropagation() {} }); const b = part(".ob-count").textContent; let sp = 0; key({ key: "Escape", stopPropagation: () => sp++ }); return [a, b, t.active(), stopped, sp, root().removed]; })()',
     '["2/3","1/3",false,[false],1,true]', "стрелки листают; Escape останавливает с finished=false, гасит событие и снимает корень"),
    ("stop_unhooks_listeners", '', '(() => { const t = tourOf(); t.start(); const before = [docListeners.keydown.length, winListeners.resize.length, winListeners.scroll.length]; t.stop(); return [...before, docListeners.keydown.length, winListeners.resize.length, winListeners.scroll.length]; })()', '[1,1,1,0,0,0]', "стоп снимает слушатели клавиш, resize и scroll"),
    ("stop_ends_the_beat", '', '(() => { const t = tourOf(); t.start(); const on = timers.length; t.stop(); return [on, timers.length]; })()', '[1,0]', "#669: пока тур открыт, место подсказки сверяет один таймер; стоп снимает и его"),
    ("second_tour_replaces_first", '', '(() => { stopped = []; const t1 = tourOf(); t1.start(); const s0 = [...stopped]; const t2 = tourOf(); t2.start(); return [t1.active(), t2.active(), s0, [...stopped]]; })()', '[false,true,[],[false]]', "второй тур останавливает первый (не стопка), первому — finished=false"),
    ("first_visible_of_several_matches",
     'const hid = mkEl({ hiddenAncestor: true }); hid.rect = { left: 10, top: 10, width: 50, height: 20 }; const shown = mkEl(); shown.rect = { left: 300, top: 200, width: 50, height: 20 }; globalThis.__many["[data-t=\\"pick\\"]"] = [hid, shown];',
     '(() => { const t = tourOf([{ anchor: \'[data-t="pick"]\', title: "P" }]); t.start(); return [t.active(), part(".ob-spot").style.left, part(".ob-spot").style.top]; })()',
     '[true,"294px","194px"]',
     "якорь, под которым несколько элементов (панель на каждую ячейку, список селекторов), — первый видимый, а не первый; "
     "negative: скрытый первым не роняет шаг (2026-10-27: на странице машины и в форме ячейки шаги пропадали так)"),
    ("card_beside_a_target_as_tall_as_the_window",
     '',
     '(() => { const t = tourOf([{ anchor: "#a", title: "A" }]); t.start(); const at = (rect) => { globalThis.__anchors["#a"].rect = rect; winListeners.resize[0](); return [...card(), ring()[3]]; };'
     ' return [at({ left: 20, top: 10, width: 300, height: 780 }), at({ left: 640, top: 10, width: 340, height: 780 }), at({ left: 0, top: 0, width: 1000, height: 800 })]; })()',
     '[[340,16,796],[260,16,796],[320,608,594]]',
     "цель высотой с окно (колонка, раздел страницы): ни под, ни над — карточка сбоку, справа, а нет места — слева, у верха цели; "
     "negative: цель во всё окно — карточка внизу, как прежде, а рамка кончается над ней (#669)"),
    ("spot_kept_inside_the_window",
     'globalThis.__anchors["#a"].rect = { left: 990, top: -20, width: 46, height: 128 };',
     '(() => { const t = tourOf([{ anchor: "#a", title: "A" }]); t.start(); const s = part(".ob-spot").style; return [s.left, s.top, s.width, s.height]; })()',
     '["984px","2px","14px","112px"]',
     "кольцо вокруг цели у края окна (вкладки мониторов) не выходит за окно: обрезано по краям"),
    ("card_positioned_below_then_flipped", '', '(() => { const t = tourOf(); t.start(); const below = [part(".ob-spot").style.left, part(".ob-spot").style.top, part(".ob-card").style.top, part(".ob-card").style.width]; globalThis.__anchors["#a"].rect = { left: 100, top: 700, width: 50, height: 20 }; winListeners.resize[0](); return [...below, part(".ob-card").style.top]; })()', '["94px","94px","140px","360px","500px"]',
     "пятно вокруг якоря с отступом 6; карточка под ним; когда снизу не помещается — над ним (700-180-14)"),
    # ── #669: what a step tells about, whole in its ring, and the card never over it ──
    ("block_goes_to_the_next_heading_on_the_screen", 'heads(100, 300, 600);',
     '(() => { run({ until: ".head" }); return ring(); })()', '[294,94,906,294]',
     "#669: подсказка о блоке — в рамке заголовок и всё под ним до следующего заголовка на экране; "
     "negative: порядок разметки не важен — первым в ней стоит самый нижний заголовок"),
    ("last_block_goes_to_the_columns_end", 'const [, last] = heads(100, 300); globalThis.__anchors["#a"] = last; const column = mkEl({ rect: box(300, 0, 600, 500) }); last.parentElement = mkEl({ rect: box(0, 0, 0, 0), css: { display: "contents", overflow: "hidden" }, parentElement: column });',
     '(() => { run({ until: ".head" }); return ring(); })()', '[294,294,906,506]',
     "#669: под последним заголовком — всё до конца колонки; строка не первая: заголовок выше неё конца не даёт; часть без своего бокса (display: contents) — не колонка и ничего не режет"),
    ("empty_block_is_its_heading", 'const [first, , off] = heads(100, 124, 110); off.hiddenAncestor = true;',
     '(() => { run({ until: ".head" }); return ring(); })()', '[294,94,906,126]',
     "#669: место пустое — под заголовком ничего нет, и рамка держит один заголовок целиком; negative: скрытый заголовок блока не кончает"),
    ("ring_holds_what_its_room_shows", 'const [first] = heads(420, 1400); room(box(300, 400, 600, 300), [first], { clientLeft: 1, clientTop: 1, clientWidth: 583, clientHeight: 298 });',
     '(() => { run({ until: ".head" }); tick(1000); const cut = ring(); const el = globalThis.__anchors["#a"]; el.css = { position: "fixed" }; el.offsetParent = null; winListeners.resize[0](); return [cut, ring()[3]]; })()', '[[295,395,890,705],798]',
     "#669: блок длиннее своей комнаты — рамка держит то, что комната показывает, без её полосы прокрутки; negative: закреплённое в окне (position: fixed) комната не режет"),
    ("absolute_is_cut_by_what_holds_it", 'const holder = mkEl({ rect: box(0, 0, 900, 700) }); const near = room(box(100, 100, 100, 50), [], { css: { overflow: "hidden" } }); near.parentElement = holder; globalThis.__anchors["#a"] = mkEl({ rect: box(120, 120, 300, 300), css: { position: "absolute" }, parentElement: near, offsetParent: holder });',
     '(() => { run({}); return ring(); })()', '[114,114,426,426]',
     "#669: блок с position: absolute режет то, что его держит, а не ближайшая комната над ним"),
    ("step_is_brought_into_its_room", 'globalThis.__inside = heads(1000, 1212, 2000); globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside, { css: { "scroll-padding-top": "27px", "scroll-padding-bottom": "8px" } });',
     '(() => { run({ until: ".head" }); const r = globalThis.__room; const first = [ring(), r.scrollTop, [...r.went]]; tick(100); const on = ring(); tick(900); const there = [ring(), r.scrollTop]; return [first, on, there]; })()',
     '[[[294,486,906,698],0,[["smooth",0,508]]],[294,486,906,698],[[294,486,906,698],508]]',
     "#669: подсказка о строке ниже края комнаты — комната едет, пока блок не виден весь, с её полями прокрутки; рамка сразу идёт туда, где блок встанет, и не бегает за прокруткой"),
    ("long_block_stands_from_its_heading", 'globalThis.__inside = heads(1000, 2000); globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside);',
     '(() => { run({ until: ".head" }); tick(1000); return [ring(), globalThis.__room.scrollTop]; })()', '[[294,394,906,706],600]',
     "#669: блок длиннее комнаты — комната стоит у его заголовка, под ним столько полей, сколько входит"),
    ("step_in_sight_moves_nothing", 'globalThis.__inside = heads(420, 520); globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside);',
     '(() => { run({ until: ".head" }); tick(1000); return [ring(), globalThis.__room.scrollTop, globalThis.__room.went]; })()', '[[294,414,906,514],0,[]]',
     "negative: блок виден весь — ничего не прокручено"),
    ("both_rooms_bring_the_step", 'const inside = heads(1500, 3500); const near = room(box(300, 700, 600, 300), inside); globalThis.__near = near; globalThis.__far = room(box(0, 0, 1000, 780), [near, ...inside], { most: 900 });',
     '(() => { run({ until: ".head" }); tick(1000); return [ring(), globalThis.__near.scrollTop, globalThis.__far.scrollTop]; })()', '[[294,474,906,786],800,220]',
     "#669: комната в комнате — каждая едет на сколько надо: ближняя показывает начало длинного блока, дальняя — то, что показывает ближняя, а не весь блок"),
    ("page_itself_is_the_last_room", 'const inside = heads(1500, 1612); inside.forEach((one) => { one.parentElement = document.body; }); document.scrollingElement = room(box(0, 0, 1000, 800), inside);',
     '(() => { try { run({ until: ".head" }); tick(1000); const page = document.scrollingElement, moved = [ring(), page.scrollTop]; tours.at(-1).stop(); const pinned = mkEl({ rect: box(990, 900, 40, 40), css: { position: "fixed" }, offsetParent: null, parentElement: document.body }); globalThis.__anchors["#a"] = pinned; run({}); tick(1000); return [...moved, page.scrollTop, page.went.length]; } finally { delete document.scrollingElement; } })()',
     '[[294,694,906,798],800,800,1]',
     "#669: страница, что едет сама, — последняя комната: блок ниже окна виден; negative: ради закреплённого в окне (язычок у края) страница не едет"),
    ("a_strip_goes_sideways", 'globalThis.__anchors["#a"].rect = box(700, 100, 250, 400); globalThis.__room = room(box(0, 80, 340, 500), [globalThis.__anchors["#a"]]); windowOf(340, 740);',
     '(() => { run({}); tick(1000); return [ring(), globalThis.__room.scrollLeft, globalThis.__room.scrollTop]; })()', '[[84,94,338,506],610,0]',
     "#669: колонка узкого экрана стоит в полосе, что едет вбок, — полоса едет, пока колонка не видна вся"),
    ("next_step_is_brought_whoever_scrolled", 'globalThis.__inside = heads(420, 520, 1500); globalThis.__anchors["#b"] = globalThis.__inside[2]; globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside);',
     '(() => { const t = tourOf([{ anchor: "#a", title: "A" }, { anchor: "#b", title: "B" }]); t.start(); tick(1000); const r = globalThis.__room; r.scrollTop = 40; tick(300); part(".ob-next").listeners.click[0](); tick(1000); return [ring(), r.scrollTop]; })()', '[[294,674,906,706],820]',
     "#669: человек прокрутил комнату, а потом нажал «Дальше» — следующая подсказка снова приходит на вид сама"),
    ("late_answer_is_brought_into_sight", 'globalThis.__inside = heads(420, 520); globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside);',
     '(() => { run({ until: ".head" }); tick(1000); const before = ring(); globalThis.__inside.forEach((one) => { one.rect = { ...one.rect, top: one.rect.top + 700 }; }); tick(250); return [before, ring(), globalThis.__room.scrollTop, globalThis.__room.went]; })()',
     '[[294,414,906,514],[294,606,906,706],508,[["instant",0,508]]]',
     "#669: ответ опоздал — поля над блоком выросли и сдвинули его за край комнаты: через четверть секунды блок снова виден, рамка на нём; возвращает его тур сразу, без езды"),
    ("late_field_grows_the_ring", 'globalThis.__inside = heads(420, 460);',
     '(() => { run({ until: ".head" }); const before = ring(); globalThis.__inside[1].rect = box(300, 560, 600, 20); tick(300); return [before, ring()]; })()', '[[294,414,906,454],[294,414,906,554]]',
     "#669: ответ опоздал — под заголовком появились поля: рамка выросла вместе с блоком, без нажатия"),
    ("person_who_scrolls_keeps_the_place", 'globalThis.__inside = heads(1000, 1212, 2000); globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside);',
     '(() => { run({ until: ".head" }); tick(330); const r = globalThis.__room; r.scrollTop = 560; tick(20); const with_ = ring(); globalThis.__inside.forEach((one) => { one.rect = { ...one.rect, top: one.rect.top + 700 }; }); tick(2000); return [with_, r.scrollTop, r.went.length]; })()',
     '[[294,434,906,646],560,1]',
     "negative: человек прокрутил комнату сам, едва подсказка встала на место, — рамка едет с блоком в следующем кадре, и обратно страницу никто не тянет, даже когда блок сдвинул ответ"),
    ("long_way_is_not_a_scroll_of_the_person", 'globalThis.__inside = heads(9000, 9212); globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside, { most: 20000, slow: 1500 });',
     '(() => { run({ until: ".head" }); tick(1400); const on = ring(); tick(1000); globalThis.__inside.forEach((one) => { one.rect = { ...one.rect, top: one.rect.top + 700 }; }); tick(3000); return [on, ring(), globalThis.__room.scrollTop]; })()',
     '[[294,494,906,706],[294,494,906,706],9200]',
     "#669: до блока далеко, и браузер едет к нему полторы секунды: рамка всё это время там, где блок встанет, и дорогу тур не принимает за прокрутку человека — поздний ответ потом снова приходит на вид"),
    ("window_that_changed_brings_the_step_again", 'globalThis.__inside = heads(420, 520); globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside);',
     '(() => { run({ until: ".head" }); tick(1000); const before = ring(), r = globalThis.__room; windowOf(930, 900); globalThis.__inside.forEach((one) => { one.rect = { ...one.rect, top: one.rect.top + 700 }; }); r.scrollTop = 30; winListeners.resize[0](); const there = [ring(), r.scrollTop]; r.scrollTop = 560; tick(1000); return [before, ...there, r.scrollTop]; })()',
     '[[294,414,906,514],[294,606,906,706],508,560]',
     "#669: окно изменили при открытом туре — страница разложена заново, и комнаты стоят не там, где их оставил тур: подсказка снова приходит на вид; negative: прокрутку человека после этого никто не отменяет"),
    ("other_rooms_are_not_a_scroll_of_the_person", 'globalThis.__inside = heads(1000, 1212); globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside);',
     '(() => { run({ until: ".head" }); tick(2000); const before = ring(); winListeners.resize[0](); tick(100); const inside = globalThis.__inside; inside.forEach((one, i) => { one.parentElement = null; one.rect = box(300, 1000 + 212 * i, 600, 20); }); const next = room(box(300, 500, 600, 250), inside); tick(250); return [before, ring(), next.scrollTop, globalThis.__room.went.length]; })()',
     '[[294,494,906,706],[294,544,906,756],450,1]',
     "#669: после смены окна страница дала блоку другую комнату, уже за событием: её прокрутил не человек, и подсказка приходит на вид в ней"),
    ("persons_place_is_kept_when_the_room_is_drawn_anew", 'globalThis.__inside = heads(1000, 1212); globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside);',
     '(() => { run({ until: ".head" }); tick(2000); globalThis.__room.scrollTop = 560; tick(300); const inside = globalThis.__inside; inside.forEach((one, i) => { one.parentElement = null; one.rect = box(300, 1000 + 212 * i, 600, 20); }); const next = room(box(300, 400, 600, 300), inside); tick(3000); return [next.scrollTop, next.went.length]; })()',
     '[0,0]',
     "negative: человек прокрутил сам, потом страница нарисовала комнату новой — до следующей подсказки тур её не двигает"),
    ("other_room_ends_the_way", 'globalThis.__inside = heads(1000, 1212); globalThis.__room = room(box(300, 400, 600, 300), globalThis.__inside, { slow: 1500 });',
     '(() => { run({ until: ".head" }); tick(500); const inside = globalThis.__inside; inside.forEach((one, i) => { one.parentElement = null; one.rect = box(300, 1000 + 212 * i, 600, 20); }); const next = room(box(300, 500, 600, 250), inside); tick(250); return [ring(), next.scrollTop]; })()',
     '[[294,544,906,756],450]',
     "#669: пока тур ехал к блоку, страница дала ему другую комнату — дороги больше нет, и тур её не ждёт"),
    ("card_goes_beside_and_never_over", '',
     '(() => { const t = run({}); const at = (rect, win, high) => { windowOf(...win); part(".ob-card").offsetHeight = high; globalThis.__anchors["#a"].rect = rect; winListeners.resize[0](); return [ring(), card()]; };'
     ' return [at(box(20, 280, 1240, 430), [1280, 720], 307), at(box(20, 110, 1240, 600), [1280, 720], 166), at(box(308, 381, 40, 116), [340, 740], 388), at(box(8, 80, 324, 400), [340, 740], 459)]; })()',
     '[[[14,274,894,716],[908,286]],[[14,104,1266,528],[460,542]],[[302,414,338,503],[12,12]],[[2,74,338,255],[12,269]]]',
     "#669: карточке нет места ни под, ни над, ни сбоку — рамка уступает ей: снизу, если остаётся половина и больше; справа — на широком окне, где снизу не остаётся и половины; "
     "сверху — у язычка на краю узкого окна; иначе — где остаётся больше"),
    ("end_of_a_long_block_keeps_its_buttons", 'globalThis.__room = room(box(0, 0, 340, 740), [globalThis.__anchors["#a"]]); windowOf(340, 740); globalThis.__anchors["#a"].rect = box(10, 300, 320, 1500);',
     '(() => { run({ end: true }); part(".ob-card").offsetHeight = 267; tick(1000); return [ring(), card(), globalThis.__room.scrollTop]; })()', '[[4,293,336,738],[12,12],1060]',
     "#669: подсказка о кнопках под длинным блоком — виден его конец, карточка встаёт сверху и кнопки не закрывает"),
    ("page_makes_place_for_the_card", 'const it = globalThis.__anchors["#a"]; globalThis.__room = room(box(0, 0, 340, 740), [it]);',
     '(() => { const r = globalThis.__room, it = globalThis.__anchors["#a"]; const at = (rect, win, high, stood, step = {}) => { windowOf(...win); Object.assign(r, { rect: box(0, 0, ...win), clientWidth: win[0], clientHeight: win[1] }); r.scrollTop = stood; it.rect = rect; const t = run(step); part(".ob-card").offsetHeight = high; tick(1000); const said = [ring(), card(), r.scrollTop]; tick(1000); const stays = r.scrollTop === said[2]; t.stop(); return [...said, stays]; };'
     ' return [at(box(8, 200, 324, 498), [340, 740], 459, 0), at(box(8, 300, 324, 200), [340, 740], 459, 0), at(box(8, 40, 324, 498), [340, 740], 267, 500, { end: true }), at(box(8, 310, 324, 430), [340, 740], 287, 0), at(box(100, 100, 600, 600), [1280, 720], 300, 0)]; })()',
     '[[[2,2,338,255],[12,269],200,true],[[2,43,338,255],[12,269],251,true],[[2,293,338,738],[12,12],298,true],[[2,313,338,738],[12,12],0,true],[[94,94,706,706],[720,106],0,true]]',
     "#669: блок виден весь, но карточке нет места ни с одной стороны (окно сузили при открытом туре, «Клиенты» на 340 px) — комната едет, и блок встаёт от своего заголовка, а карточка под ним: раньше она закрывала заголовок; "
     "короткий блок встаёт над карточкой весь; у подсказки о кнопках под блоком место уступает верх; negative: карточка стоит над блоком и начала не закрывает, или место есть сбоку — ничего не прокручено"),
    ("card_and_ring_never_meet", '',
     '(() => { const t = run({}); let seed = 7; const any = (most) => { seed = (seed * 48271) % 2147483647; return Math.round((seed / 2147483647) * most); }; const bad = [];'
     ' for (let i = 0; i < 4000; i += 1) { const w = 340 + any(1200), h = 420 + any(700), high = Math.min(60 + any(420), Math.round(h * .72)); windowOf(w, h); part(".ob-card").offsetHeight = high; const l = any(w - 20), u = any(h - 20); globalThis.__anchors["#a"].rect = box(l, u, 10 + any(w - l - 10), 10 + any(h - u - 10)); winListeners.resize[0]();'
     ' const [a, b, c, d] = ring(), [x, y] = card(), wide = Math.min(360, w - 24), r = globalThis.__anchors["#a"].rect; if (x < 12 || y < 12 || x + wide > w - 12 || y + high > h - 12) bad.push(["out", w, h, high, r, [x, y]]); if (c > a && d > b && x < c && x + wide > a && y < d && y + high > b) bad.push(["over", w, h, high, r]); if (w >= 1160 && (c - a) * (d - b) * 2.1 < r.width * r.height) bad.push(["small", w, h, high, r, [a, b, c, d]]); }'
     ' return [bad.length, bad.slice(0, 2)]; })()', '[0,[]]',
     "#669: 4000 случайных окон, целей и карточек: карточка целиком в окне и ни разу не на рамке; на окне от 1160 px рамка держит не меньше половины цели"),
    ("center_step_positions_middle", '', '(() => { const t = tourOf([{ center: true, title: "C" }]); t.start(); return [part(".ob-spot").classList.has("ob-spot-center"), part(".ob-spot").style.left, part(".ob-card").style.left, part(".ob-card").style.top]; })()', '[true,"500px","320px","310px"]', "центрированный шаг: пятно в центре, карточка посередине"),
    ("rebuild_keeps_index_after_language_switch", '', '(() => { let n = 0; const steps = () => (n++ === 0 ? STEPS() : [{ anchor: "#a", title: "A2" }, { anchor: "#b", title: "B2" }]); const t = m.createTour({ steps, labels: LABELS, onStop() {} }); t.start(); part(".ob-next").listeners.click[0](); const before = part(".ob-title").textContent; let rerender = null; const t2 = m.createTour({ steps: () => [{ anchor: "#a", title: "X", onRender: (_b, api) => { rerender = api.rerender; } }, { anchor: "#b", title: "Y" }], labels: LABELS, onStop() {} }); t2.start(); part(".ob-next").listeners.click[0](); rerender(); return [before, part(".ob-count").textContent, part(".ob-title").textContent]; })()', '["B","2/2","Y"]',
     "пересборка шагов на месте сохраняет индекс"),
    # The words of a language come later than the press that chose it: the tour may be closed by then (#669).
    ("rebuild_after_the_end_draws_nothing", '', '(() => { let rerender = null, asked = 0; const t = m.createTour({ steps: () => { asked += 1; return [{ anchor: "#a", title: "X", onRender: (_b, api) => { rerender = api.rerender; } }]; }, labels: LABELS, onStop() {} }); t.start(); const open = asked; t.stop(); rerender(); return [open, asked, t.active()]; })()',
     '[1,1,false]', "слова языка пришли, когда тур уже закрыли: рисовать нечего, тур не открывается снова и не падает"),
    ("auto_start_after_ready", '', '(() => { let ran = 0; m.autoStartOnce("k", () => now >= 1000, () => ran++); tick(900); const early = ran; tick(400); const readyNow = [ran, localStorage.getItem("caravanTourSeen:k")]; tick(600); return [early, ...readyNow, ran]; })()', '[0,0,"1",1]', "автостарт: опрос готовности раз в 400 мс; флаг записывается сразу при готовности, запуск — после паузы 600 мс"),
    ("auto_start_seen_key_skips", 'localStorage.setItem("caravanTourSeen:k", "1");', '(() => { let ran = 0; m.autoStartOnce("k", () => true, () => ran++); tick(5000); return [ran, docListeners.pointerdown ? docListeners.pointerdown.length : 0]; })()', '[0,0]', "negative: уже виденный ключ — ничего, слушатели не вешаются"),
    ("auto_start_cancelled_by_interaction", '', '(() => { let ran = 0; m.autoStartOnce("k", () => now >= 1000, () => ran++); tick(300); docListeners.pointerdown[0](); tick(3000); return [ran, localStorage.getItem("caravanTourSeen:k"), timers.length]; })()', '[0,"1",0]', "клик до готовности отменяет тур и ЗАПИСЫВАЕТ флаг; таймер снят"),
    ("auto_start_click_in_grace_cancels", '', '(() => { let ran = 0; m.autoStartOnce("k", () => true, () => ran++); tick(400); docListeners.keydown[0](); tick(700); return [ran, localStorage.getItem("caravanTourSeen:k")]; })()', '[0,"1"]', "клавиша в паузе перед запуском тоже отменяет"),
    ("auto_start_timeout", '', '(() => { let ran = 0; m.autoStartOnce("k", () => false, () => ran++, 2000); tick(2500); return [ran, localStorage.getItem("caravanTourSeen:k"), timers.length, (docListeners.pointerdown || []).length]; })()', '[0,null,0,0]', "таймаут без готовности — тихий выход без флага, слушатели сняты"),
    ("mark_tour_seen", '', '(() => { m.markTourSeen("x"); return localStorage.getItem("caravanTourSeen:x"); })()', '"1"', "ручная отметка «тур виден»"),
    ("tour_buttons_click_and_decorate", '', '(() => { const b = mkEl({ dataset: {} }); b.closest = () => b; globalThis.__all = [b]; let clicks = 0; m.initTourButtons({ onClick: () => clicks++, title: () => "Тур" }); const decorated = [b.title, b.attrs["aria-label"], b.classList.has("ob-btn-pulse")]; let prevented = 0; docListeners.click.at(-1)({ target: b, preventDefault: () => prevented++ }); tick(1500); return [...decorated, clicks, prevented, localStorage.getItem("caravanTourBtnUsed"), b.classList.has("ob-btn-pulse")]; })()',
     '["Тур","Тур",true,1,1,"1",false]', "кнопка тура: подпись и пульс до первого использования; клик зовёт onClick, снимает пульс и запоминает"),
    ("tour_buttons_fallback_floating", '', '(() => { m.initTourButtons({ onClick() {}, title: "T" }); tick(4000); const fl = document.body.appended.find((e) => e.className === "ob-btn-float"); return [!!fl, fl?.innerHTML, fl?.attrs["data-ob-tour"]]; })()', '[true,"⟦help⟧",""]', "без кнопки в разметке через 4 с появляется плавающая «?»"),
    ("tour_buttons_no_fallback_when_present", '', '(() => { const b = mkEl({ dataset: {} }); globalThis.__all = [b]; globalThis.__anchors["[data-ob-tour]"] = b; m.initTourButtons({ onClick() {}, title: "T" }); tick(4000); return document.body.appended.filter((e) => e.className === "ob-btn-float").length; })()', '0', "negative: кнопка есть — плавающая не добавляется"),
]


_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 16:
        print(f"js onboarding FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js onboarding: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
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
    path = ROOT / "scripts" / ".probe_js_onboarding.tmp.mjs"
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
        print(f"js onboarding FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("онбординг: движок тура, автостарт, кнопки:")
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
    print(f"js onboarding OK: настоящий модуль в node, {len(PINS)} пинов онбординга значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
