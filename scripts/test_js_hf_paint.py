#!/usr/bin/env python3
"""Snapshot of static/js/hf-paint.js — a container of /hf drawn anew around a field being typed in, by value.

The page rewrites a container whenever its markup changed, and the dock's changes every poll of a running download. A comment
box typed in while that happens must stay the same element — or its caret, its selection, its undo and an input method's
half-made word go — while what is beside it moves on. Pinned on the real module, over a small DOM of this file's own (a tree
of elements and text with the calls the module makes, and a parser for the markup the page writes):

The field and every element it sits in stay the same objects; each takes the attributes the new markup gives it and loses
those it does not; the field keeps its words; everything beside them is the new markup, in its order, the old one gone. When
the new markup has no place for the field, or puts it inside other elements, nothing is written and the answer says so. Only a
field marked `data-hf-keep` is kept; the chain from a node up to a container is null for a node outside it.

Run: python3 scripts/test_js_hf_paint.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const P = await import(pathToFileURL(process.env.JS_ROOT + "/hf-paint.js").href);

// ── a DOM of this file's own ────────────────────────────────────────────────
const VOID = new Set(["input", "br", "img", "hr", "meta", "link"]);
class Node0 {
  constructor(name) { this.nodeName = name; this.parentNode = null; this.childNodes = []; }
  appendChild(node) { return this.insertBefore(node, null); }
  insertBefore(node, ref) {
    if (node.parentNode) node.parentNode.removeChild(node);
    const at = ref ? this.childNodes.indexOf(ref) : this.childNodes.length;
    if (at < 0) throw new Error("insertBefore: the reference is not a child");
    this.childNodes.splice(at, 0, node); node.parentNode = this; return node;
  }
  removeChild(node) {
    const at = this.childNodes.indexOf(node);
    if (at < 0) throw new Error("removeChild: not a child");
    this.childNodes.splice(at, 1); node.parentNode = null; return node;
  }
  contains(node) { for (let at = node; at; at = at.parentNode) if (at === this) return true; return false; }
  querySelector(sel) {
    const wants = [...sel.matchAll(/\[([\w-]+)(?:="([^"]*)")?\]/g)].map((m) => [m[1], m[2]]);
    if (!wants.length || wants.map((w) => `[${w[0]}${w[1] === undefined ? "" : `="${w[1]}"`}]`).join("") !== sel) throw new Error(`a selector this DOM does not read: ${sel}`);
    const walk = (node) => { for (const kid of node.childNodes) { if (kid instanceof El && wants.every(([k, v]) => kid.hasAttribute(k) && (v === undefined || kid.getAttribute(k) === v))) return kid; const deep = walk(kid); if (deep) return deep; } return null; };
    return walk(this);
  }
  get html() { return this.childNodes.map((n) => n.outer).join(""); }
}
class Text0 extends Node0 { constructor(data) { super("#text"); this.data = data; } get outer() { return this.data; } }
class El extends Node0 {
  constructor(tag) { super(tag.toUpperCase()); this.tag = tag; this.attrs = new Map(); }
  hasAttribute(k) { return this.attrs.has(k); }
  getAttribute(k) { return this.attrs.has(k) ? this.attrs.get(k) : null; }
  setAttribute(k, v) { this.attrs.set(k, String(v)); }
  removeAttribute(k) { this.attrs.delete(k); }
  getAttributeNames() { return [...this.attrs.keys()]; }
  get outer() { const a = [...this.attrs].map(([k, v]) => (v === "" ? ` ${k}` : ` ${k}="${v}"`)).join(""); return VOID.has(this.tag) ? `<${this.tag}${a}>` : `<${this.tag}${a}>${this.html}</${this.tag}>`; }
  set innerHTML(markup) { for (const kid of [...this.childNodes]) this.removeChild(kid); parse(markup, this); }
}
class Fragment extends Node0 { constructor() { super("#document-fragment"); } }
// The page's markup: tags with quoted attributes, bare attributes, text, void tags, a textarea's raw words.
function parse(markup, into) {
  const TOKEN = /<\/([a-z0-9]+)\s*>|<([a-z0-9]+)((?:\s+[a-zA-Z_:][-\w:.]*(?:="[^"]*")?)*)\s*\/?>|([^<]+)/g;
  let at = into; let m;
  while ((m = TOKEN.exec(markup))) {
    if (m[1]) { if (at.tag !== m[1]) throw new Error(`</${m[1]}> closes <${at.tag}>`); at = at.parentNode; continue; }
    if (m[4] !== undefined) { at.appendChild(new Text0(m[4])); continue; }
    const el = new El(m[2]);
    for (const a of m[3].matchAll(/([a-zA-Z_:][-\w:.]*)(?:="([^"]*)")?/g)) el.setAttribute(a[1], a[2] ?? "");
    at.appendChild(el);
    if (el.tag === "textarea") { const end = markup.indexOf("</textarea>", TOKEN.lastIndex); el.appendChild(new Text0(markup.slice(TOKEN.lastIndex, end))); TOKEN.lastIndex = end + "</textarea>".length; continue; }
    if (!VOID.has(el.tag)) at = el;
  }
  if (at !== into) throw new Error(`<${at.tag}> left open`);
  return into;
}
const doc = { createElement(tag) { const el = new El(tag); if (tag === "template") { el.content = new Fragment(); Object.defineProperty(el, "innerHTML", { set(v) { parse(v, el.content); } }); } return el; } };
const container = (markup) => parse(markup, new El("div"));
// Every pin builds its own containers: nothing is left between pins to reset.
const reset = () => {};
const keyOf = (field) => `[data-t="${field.getAttribute("data-t")}"][data-t-id="${field.getAttribute("data-t-id")}"]`;

const ROW = (id, { width, state, invalid = "", button, words }) => `<div class="hfp-job" data-t="hf-download-job" data-t-id="${id}"><div class="hfp-job-main">`
  + `<div class="hfp-job-title">a/m</div><span class="hfp-bar"><i style="width:${width}%"></i></span>`
  + `<div class="hfp-comment is-${state}" data-t="hf-download-comment" data-t-id="${id}" data-t-state="${state}"><span class="hfp-comment-mark">✍️</span>`
  + `<textarea class="hfp-comment-input" data-hf-keep data-comment-model="m" data-t="hf-download-comment-input" data-t-id="${id}" rows="1"${invalid}>${words}</textarea>`
  + `${state === "saving" ? '<span class="hfp-comment-state">Saving…</span>' : ""}</div></div>${button}</div>`;
const DOCK = (rows) => `<div class="hfp-dock-bar">⬇ ${rows.length} running</div><div class="hfp-jobs" data-t="hf-downloads">${rows.join("")}</div>`;
"""

BEFORE = dict(width=10, state="kept", button="<button>Cancel</button>", words="old")
AFTER = dict(width=55, state="saving", invalid=' aria-invalid="true"', button="<button>Stop</button>", words="other")

PINS = [
    ("the_field_stays_and_the_rest_is_new", "",
     r"""(() => { const BEFORE = %s, AFTER = %s;
        const el = container(DOCK([ROW("j1", BEFORE), ROW("j2", { ...BEFORE, width: 70 })]));
        const field = el.querySelector('[data-t="hf-download-comment-input"][data-t-id="j1"]'); field.value = "typed, not saved";
        const row = field.parentNode.parentNode.parentNode, main = field.parentNode.parentNode, box = field.parentNode, words = field.childNodes[0];
        const oldBar = main.childNodes[1], oldOther = el.querySelector('[data-t="hf-download-job"][data-t-id="j2"]');
        const next = DOCK([ROW("j1", AFTER), ROW("j2", { ...AFTER, width: 90 })]);
        const wrote = P.HfPaint.around(doc, el, next, field, keyOf(field));
        const same = [el.querySelector('[data-t="hf-download-comment-input"][data-t-id="j1"]') === field, field.parentNode === box, box.parentNode === main, main.parentNode === row,
                      row.parentNode === el.childNodes[1], field.childNodes[0] === words];
        const fresh = [main.childNodes[1] !== oldBar && !el.contains(oldBar), el.querySelector('[data-t="hf-download-job"][data-t-id="j2"]') !== oldOther && !el.contains(oldOther)];
        const expected = DOCK([ROW("j1", { ...AFTER, words: "old" }), ROW("j2", { ...AFTER, width: 90 })]);
        return [wrote, same, fresh, field.value, box.getAttribute("data-t-state"), field.getAttribute("aria-invalid"), el.html === expected]; })()"""
     % (json.dumps(BEFORE), json.dumps(AFTER)),
     json.dumps([True, [True, True, True, True, True, True], [True, True], "typed, not saved", "saving", "true", True]),
     "поле, в котором печатают, и все элементы, в которых оно стоит, остаются теми же объектами — с новыми атрибутами (состояние «сохраняю», отметка отказа); "
     "его слова и напечатанное не трогаются; всё рядом — новая разметка (полоса 55%, другая кнопка, соседняя загрузка), старое ушло; "
     "итог — ровно новая разметка, кроме слов в самом поле"),

    ("attributes_the_new_markup_does_not_give_go", "",
     r"""(() => { const el = container('<div class="a" data-x="1" hidden><textarea data-hf-keep data-t="in" data-t-id="1" aria-invalid="true" rows="1">w</textarea></div>');
        const field = el.querySelector('[data-t="in"][data-t-id="1"]');
        P.HfPaint.around(doc, el, '<div class="b"><textarea data-hf-keep data-t="in" data-t-id="1" rows="2">x</textarea></div>', field, keyOf(field));
        return [el.childNodes[0].getAttributeNames(), el.childNodes[0].getAttribute("class"), field.getAttributeNames(), field.getAttribute("rows")]; })()""",
     json.dumps([["class"], "b", ["data-hf-keep", "data-t", "data-t-id", "rows"], "2"]),
     "атрибуты: каждый элемент цепочки получает ровно атрибуты новой разметки — новые значения ставятся; negative: снятые (hidden, data-x, aria-invalid) уходят"),

    ("siblings_come_in_their_order", "",
     r"""(() => { const el = container('<b>1</b>text<p><i>a</i><textarea data-hf-keep data-t="in" data-t-id="1">w</textarea><i>b</i></p><b>2</b>');
        const field = el.querySelector('[data-t="in"][data-t-id="1"]'); const p = field.parentNode;
        P.HfPaint.around(doc, el, 'one<em>x</em><p><i>c</i><i>d</i><textarea data-hf-keep data-t="in" data-t-id="1">z</textarea></p>tail<b>3</b>', field, keyOf(field));
        return [el.html, el.childNodes[2] === p, p.childNodes[2] === field]; })()""",
     json.dumps(['one<em>x</em><p><i>c</i><i>d</i><textarea data-hf-keep data-t="in" data-t-id="1">w</textarea></p>tail<b>3</b>', True, True]),
     "соседи: новые узлы до и после цепочки встают на свои места по порядку, текст тоже; negative: старых соседей (b, text, i) не остаётся"),

    ("no_place_for_the_field_writes_nothing", "",
     r"""(() => { const BEFORE = %s;
        const el = container(DOCK([ROW("j1", BEFORE), ROW("j2", BEFORE)])); const field = el.querySelector('[data-t="hf-download-comment-input"][data-t-id="j1"]');
        const before = el.html;
        const gone = P.HfPaint.around(doc, el, DOCK([ROW("j2", { ...BEFORE, width: 99 })]), field, keyOf(field)); const afterGone = el.html;
        const moved = P.HfPaint.around(doc, el, '<div class="hfp-jobs"><textarea data-hf-keep data-t="hf-download-comment-input" data-t-id="j1">x</textarea></div>', field, keyOf(field));
        const deeper = P.HfPaint.around(doc, el, DOCK([ROW("j1", BEFORE)]).replace("<textarea", "<span><textarea").replace("</textarea>", "</textarea></span>"), field, keyOf(field));
        const blind = P.HfPaint.around(doc, el, DOCK([ROW("j1", BEFORE)]), field, "");
        const otherTag = P.HfPaint.around(doc, el, DOCK([ROW("j1", BEFORE)]).replace('<div class="hfp-comment ', '<p class="hfp-comment ').replace("</textarea></div>", "</textarea></p>"), field, keyOf(field));
        return [gone, afterGone === before, moved, deeper, blind, otherTag, el.html === before, el.contains(field)]; })()""" % json.dumps(BEFORE),
     json.dumps([False, True, False, False, False, False, True, True]),
     "нет места для поля (его строка ушла) — ничего не пишется, и ответ это говорит: страница ждёт, пока поле отпустят; negative: поле в новой разметке "
     "стоит в других элементах (на другой глубине; на той же глубине, но под другим тегом) или искать его нечем — тоже ничего, контейнер и поле как были"),

    ("only_a_marked_field_is_kept", "",
     r"""(() => { const el = container('<textarea data-hf-keep data-t="a" data-t-id="1"></textarea><textarea data-t="b" data-t-id="1"></textarea><button>x</button>');
        const [kept, plain, button] = el.childNodes;
        return [P.HfPaint.kept(kept), P.HfPaint.kept(plain), P.HfPaint.kept(button), P.HfPaint.kept(null), P.HfPaint.kept({ dataset: {} }), P.HfPaint.KEEP]; })()""",
     json.dumps([True, False, False, False, False, "data-hf-keep"]),
     "держится только поле с data-hf-keep; negative: обычное поле, кнопка, ничто и не-элемент — нет"),

    ("the_chain_ends_at_its_container", "",
     r"""(() => { const el = container('<div><p><textarea data-hf-keep data-t="a" data-t-id="1"></textarea></p></div>'); const other = container("<div></div>");
        const field = el.querySelector('[data-t="a"][data-t-id="1"]');
        return [P.HfPaint.chain(field, el).map((n) => n.nodeName), P.HfPaint.chain(field, other), P.HfPaint.chain(el, el)]; })()""",
     json.dumps([["DIV", "P", "TEXTAREA"], None, None]),
     "цепочка: от элемента под контейнером вниз до поля, внешний первым; negative: поле вне контейнера и сам контейнер — цепочки нет"),
]


if __name__ == "__main__":
    sys.exit(run("js hf-paint", ".probe_js_hf_paint.tmp.mjs", PREAMBLE, PINS))
