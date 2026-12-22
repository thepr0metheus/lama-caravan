#!/usr/bin/env python3
"""Value snapshot: the caravan's parts (static/js/ui-parts.js), step 0 of the screens' redesign.

Every screen draws its buttons, switches, choices, badges, status bands, rows, meters, lanes, tabs, addresses and window
frames through these classes, so their markup and accessibility are pinned here by value: the classes each kind wears, the
attributes a reader and a test find them by, the words escaped, and the refusals — a kind the part does not know, an icon
with no label, a part with no words. A meter with no known total draws no bar (an empty bar would read as a free card),
and its segments never add up past the whole. A lane of the memory map (variant В) draws by the same shares: a block
carries its words only while it is wide enough, is a button only when it chooses something, and says which one is chosen.

Run: python3 scripts/test_js_ui_parts.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from _css_rules import CssRules
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const P = await import(pathToFileURL(process.env.JS_ROOT + "/ui-parts.js").href);
const out = {};
// No refusal is said in words, so a pin that wanted one reads FAIL rather than crashing on a null.
const err = (fn) => { try { fn(); return "(no refusal)"; } catch (e) { return String(e.message); } };

out.button = {
  plain: new P.Button({ text: "Open all settings…" }).html(),
  main: new P.Button({ kind: "main", text: "Add model", icon: "plus", attrs: 'data-x="1"' }).html(),
  halt: new P.Button({ kind: "halt", text: "Stop" }).html(),
  icon: new P.Button({ kind: "icon", icon: "more", label: "More actions" }).html(),
  off: new P.Button({ text: "Delete <all>", disabled: true, title: "only a stopped \"cell\"" }).html(),
  quiet: new P.Button({ kind: "quiet", text: "Log" }).html(),
  danger: new P.Button({ kind: "danger", text: "Delete…" }).html(),
  submit: new P.Button({ kind: "main", text: "Add comment", submit: true, disabled: true }).html(),
  noKind: err(() => new P.Button({ kind: "ghost", text: "x" })),
  noLabel: err(() => new P.Button({ kind: "icon", icon: "more" })),
  noText: err(() => new P.Button({ kind: "plain" }))
};
out.switch = {
  off: new P.Switch({ label: "Cell gemma" }).html(),
  busy: new P.Switch({ label: "Cell Hermes", on: true, busy: true, title: "Starting…", attrs: "data-s", disabled: true }).html(),
  noLabel: err(() => new P.Switch({}))
};
out.seg = new P.Seg({ label: "State", options: [{ text: "All", count: 28, on: true, attrs: "data-a" }, { text: "Running", count: 0 }, { text: "<b>" }] }).html();
out.segNoLabel = err(() => new P.Seg({ options: [] }));
out.pill = [new P.Pill({ text: "Chat", count: 15, on: true }).html(), new P.Pill({ text: "Voice" }).html(), err(() => new P.Pill({}))];
out.badge = [new P.Badge({ text: "autostart" }).html(), new P.Badge({ tone: "good", text: "on", title: "a \"b\"" }).html(),
             err(() => new P.Badge({ tone: "green", text: "x" })), err(() => new P.Badge({ tone: "bad" }))];
out.band = {
  idle: new P.Band({ title: "Stopped", sub: "the cards are free" }).html(),
  good: new P.Band({ tone: "good", title: "Running <1>", sub: '<span data-live>6.1 t/s</span>', action: "<button>Stop</button>", attrs: 'data-t="b"' }).html(),
  bare: new P.Band({ tone: "bad", title: "Failed" }).html(),
  noTone: err(() => new P.Band({ tone: "red", title: "x" })),
  noTitle: err(() => new P.Band({ tone: "good" })),
  // Issue #97: a part of the words in an element of its own (the name a machine's head cuts) — the caller's markup; the title is still required.
  marked: new P.Band({ tone: "busy", title: "Starting <x>", titleHtml: 'Starting <span class="n">&lt;x&gt;</span>' }).html(),
  markedNoTitle: err(() => new P.Band({ tone: "busy", titleHtml: "<b>x</b>" }))
};
out.bandInline = new P.Band({ tone: "good", title: "Cells running: 1 of 28", inline: true, attrs: 'data-t="h"' }).html();
const lane = (o) => new P.Lane(Object.assign({ label: "GPU 1" }, o));
out.lane = {
  html: lane({ side: "RTX 5090 · 31.8 GB", free: "9.1 GB free", total: 32,
               blocks: [{ value: 1, kind: "other", name: "Xorg", figure: "1.0 GB", title: "Xorg · 1.0 GB" },
                        { value: 16, series: 2, name: "Hermes", figure: "16.0 GB", title: "Hermes — click to choose", pick: 'data-machine-pick="c22020"', on: true },
                        { value: 8, series: 3, name: "gemma", figure: "8.0 GB", title: "t", pick: 'data-machine-pick="c22007"' }] }).html(),
  narrow: lane({ total: 100, blocks: [{ value: 11.99, series: 1, name: "n", figure: "f", title: "t", pick: "data-p" },
                                      { value: 12, kind: "estimate", name: "would go", figure: "≈9.0 GB" }] }).html(),
  // A plan's piece wears the colour of the assembly it stands for (issue #185); one of nobody's — no assembly named — stays the accent's.
  plan: lane({ total: 100, blocks: [{ value: 12, kind: "estimate", series: 2, name: "would go", figure: "≈9.0 GB" },
                                    { value: 6, kind: "estimate-cache", series: 2, name: "cache", figure: "≈2.0 GB" },
                                    { value: 5, kind: "estimate", name: "nobody's", figure: "≈1.0 GB" }] }).html(),
  // A cell's RAM that is not its weights (issue #175) wears its own colour hatched: the hatch is a class beside the
  // series' colour, on the button of a running cell and on a plain piece alike.
  service: lane({ total: 100, blocks: [{ value: 30, kind: "service", series: 3, name: "gemma", figure: "5.0 GB", title: "t", pick: "data-g", owner: "c22010" },
                                  { value: 20, kind: "service", series: 1, name: "alpha", figure: "3.0 GB", title: "u" }] }).html(),
  clamp: lane({ total: 10, blocks: [{ value: 8, name: "a" }, { value: 8, series: 2, name: "b" }, { value: 1, name: "c" }] }).html(),
  noBar: lane({ total: null, foot: "the scout does not report this card's memory", blocks: [{ value: 5 }] }).html(),
  bare: lane({}).html(),
  // On a rack: one thin row, its bar's share of the row, its blocks' figures by that share, and the line that sews a cell's pieces together.
  rack: lane({ side: "RTX 3090", free: "6.2 free", total: 100, rack: { bar: 75, slots: 2 },
               blocks: [{ value: 15, series: 2, name: ":1 small", figure: "15 GB", short: "15", title: "t", pick: "data-a", owner: "1" }, { value: 17, series: 3, name: ":2 mid", figure: "17 GB", short: "17", title: "u", pick: "data-b", owner: "2" },
                        { value: 30, series: 4, name: ":3 wide", figure: "30 GB", short: "30", title: "w", pick: "data-c", owner: "3" },
                        { value: 10, kind: "other", name: "Xorg", short: "Xorg", figure: "20", title: "v" }, { value: 22, kind: "other", name: "the system", short: "system", figure: "20", title: "v" },
                        { value: 6, kind: "estimate", name: "would go", figure: "≈6 GB", short: "≈6", owner: "4" }],
               links: [{ slot: 0, up: false, down: true, here: true, from: 69, owner: "3", shown: true, series: 3 }, { slot: 1, up: true, down: true, here: false, from: 0, owner: "4", kind: "estimate" }] }).html(),
  // The share of the lane a block says after its figure (issue #522): from 40% of the row, by Lane.ROOM.share; narrower, in its hover only.
  // The row's bar is the whole row here, so a block's value is its room.
  share: lane({ total: 200, rack: { bar: 100, slots: 0 },
                blocks: [{ value: 100, series: 2, name: "a", figure: "42 GB", short: "42", title: "ta", pick: "data-a", owner: "a" },
                         { value: 80, series: 3, name: "b", figure: "30 GB", short: "30", title: "tb", pick: "data-b", owner: "b" },
                         { value: 11.6, series: 4, name: "c", figure: "9 GB", short: "9", title: "tc", pick: "data-c", owner: "c" },
                         { value: 4, kind: "other", name: "the system", short: "system", figure: "4 GB", title: "ts" },
                         { value: 0.3, series: 5, name: "e", figure: "0.1 GB", short: "0.1", title: "te", pick: "data-e", owner: "e" }] }).html(),
  shareEdge: [79.9, 80, 80.1].map((value) => lane({ total: 200, rack: { bar: 100, slots: 0 }, blocks: [{ value, series: 2, name: "a", figure: "42 GB", short: "42", title: "t" }] }).html()),
  // The share of a block that holds only a part of the row: the room is the block's share of the lane times the bar's share of the row.
  shareBar: lane({ total: 100, rack: { bar: 60, slots: 0 }, blocks: [{ value: 70, series: 2, name: "a", figure: "70 GB", short: "70", title: "t" }, { value: 20, series: 3, name: "b", figure: "20 GB", short: "20", title: "u" }] }).html(),
  // A plan's piece says its share too, and a piece with no words of the caller's says the share alone in its hover.
  shareBare: lane({ total: 100, rack: { bar: 100, slots: 0 }, blocks: [{ value: 50, kind: "estimate", series: 2, name: "p", figure: "≈50 GB", short: "≈50" }, { value: 20, series: 3 }] }).html(),
  // No whole, no bar, no block: nothing says a share, and nothing says a dash or a zero in its place.
  shareNoWhole: [null, 0, -5, "x", undefined].map((total) => lane({ total, rack: { bar: 100, slots: 0 }, blocks: [{ value: 5, series: 2, name: "a", figure: "5 GB", short: "5", title: "t" }] }).html()),
  shareZero: lane({ total: 100, rack: { bar: 100, slots: 0 }, blocks: [{ value: 0, series: 2, name: "z", figure: "0 GB", short: "0", title: "t" }, { value: 50, series: 3, name: "a", figure: "5 GB", short: "5", title: "u" }] }).html(),
  shareWords: [P.Lane.inner({ figure: "42 GB", short: "42" }, 100, 100, "34%"), P.Lane.inner({ figure: "42 GB", short: "42" }, 100, 100, ""), P.Lane.inner({ figure: "42 GB", short: "42" }, 100, 100),
               P.Lane.inner({ figure: "", short: "" }, 100, 100, "34%"), P.Lane.inner({ figure: "42 GB", short: "42", name: "n" }, 100, null, "34%"),
               P.Lane.hover({ title: "t" }, "34%"), P.Lane.hover({ title: "t" }, ""), P.Lane.hover({}, "34%"), P.Lane.hover({}, ""), P.Lane.hover({ title: "t" })],
  shareCut: P.Meter.cut(200, [{ value: 68 }, { value: 0.5 }, { value: 0 }, { value: 300 }]).map((c) => [c.width, c.share]),
  metrics: lane({ total: 10, rack: { bar: 50, slots: 0 }, metrics: [
    { word: "34%", cls: "is-load", attrs: 'data-a="1"', valAttrs: 'data-v="1"', sparkAttrs: 'data-s="1"' }, {} ] }).html(),
  heads: P.Lane.heads(["LOAD", "<M>"]),
  pic: [lane({ pic: "<i>p</i>" }).html(), lane({ pic: "<i>p</i>", total: 1, rack: { bar: 50, slots: 0 } }).html()],
  groupCards: [4, 2, null, null].map((labelSeries, i) => {
    const props = { labelSeries, badge: i < 3 ? "<On demand>" : "", rack: { bar: 50, slots: 0 } };
    return { html: lane(props).html(), key: P.Lane.captionKey(props) };
  }),
  // The room's words short, its hover whole (issue #153); no words — no room, its hover alone is not drawn.
  room: [lane({ free: "≈4.0 left", freeTitle: "≈4.0 GB will be left after the start" }).html(),
         lane({ free: "6.2 free", freeTitle: "6.2 GB free now", total: 1, rack: { bar: 50, slots: 0 } }).html(), lane({ freeTitle: "x" }).html()],
  rackBlind:lane({ total: null, foot: "no size", rack: { bar: 100, slots: 1 }, links: [{ slot: 0, up: true, down: true, here: true, from: 0, series: 2 }] }).html(),
  linkBad: err(() => lane({ total: 1, rack: {}, links: [{ slot: 0, kind: "ghost" }] }).html()),
  badSeries: err(() => lane({ total: 1, blocks: [{ value: 1, series: 9 }] }).html()),
  badKind: err(() => lane({ total: 1, blocks: [{ value: 1, kind: "ghost" }] }).html()),
  noLabel: err(() => new P.Lane({}))
};
// The list beside a rack: each holder once, a cell's row a button that chooses it, tied to its blocks by its owner.
out.legend = {
  rows: new P.RackLegend({ empty: "none", rows: [
    { name: "new <one>", figure: "≈49.9 GB", where: "GPU 0–5 + RAM", owner: "9", title: "t", kind: "estimate", pick: "data-p" },
    { name: "Hermes", figure: "64.0 GB", where: "GPU 1–4", owner: "8", title: "u", series: 3, on: true, pick: "data-q" },
    { name: "Xorg", figure: "1.0 GB", where: "GPU 0", title: "v", kind: "other", attrs: "data-r" }] }).html(),
  empty: new P.RackLegend({ empty: "Nothing <holds>" }).html(),
  // A head of the figures' column, as it was handed until issue #92: the list draws none — a figure says its unit right after its name.
  headed: new P.RackLegend({ heads: ["GB"], rows: [{ name: "n", figure: "1.0 GB", where: "RAM", doing: "38", owner: "9", series: 2, pick: "data-p" }] }).html(),
  bad: err(() => new P.RackLegend({ rows: [{ name: "n", series: 9 }] }).html()),
  // A row that opens (the owner's choice Б, 2026-11-08), one that stands, a group's caption, a folding one, and the words of a group with none.
  opens: new P.RackLegend({ attrs: "data-list", rows: [
    { key: "cell:c1", name: "c1 · Q5", figure: "≈8.2", where: "GPU 0", doing: "stopped", owner: "c1", idle: true, pick: "data-p", more: "<i>more</i>", moreAttrs: "data-m", open: true },
    { name: "n2", figure: "1.0", where: "RAM", doing: "38", owner: "c2", series: 2, pick: "data-q", more: "<i>two</i>", moreAttrs: "data-m2" },
    { caption: { key: "picked", title: "Model <x>", words: "· its cells", attrs: "data-cap" } },
    { caption: { key: "outside", words: "Outside · 1", toggle: false, attrs: "data-fold" } },
    { name: "c3 · whisper", owner: "c3", idle: true, pick: "data-z", more: "", hidden: true, itemAttrs: "data-folded" },
    { key: "note:empty", note: "Nothing <here>" }] }).html(),
  keys: [{ key: "k" }, { caption: { key: "picked" } }, { owner: "c9" }, { name: "Xorg" }].map((r) => P.RackLegend.keyOf(r)),
  // A cell that answers a request now (the owner's pick B, 2026-11-08): the ring's class and the line under its row; one that answers none.
  calls: new P.RackLegend({ rows: [
    { name: "Qwen", figure: "71.0", owner: "c5", series: 1, pick: "data-p", more: "<i>m</i>", moreAttrs: "data-m",
      call: { on: true, words: "2 requests · 1 waiting · <42> t/s", hint: "Slots 4 <&>" }, callAttrs: "data-c" },
    { name: "gemma", figure: "6.2", owner: "c6", series: 2, pick: "data-q", call: { on: false, words: "" }, callAttrs: "data-d" },
    { name: "Xorg", figure: "1.0", kind: "other", attrs: "data-r" }] }).html(),
  // Items of the caller's own (issue #455, the on-demand groups in the list): its markup standing for no row, with its sum, and its own classes; a
  // row with its line under it, before the line of its calls; a caption and the words of a group draw no line under them.
  own: new P.RackLegend({ rows: [
    { key: "od:g1", html: '<div class="top">Head <b>x</b></div>', itemCls: "sec sec--top", itemAttrs: "data-sec" },
    { key: "od:g1:c1", name: "c1", owner: "c1", idle: true, pick: "data-p", under: '<div class="line">stands</div>', itemCls: "sec sec--in",
      call: { on: false, words: "" }, callAttrs: "data-c" },
    { caption: { key: "running", words: "Running" }, under: "<i>no</i>" },
    { key: "note:x", note: "n", under: "<i>no</i>" }] }).html(),
  sums: [P.RackLegend.sum("<p>a</p>"), P.RackLegend.sum("<p>a</p>"), P.RackLegend.sum("<p>b</p>"), P.RackLegend.sum("")],
  ownSum: P.RackLegend.sum('<div class="top">Head <b>x</b></div>'),
  plain: [{ name: "r" }, { caption: { key: "c" } }, { note: "" }, { key: "k", html: "" }].map((r) => P.RackLegend.plain(r)),
};

out.cut = [P.Meter.cut(10, [{ value: 4 }, { value: 0 }, { value: 8 }]).map((c) => c.width), P.Meter.cut(0, [{ value: 1 }]), P.Meter.cut("x", [])];
out.row = {
  open: new P.Row({ state: "<i>s</i>", title: "Hermes-4-70B", facts: "LLM · llama.cpp", value: "≈ 39,6 ГБ", note: "part goes to RAM",
                    tail: "<em>t</em>", live: true, open: 'data-open="c22020"', label: "Open the cell", attrs: 'data-t="r"', cols: "48px 1fr" }).html(),
  plain: new P.Row({ title: "large-v3-turbo", note: "not measured" }).html(),
  tip: new P.Row({ title: "llama.cpp", value: "on 1 of 2 machines", valueTitle: "Stands on: Box A\nNot on: Box B", attrs: 'title="The engine\'s note"' }).html(),
  warn: new P.Row({ title: "x", note: "will not fit", noteTone: "busy" }).html(),
  noNote: err(() => new P.Row({ title: "x", noteTone: "warn" })),
  noLabel: err(() => new P.Row({ title: "x", open: "data-o" })),
  noTitle: err(() => new P.Row({}))
};
const meter = (o) => new P.Meter(Object.assign({ label: "GPU 0" }, o));
out.meter = {
  parts: meter({ value: "12,0", unit: "of 24,0 GB", total: 24, side: "51 °C", foot: "held by Hermes",
                 parts: [{ value: 6, series: 1, title: "Hermes" }, { value: 3, series: 2 }, { value: 1.2, kind: "other" },
                          { value: 1.2, kind: "service", series: 4, title: "gemma · not weights" }, { value: 2.4, kind: "estimate", title: "would go" }] }).segments(),
  clamp: meter({ total: 10, parts: [{ value: 6 }, { value: 6, series: 3 }, { value: 2 }] }).segments(),
  skip: meter({ total: 10, parts: [{ value: 0 }, { value: -2 }, { value: "x" }, { value: 5 }] }).segments(),
  unknown: meter({ total: null, parts: [{ value: 5 }] }).segments(),
  zero: meter({ total: 0, parts: [{ value: 5 }] }).segments(),
  html: meter({ value: "12,0", unit: "of 24,0 GB", total: 24, parts: [{ value: 6, title: "Hermes" }] }).html(),
  noBar: meter({ value: "—", foot: "the scout does not report it", total: null }).html(),
  bare: meter({ tile: false }).html(),
  badSeries: err(() => meter({ total: 1, parts: [{ value: 1, series: 7 }] }).segments()),
  badKind: err(() => meter({ total: 1, parts: [{ value: 1, kind: "ghost" }] }).segments()),
  noLabel: err(() => new P.Meter({}))
};
out.tabs = [new P.Tabs({ label: "Machine", cls: "ui-win-tabs", tabs: [{ text: "Cells", count: 28, on: true, attrs: 'data-tab="cells"' }, { text: "Disk", count: "" }] }).html(),
            err(() => new P.Tabs({ tabs: [] }))];
out.strip = {
  full: new P.Strip({ key: "machine-models", cls: "machine-models-strip", attrs: 'data-t="machine-models-strip"', body: "<pills>" }).html(),
  bare: new P.Strip({ key: "k" }).html(),
  noKey: err(() => new P.Strip({ body: "<pills>" }))
};
out.addr = [new P.Addr({ text: "10.0.0.5", label: "Copy the address", attrs: 'data-copy="1"' }).html(), err(() => new P.Addr({}))];
out.frame = {
  full: new P.Frame({ title: "Hermes <4>", facts: "chat · llama.cpp", addr: "<a1>", tools: "<b1>", band: "<band>", tabs: "<tabs>", body: "<body>", foot: "", label: "Cell window", attrs: 'data-t="w"' }).html(),
  noFoot: new P.Frame({ title: "Machine", tag: "div" }).html(),
  marked: new P.Frame({ title: "llama.cpp", mark: "🦙", facts: "LLM", about: "<note>", tag: "div" }).html(),
  unmarked: new P.Frame({ title: "llama.cpp", mark: "", about: "", tag: "div" }).html(),
  noTag: err(() => new P.Frame({ title: "x", tag: "aside" })),
  noTitle: err(() => new P.Frame({}))
};
out.icon = [P.Icon.svg("close", 12), err(() => P.Icon.svg("gear"))];
out.menu = {
  full: new P.Menu({ label: "Machine <actions>", attrs: 'data-t="m"', items: [{ text: "Reboot…", attrs: 'data-reboot-host="box"', title: 'a "b"' }, "-",
                                                                 { text: "Power off…", danger: true, disabled: true }] }).html(),
  empty: new P.Menu({ label: "x" }).html(),
  choice: new P.Menu({ label: "Group GPU 1", open: true, error: "shelf <full>", note: "No other <cells>",
    items: [{ text: "Assembly <A>", label: "Assembly <A> on GPU 1", detail: "needs <more>", disabled: true }] }).html(),
  over: new P.Menu({ label: "Engine", over: true, toggle: 'data-t="acts" data-t-id="zeta"', items: [{ text: "On <params>", href: "/params?engine=a&b", mark: "<svg>", attrs: 'data-t="go"' },
    { text: "Block", attrs: 'data-t="block"' }] }).html(),
  noLabel: err(() => new P.Menu({ items: [] })),
  noWords: err(() => new P.Menu({ label: "x", items: [{ attrs: "data-x" }] })),
};
out.page = {
  html: new P.Frame({ kind: "page", tag: "div", title: "Box <A>", facts: "host", band: "<band>", body: "<map>" }).html(),
  noKind: err(() => new P.Frame({ kind: "sheet", title: "x" })),
};
// Every word a part writes, hostile: each must come out escaped, in every slot.
const H = '<x&"y">';
out.escaped = {
  seg: new P.Seg({ label: H, options: [{ text: H, count: H }] }).html(),
  pill: new P.Pill({ text: H, count: H }).html(),
  badge: new P.Badge({ text: H, title: H }).html(),
  row: new P.Row({ title: H, facts: H, value: H, note: H, open: "data-o", label: H }).html(),
  meter: new P.Meter({ label: H, side: H, value: H, unit: H, foot: H, total: 10, parts: [{ value: 1, title: H }] }).html(),
  tabs: new P.Tabs({ label: H, tabs: [{ text: H, count: H }] }).html(),
  strip: new P.Strip({ key: H }).html(),
  addr: new P.Addr({ text: H, label: H }).html(),
  frame: new P.Frame({ title: H, facts: H, label: H, mark: H }).html(),
  lane: new P.Lane({ label: H, side: H, free: H, freeTitle: H, foot: H, total: 10, blocks: [{ value: 5, name: H, figure: H, title: H, pick: "data-p" }] }).html()
};
""" + emit("out")


class StripLook:
    """What ui.css says of a strip (issue #115), read by value: one row that never wraps and never grows a scrollbar — so it is one height
    whatever its words —, scrolls sideways inside its place, and fades an edge only while more lies past it. The fades are a scroll-driven
    animation, so they live inside `@supports (animation-timeline: scroll())`: a browser without such timelines would run the animation once
    on the clock and stand at its end — the left edge faded on a strip never scrolled. Registered at 0px, the fade widths of a strip whose
    parts all fit (no scroll, so no timeline) draw no fade."""

    TIMELINE = "(animation-timeline: scroll())"

    @staticmethod
    def merged(css, selector):
        said = {}
        for sel, decl in CssRules.rules(css):
            if sel == selector:
                said.update(decl)
        return said

    @classmethod
    def problems(cls, css):
        rest, blocks = CssRules.split(css, at="supports")
        strip = cls.merged(rest, ".ui-strip")
        fade = cls.merged("\n".join(text for query, text in blocks if query == cls.TIMELINE), ".ui-strip")
        bad = []
        if strip.get("flex-wrap") != "nowrap" or strip.get("display") != "flex":
            bad.append("a strip wraps: .ui-strip needs display: flex and flex-wrap: nowrap — one row, one height in every language")
        if strip.get("overflow-x") != "auto" or strip.get("overflow-y") != "hidden" or strip.get("min-width") != "0":
            bad.append("a strip does not scroll inside its place: .ui-strip needs overflow-x: auto, overflow-y: hidden and min-width: 0 — "
                       "else its parts push the page sideways")
        if strip.get("scrollbar-width") != "none" or cls.merged(rest, ".ui-strip::-webkit-scrollbar").get("display") != "none":
            bad.append("a strip grows a scrollbar: a classic one adds its height under the row while the parts overflow — scrollbar-width: none "
                       "and ::-webkit-scrollbar { display: none }")
        if strip.get("overscroll-behavior-x") != "contain":
            bad.append("a sideways swipe at a strip's end turns the page back: .ui-strip needs overscroll-behavior-x: contain")
        if cls.merged(rest, ".ui-strip > *").get("flex") != "none":
            bad.append("the parts of a strip shrink to fit and their words wrap: .ui-strip > * needs flex: none")
        if any(key in strip for key in ("mask-image", "animation", "animation-timeline")):
            bad.append("a strip's fade stands outside @supports (animation-timeline: scroll()): a browser without scroll timelines would fade "
                       "its left edge at rest")
        mask = fade.get("mask-image", "")
        if "var(--strip-back)" not in mask or "calc(100% - var(--strip-more))" not in mask:
            bad.append("a strip's edges do not fade by its scroll: the mask needs var(--strip-back) at the left and var(--strip-more) at the right")
        if fade.get("animation-timeline") != "scroll(self inline), scroll(self inline)" or "ui-strip-back" not in fade.get("animation", "") \
                or "ui-strip-more" not in fade.get("animation", ""):
            bad.append("a strip's fades do not follow its own scroll: animation ui-strip-back, ui-strip-more on scroll(self inline)")
        if fade.get("animation-range") != "0 18px, calc(100% - 18px) 100%":
            bad.append("a strip's fades do not come in over the first 18px scrolled and go over the last 18px (animation-range)")
        for name in ("--strip-back", "--strip-more"):
            said = cls.merged(rest, f"@property {name}")
            if said.get("initial-value") != "0px" or said.get("inherits") != "false":
                bad.append(f"{name} is not registered at 0px: a strip whose parts all fit (no timeline) would draw a fade, or none could be animated")
        return bad


class PlanLook:
    """What ui.css says of a plan's piece on a lane (issue #185), read by value: the piece is dashed AND striped in the colour of the
    assembly it stands for, so a lane says whose memory a plan is before that cell holds any. That colour travels in one variable,
    `--lane-blk`: the block's own rule holds the first series, a series' rule names another, and a dashed piece — which would otherwise
    wear the accent — takes the same variable, so a series' rule has to outrank it: two class names, or the plan is hatched in the accent
    and the lane keeps saying nothing about whose memory it is."""

    SERIES = range(1, 7)

    @classmethod
    def problems(cls, css):
        blk = StripLook.merged(css, ".ui-lane-blk")
        est = StripLook.merged(css, ".ui-lane-blk--estimate")
        cache = StripLook.merged(css, ".ui-lane-blk--estimate-cache")
        bad = []
        if blk.get("--lane-blk") != "var(--ui-series-1)" or blk.get("background") != "var(--lane-blk)":
            bad.append("a lane block's colour is not one variable: .ui-lane-blk needs --lane-blk: var(--ui-series-1) and background: var(--lane-blk) "
                       "— a running cell's block and a plan of the same cell are hatched in one colour, so it lives in one place")
        for n in cls.SERIES:
            said = StripLook.merged(css, f".ui-lane-blk.ui-lane-blk--s{n}")
            if said.get("--lane-blk") != f"var(--ui-series-{n})":
                bad.append(f"a piece of series {n} names no colour, or not by two class names: .ui-lane-blk.ui-lane-blk--s{n} needs "
                           f"--lane-blk: var(--ui-series-{n}) — one class name loses to the accent a dashed piece takes for itself, "
                           f"and the plan of that series is hatched in the accent")
            if "background" in said:
                bad.append(f"a piece of series {n} fills itself solid where it is named: .ui-lane-blk.ui-lane-blk--s{n} declares background — "
                           f"the fill belongs to .ui-lane-blk, or a plan of that series is drawn as a block that already holds its memory")
        for sel, look in ((".ui-lane-blk--estimate", est), (".ui-lane-blk--estimate-cache", cache)):
            if look.get("--lane-blk") != "var(--ui-act)":
                bad.append(f"{sel} does not hatch a plan of nobody's in the accent: --lane-blk: var(--ui-act) — a piece that names no assembly "
                           f"invents itself a colour")
            image = look.get("background-image", "")
            if "repeating-linear-gradient" not in image:
                bad.append(f"{sel} is a flat wash, not stripes: background-image of repeating-linear-gradient "
                           f"(issue #185: «уже хотел чтобы полосатой частью заштриховывалось в нужном цвете та часть куда "
                           f"планируем запустить модель»)")
            elif "var(--lane-blk)" not in image:
                bad.append(f"{sel} stripes itself in another colour than it dashes and washes: background-image of var(--lane-blk) — "
                           f"the lane would hatch the plan of one assembly in the colour of another")
            if "var(--lane-blk)" not in look.get("border", ""):
                bad.append(f"{sel} dashes in another colour than it stripes: border of var(--lane-blk) — two colours on one plan")
            if "var(--lane-blk)" not in look.get("background", ""):
                bad.append(f"{sel} washes its place in another colour than it stripes it: background of color-mix(...) in var(--lane-blk)")
        if "12%" not in est.get("background", "") or "12%" in cache.get("background", ""):
            bad.append("the paler dashes of a plan's cache are as loud as its weights: 12% wash for the piece, less for its cache")
        return bad


def main():
    rules = CssRules.rules((ROOT / "static/css/ui.css").read_text())
    check(any(selector == ".ui-legend > *" and values.get("flex") == "none" for selector, values in rules),
          "rack legend rows never shrink in the scrolling frame, including its headings")
    print("лента (ui.css .ui-strip, issue #115):")
    ui_css = (ROOT / "static/css/ui.css").read_text(encoding="utf-8")
    found = StripLook.problems(ui_css)
    check(not found, "лента — один ряд без переноса и без полосы прокрутки, прокручивается вбок в своём месте; край тухнет, пока за ним "
          "есть ещё, — по её же прокрутке и только где это умеют" + (f": {found}" if found else ""))
    for broken, needle, why in (
            (ui_css.replace("  flex-wrap: nowrap;\n  gap: var(--ui-s1);\n  min-width: 0;", "  flex-wrap: wrap;\n  gap: var(--ui-s1);\n  min-width: 0;"), "wraps",
             "лента с переносом"),
            (ui_css.replace("  scrollbar-width: none;\n}", "  scrollbar-width: thin;\n}"), "scrollbar", "лента со своей полосой прокрутки"),
            (ui_css.replace("@supports (animation-timeline: scroll()) {\n  .ui-strip {", ".ui-strip {").replace(
                "    animation-range: 0 18px, calc(100% - 18px) 100%;\n  }\n}", "    animation-range: 0 18px, calc(100% - 18px) 100%;\n}"),
             "outside @supports", "затухание вне @supports"),
            (ui_css.replace("@property --strip-more { syntax: \"<length>\"; inherits: false; initial-value: 0px; }",
                            "@property --strip-more { syntax: \"<length>\"; inherits: false; initial-value: 18px; }"), "--strip-more",
             "затухание справа без прокрутки")):
        named = [p for p in StripLook.problems(broken) if needle in p]
        check(broken != ui_css and bool(named), f"negative: {why} — названа")
    print("плановый кусок на полосе (ui.css .ui-lane-blk--estimate, issue #185):")
    found = PlanLook.problems(ui_css)
    check(not found, "плановый кусок — пунктир и полосы в цвете той сборки, которой он станет; цвет полосы живёт в одной переменной, "
          "и ряд называет её двумя именами класса" + (f": {found}" if found else ""))
    for broken, needle, why in (
            (ui_css.replace("  background-image: repeating-linear-gradient(135deg, color-mix(in srgb, var(--lane-blk) 55%, transparent) 0 4px, transparent 4px 8px);\n",
                            ""), "flat wash", "плановый кусок без полос — как был, сплошная бледная заливка"),
            (ui_css.replace(".ui-lane-blk.ui-lane-blk--s4 { --lane-blk: var(--ui-series-4); }", ".ui-lane-blk--s4 { --lane-blk: var(--ui-series-4); }"),
             "two class names", "цвет ряда одним именем класса — план четвёртого ряда заштрихован в акценте"),
            (ui_css.replace(".ui-lane-blk.ui-lane-blk--s2 { --lane-blk: var(--ui-series-2); }",
                            ".ui-lane-blk.ui-lane-blk--s2 { --lane-blk: var(--ui-series-2); background: var(--ui-series-2); }"),
             "fills itself solid", "план второго ряда залит сплошняком — читается как память, которая уже держится"),
            (ui_css.replace("background-image: repeating-linear-gradient(135deg, color-mix(in srgb, var(--lane-blk) 55%, transparent)",
                            "background-image: repeating-linear-gradient(135deg, color-mix(in srgb, var(--ui-act) 55%, transparent)"),
             "another colour than it dashes", "полосы плана в акценте, а не в цвете его сборки"),
            (ui_css.replace("  --lane-blk: var(--ui-series-1);\n  background: var(--lane-blk);", "  background: var(--ui-series-1);"),
             "not one variable", "цвет блока снова в двух местах — у блока и у его плана"),
            (ui_css.replace("  background: color-mix(in srgb, var(--lane-blk) 5%, transparent);\n  background-image: repeating-linear-gradient(135deg, color-mix(in srgb, var(--lane-blk) 22%, transparent)",
                            "  background: color-mix(in srgb, var(--lane-blk) 12%, transparent);\n  background-image: repeating-linear-gradient(135deg, color-mix(in srgb, var(--lane-blk) 55%, transparent)"),
             "as loud as its weights", "бледный кэш плана кричит так же, как его веса")):
        named = [p for p in PlanLook.problems(broken) if needle in p]
        check(broken != ui_css and bool(named), f"negative (issue #185): {why} — названа")
    node = find_node()
    if node is None:
        print("js ui-parts: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_ui_parts.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {"JS_ROOT": str(ROOT / "static" / "js"), "PATH": "/usr/bin:/bin"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True,
                              text=True, cwd=ROOT, env=env, timeout=60)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js ui-parts: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:1500])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])

    print("кнопка:")
    b = got["button"]
    check(b["plain"] == '<button type="button" class="ui-btn">Open all settings…</button>', "обычная — класс и слова")
    check(b["main"].startswith('<button type="button" class="ui-btn ui-btn--main" data-x="1"><svg class="caravan-icon" data-icon="add" style="width:14px;height:14px"')
          and b["main"].endswith('</svg>Add model</button>') and 'aria-hidden="true"' in b["main"],
          "главная — свой класс, атрибуты вызывающего, значок рядом со словами скрыт от чтеца")
    check(b["halt"] == '<button type="button" class="ui-btn ui-btn--main ui-btn--danger">Stop</button>', "«Остановить» полосы — главная и опасная разом")
    check(b["icon"].startswith('<button type="button" class="ui-btn ui-btn--icon" aria-label="More actions"><svg class="caravan-icon" data-icon="more" style="width:16px;height:16px"')
          and b["icon"].endswith("</svg></button>"), "значок без слов — с подписью для чтеца")
    check(b["off"] == '<button type="button" class="ui-btn" title="only a stopped &quot;cell&quot;" disabled>Delete &lt;all&gt;</button>',
          "закрытая — disabled и причина подсказкой; слова и подсказка экранированы")
    check('class="ui-btn ui-btn--quiet"' in b["quiet"] and 'class="ui-btn ui-btn--danger"' in b["danger"], "тихая и опасная — свои классы")
    check(b["submit"] == '<button type="submit" class="ui-btn ui-btn--main" disabled>Add comment</button>'
          and all(b[k].startswith('<button type="button"') for k in ("plain", "main", "halt", "icon", "off", "quiet", "danger")),
          "отправляющая форму — type=\"submit\" (комментарий, #227); negative: все прочие — type=\"button\", форму не отправляют")
    check(b["noKind"].startswith('Button: no kind "ghost"') and b["noLabel"] == "Button: an icon alone needs a label"
          and b["noText"] == "Button: needs its words",
          "negative: незнакомый вид, значок без подписи и кнопка без слов — отказ, а не догадка")

    print("переключатель, выбор, фильтр:")
    s = got["switch"]
    check(s["off"] == '<button type="button" class="ui-switch" role="switch" aria-checked="false" aria-label="Cell gemma"></button>',
          "переключатель говорит своё состояние и чьё оно")
    check(s["busy"] == '<button type="button" class="ui-switch is-busy" role="switch" aria-checked="true" aria-label="Cell Hermes" title="Starting…" data-s disabled></button>',
          "в пути — свой класс, подсказка, закрыт")
    check(s["noLabel"] == "Switch: needs a label", "negative: переключатель без подписи — отказ")
    check(got["seg"] == '<div class="ui-seg" role="group" aria-label="State">'
          '<button type="button" class="ui-seg-opt" aria-pressed="true" data-a>All <span class="ui-count">28</span></button>'
          '<button type="button" class="ui-seg-opt" aria-pressed="false">Running <span class="ui-count">0</span></button>'
          '<button type="button" class="ui-seg-opt" aria-pressed="false">&lt;b&gt;</button></div>',
          "выбор — группа с подписью, выбранный говорит aria-pressed, счёт 0 показан; negative: без счёта — без пустого места")
    check(got["segNoLabel"] == "Seg: needs a label", "negative: выбор без подписи — отказ")
    check(got["pill"][0] == '<button type="button" class="ui-pill" aria-pressed="true">Chat <span class="ui-count">15</span></button>'
          and got["pill"][1] == '<button type="button" class="ui-pill" aria-pressed="false">Voice</button>' and got["pill"][2] == "Pill: needs its words",
          "фильтр — вкл/выкл словами для чтеца; negative: без слов — отказ")

    print("метка и полоса:")
    bd = got["badge"]
    check(bd[0] == '<span class="ui-badge">autostart</span>' and bd[1] == '<span class="ui-badge ui-badge--good" title="a &quot;b&quot;">on</span>',
          "метка: тихая — без модификатора, тон — своим классом")
    check(bd[2].startswith('Badge: no kind "green"') and bd[3] == "Badge: needs its words", "negative: незнакомый тон и метка без слов — отказ")
    bn = got["band"]
    check(bn["idle"] == '<div class="ui-band" role="status"><span class="ui-band-dot" aria-hidden="true"></span><div class="ui-band-text">'
          '<strong class="ui-band-title">Stopped</strong><span class="ui-band-sub">the cards are free</span></div></div>',
          "полоса «стоит» — без модификатора, role=status, точка скрыта от чтеца")
    check(bn["good"].startswith('<div class="ui-band ui-band--good" role="status" data-t="b">')
          and "Running &lt;1&gt;" in bn["good"] and '<span class="ui-band-sub"><span data-live>6.1 t/s</span></span>' in bn["good"]
          and bn["good"].endswith("<button>Stop</button></div>"),
          "работает — тон классом, заголовок экранирован, вторая строка и кнопка — разметкой вызывающего")
    check('<span class="ui-band-sub">' not in bn["bare"] and 'ui-band--bad' in bn["bare"], "negative: без второй строки — без пустого места")
    check(bn["noTone"].startswith('Band: no kind "red"') and bn["noTitle"] == "Band: needs a title", "negative: незнакомый тон, полоса без заголовка — отказ")
    check('<strong class="ui-band-title">Starting <span class="n">&lt;x&gt;</span></strong>' in bn["marked"] and bn["markedNoTitle"] == "Band: needs a title",
          "issue #97: разметка заголовка — вызывающего (часть слов своим элементом), как она есть; negative: без самого заголовка — отказ, разметка его не заменяет")
    check(got["bandInline"] == '<div class="ui-band ui-band--good ui-band--inline" role="status" data-t="h"><span class="ui-band-dot" aria-hidden="true"></span>'
          '<div class="ui-band-text"><strong class="ui-band-title">Cells running: 1 of 28</strong></div></div>',
          "полоса в строке шапки (вариант В) — та же часть с тоном и role=status, без рамки: свой класс")

    print("строка:")
    r = got["row"]
    check(r["open"] == '<div class="ui-row ui-row--live" style="--ui-row-cols: 48px 1fr" data-t="r"><div class="ui-row-state"><i>s</i></div>'
          '<button type="button" class="ui-row-name" aria-label="Open the cell" data-open="c22020"><span class="ui-row-title">Hermes-4-70B</span>'
          '<span class="ui-row-facts">LLM · llama.cpp</span></button><div class="ui-row-figure"><span class="ui-row-value">≈ 39,6 ГБ</span>'
          '<span class="ui-row-note">part goes to RAM</span></div><div class="ui-row-tail"><em>t</em></div></div>',
          "строка: состояние, имя-кнопка с подписью, факты, цифра и примечание справа, хвост; работает — подкрашена; столбцы — своей переменной")
    check('<div class="ui-row-name"><span class="ui-row-title">large-v3-turbo</span></div>' in r["plain"]
          and '<span class="ui-row-note">not measured</span>' in r["plain"] and "ui-row--live" not in r["plain"] and "ui-row-facts" not in r["plain"],
          "имя, что ничего не открывает, — не кнопка; отсутствие сказано словами; negative: без фактов — без пустой строки")
    check('<span class="ui-row-value" title="Stands on: Box A\nNot on: Box B">on 1 of 2 machines</span>' in r["tip"]
          and r["tip"].count('title="The engine') == 1,
          "цифра строки говорит больше слов под указателем, чем влезло в строку (#255); negative: подсказка цифры не трогает title самой строки")
    check('<span class="ui-row-note ui-row-note--busy">will not fit</span>' in r["warn"], "примечание-исключение — своим тоном")
    check(r["noNote"].startswith('Row note: no kind "warn"') and r["noLabel"] == "Row: a name that opens needs a label"
          and r["noTitle"] == "Row: needs a title", "negative: незнакомый тон примечания, имя-кнопка без подписи, строка без имени — отказ")

    print("шкала:")
    m = got["meter"]
    check(m["parts"] == [{"cls": "ui-meter-seg", "width": 25, "title": "Hermes"}, {"cls": "ui-meter-seg ui-meter-seg--s2", "width": 12.5, "title": ""},
                         {"cls": "ui-meter-seg ui-meter-seg--other", "width": 5, "title": ""},
                         {"cls": "ui-meter-seg ui-meter-seg--service ui-meter-seg--s4", "width": 5, "title": "gemma · not weights"},
                         {"cls": "ui-meter-seg ui-meter-seg--estimate", "width": 10, "title": "would go"}],
          "доли — в процентах итога: цвет ячейки, штриховка чужих, своя штриховка поверх цвета у RAM, что не веса (#175), пунктир оценки")
    check(m["clamp"] == [{"cls": "ui-meter-seg", "width": 60, "title": ""}, {"cls": "ui-meter-seg ui-meter-seg--s3", "width": 40, "title": ""}],
          "negative: доли не уходят за целое — последняя обрезана, лишняя не рисуется")
    check(m["skip"] == [{"cls": "ui-meter-seg", "width": 50, "title": ""}], "negative: нулевая, отрицательная и нечисловая доли не рисуются")
    check(m["unknown"] is None and m["zero"] is None, "negative: итог не известен — долей нет")
    check(m["html"] == '<div class="ui-meter ui-tile"><div class="ui-meter-head"><span class="ui-meter-label">GPU 0</span></div>'
          '<div class="ui-meter-figure"><span class="ui-meter-value">12,0</span><span class="ui-meter-unit">of 24,0 GB</span></div>'
          '<div class="ui-meter-bar" role="img" aria-label="GPU 0 12,0 of 24,0 GB"><span class="ui-meter-seg" style="width: 25%" title="Hermes"></span></div></div>',
          "шкала: подпись, цифра, полоса с подписью для чтеца, доля с подсказкой")
    check("ui-meter-bar" not in m["noBar"] and '<span class="ui-meter-foot">the scout does not report it</span>' in m["noBar"],
          "negative: итог не известен — полосы нет вовсе (пустая читалась бы как свободная карта), причина — в подписи под ней")
    check(m["bare"] == '<div class="ui-meter"><div class="ui-meter-head"><span class="ui-meter-label">GPU 0</span></div></div>',
          "без плитки и без цифр — одна подпись, без пустых мест")
    check(m["badSeries"] == 'Meter part: no series "7" (1–6)' and m["badKind"].startswith('Meter part: no kind "ghost"')
          and m["noLabel"] == "Meter: needs a label", "negative: незнакомый цвет ряда, незнакомая доля, шкала без подписи — отказ")

    print("полоса карты памяти (вариант В):")
    ln = got["lane"]
    check(ln["html"] == '<div class="ui-lane"><div class="ui-lane-head"><span class="ui-lane-label">GPU 1</span>'
          '<span class="ui-lane-side">RTX 5090 · 31.8 GB</span><span class="ui-lane-free">9.1 GB free</span></div><div class="ui-lane-bar">'
          '<span class="ui-lane-blk ui-lane-blk--other" style="width: 3.13%" title="Xorg · 1.0 GB\n3%"></span>'
          '<button type="button" class="ui-lane-blk ui-lane-blk--s2 is-on" style="width: 50%" aria-pressed="true" aria-label="Hermes — click to choose\n50%"'
          ' title="Hermes — click to choose\n50%" data-machine-pick="c22020"><strong>Hermes</strong><span>16.0 GB</span></button>'
          '<button type="button" class="ui-lane-blk ui-lane-blk--s3" style="width: 25%" aria-pressed="false" aria-label="t\n25%" title="t\n25%" data-machine-pick="c22007">'
          '<strong>gemma</strong><span>8.0 GB</span></button></div></div>',
          "полоса: подпись, карта, свободно справа; блок ячейки — кнопка своего цвета с именем и цифрой внутри, выбранная — is-on и "
          "aria-pressed; чужой процесс — штриховкой и не кнопка; узкий (3%) — без слов, слова в подсказке; в подсказке каждого блока — его доля строкой под словами "
          "(issue #522), а лицо блока у полосы без стойки прежнее")
    check('<button type="button" class="ui-lane-blk" style="width: 11.99%" aria-pressed="false" aria-label="t\n12%" title="t\n12%" data-p></button>' in ln["narrow"]
          and '<span class="ui-lane-blk ui-lane-blk--estimate" style="width: 12%" title="12%"><strong>would go</strong><span>≈9.0 GB</span></span>' in ln["narrow"],
          "boundary: блок уже 12% слов не несёт — только подсказку; от 12% — несёт; оценка — пунктиром, не кнопка")
    check(ln["plan"].count('class="ui-lane-blk ui-lane-blk--estimate ui-lane-blk--s2"') == 1
          and 'class="ui-lane-blk ui-lane-blk--estimate-cache ui-lane-blk--s2"' in ln["plan"],
          "issue #185: плановый кусок — и пунктир, и цвет той сборки, которой он станет: вид и цвет стоят на одном блоке, веса и бледный кэш — оба")
    check('class="ui-lane-blk ui-lane-blk--estimate" style="width: 5%"' in ln["plan"]
          and ln["plan"].count("ui-lane-blk--s2") == 2,
          "negative (issue #185): плановый кусок, который не чей, — только пунктир, он не придумывает себе цвет; чужих цветов у блока нет")
    check('<button type="button" class="ui-lane-blk ui-lane-blk--service ui-lane-blk--s3" style="width: 30%" aria-pressed="false" aria-label="t\n30%" '
          'title="t\n30%" data-lane-owner="c22010" data-g><strong>gemma</strong><span>5.0 GB</span></button>' in ln["service"]
          and 'class="ui-lane-blk ui-lane-blk--service ui-lane-blk--s1" style="width: 20%"' in ln["service"],
          "issue #175: RAM сборки, что не её веса, — её собственный цвет и штриховка разом (класс вида стоит рядом с классом цвета, а не вместо "
          "него), и у кнопки, и у простого куска")
    check(ln["clamp"].count('class="ui-lane-blk') == 2 and 'style="width: 80%"' in ln["clamp"] and 'style="width: 20%"' in ln["clamp"]
          and "<strong>c</strong>" not in ln["clamp"], "negative: блоки не уходят за целое — второй обрезан, третий не нарисован")
    check("ui-lane-bar" not in ln["noBar"] and '<span class="ui-lane-foot">the scout does not report this card&#39;s memory</span>' in ln["noBar"],
          "negative: итог не известен — полосы нет вовсе (пустая читалась бы как свободная карта), причина — под подписью")
    check(ln["bare"] == '<div class="ui-lane"><div class="ui-lane-head"><span class="ui-lane-label">GPU 1</span></div></div>',
          "без карты, свободного и блоков — одна подпись, без пустых мест")
    room = ln["room"]
    check('<span class="ui-lane-side"' not in room[0] and '<span class="ui-lane-free" title="≈4.0 GB will be left after the start">≈4.0 left</span></div>' in room[0]
          and '</div><span class="ui-lane-free" title="6.2 GB free now">6.2 free</span><div class="ui-lane-line">' in room[1],
          f"место у полосы — короткими словами, в подсказке целиком (issue #153), и в строке, и на стойке (получено {room[:2]})")
    check("ui-lane-free" not in room[2] and 'title="x"' not in room[2] and '<span class="ui-lane-free">9.1 GB free</span>' in ln["html"],
          "negative: нет слов — нет и места, одной подсказки не рисуется; без подсказки — без пустого title")
    print("полоса на стойке:")
    rk = ln["rack"]
    check(rk.startswith('<div class="ui-lane ui-lane--rack ui-lane--short" style="--lane-bar: 75%; --lane-slots: 2"><div class="ui-lane-head"><span class="ui-lane-label">GPU 1</span>'
                        '<span class="ui-lane-side" title="RTX 3090">RTX 3090</span></div><span class="ui-lane-free">6.2 free</span><div class="ui-lane-line"><div class="ui-lane-bar">'),
          "на стойке полоса: имя с подсказкой, отдельно сколько свободно, отдельно брусок и его доля строки, а короткий помечен (#701)")
    check('style="width: 15%" aria-pressed="false" aria-label="t\n15%" title="t\n15%" data-lane-owner="1" data-a></button>' in rk,
          "boundary: блок уже 12% строки (15% бруска длиной 75%) не несёт ничего: скажет в подсказке и в списке")
    check('data-lane-owner="2" data-b><span>17</span></button>' in rk, "boundary: от 12% строки — только число")
    check('data-lane-owner="3" data-c><span>30 GB</span></button>' in rk, "boundary: от 22% строки — цифра с единицей")
    check("<strong>:1 small</strong>" not in rk and "<strong>:3 wide</strong>" not in rk, "negative: имени ячейки в блоке нет: оно в списке рядом")
    check('title="v\n10%"></span>' in rk and "<strong>system</strong>" in rk and "<strong>Xorg</strong>" not in rk and "<span>20</span>" not in rk,
          "чужой процесс несёт короткое слово от 16% строки, уже — ничего, и своей цифры в блоке не несёт")
    check('data-lane-owner="4"></span>' in rk and "<strong>would go</strong>" not in rk and "≈6" not in rk, "пунктир уже 12% строки: без цифры и без имени, только чей он")
    check('<i class="ui-lane-lead ui-lane-c ui-lane-c--s3 is-shown" data-lane-owner="3" style="--lane-slot: 0; --lane-from: 69"></i>' in rk and rk.count("ui-lane-lead") == 1,
          "отвод к линии — только там, где у ячейки здесь есть кусок, от начала свободной части бруска; выбранная помечена, чтобы её линия рисовалась")
    check('<div class="ui-lane-spine"><i class="ui-lane-link ui-lane-c ui-lane-c--s3 is-shown is-down is-here" data-lane-owner="3" style="--lane-slot: 0"></i>'
          '<i class="ui-lane-link ui-lane-c ui-lane-c--estimate is-up is-down" data-lane-owner="4" style="--lane-slot: 1"></i></div>' in rk,
          "линии: откуда пришла, куда идёт, есть ли здесь кусок, чья; пунктирная у того, что ещё не запущено")
    check('<div class="ui-lane-metrics"><span class="ui-lane-metric is-load" data-a="1"><span class="ui-lane-metric-val" data-v="1">34%</span><span class="ui-lane-metric-spark" data-s="1"></span></span><span class="ui-lane-metric"></span></div></div>' in ln["metrics"],
          "показатели в конце строки: значение и место для графика; negative: у столбца без показателя пустая ячейка, чтобы остальные стояли ровно")
    check("ui-lane-metrics" not in rk, "negative: показателей не дали: их места в строке нет")
    check(all('<div class="ui-lane-head"><i>p</i><span class="ui-lane-label">GPU 1</span>' in html for html in ln["pic"]) and '<div class="ui-lane-head"><span class="ui-lane-label">' in ln["bare"],
          "картинка, которую дал вызвавший, — перед подписью, в обеих раскладках; negative: не дали — её места нет")
    print("доля блока на полосе (issue #522):")
    sh = ln["share"]
    check('data-a><span>42 GB · 50%</span></button>' in sh and 'data-b><span>30 GB · 40%</span></button>' in sh,
          "широкий блок (от 40% строки, Lane.ROOM.share) говорит цифру с единицей и долю после неё через « · »")
    check('data-c></button>' in sh and '<span class="ui-lane-blk ui-lane-blk--other" style="width: 2%" title="ts\n2%"></span>' in sh
          and "<strong>" not in sh,
          "узкий блок (5.8% строки) слов не несёт, как и раньше: долю говорит подсказка; чужой процесс в 2% — то же")
    check('aria-label="ta\n50%" title="ta\n50%"' in sh and 'aria-label="tb\n40%" title="tb\n40%"' in sh and 'aria-label="tc\n6%" title="tc\n6%"' in sh,
          "подсказка каждого блока, широкого и узкого, — его слова и строкой под ними его доля; у кнопки и подпись для чтеца та же")
    check('title="te\n&lt;1%"' in sh and not re.search(r"(?:\n|· )0%", sh),
          "меньше одного процента, но не ноль — «<1%», а не «0%»: «0%» нет нигде")
    edge = ln["shareEdge"]
    check(["·" in html for html in edge] == [False, True, True] and all('title="t\n40%"' in html for html in edge),
          "boundary: от 40% строки блок говорит свою долю, на волос уже (39.95%) — нет; подсказка говорит её и там и там")
    sb = ln["shareBar"]
    check("<span>70 GB · 70%</span>" in sb and "<span>20</span>" in sb and "<span>20 GB" not in sb,
          "место блока — его доля полосы на долю строки, что берёт брусок (70% × 60% = 42% — доля есть; 20% × 60% = 12% — только число): "
          "доля в подсказке остаётся своей, от целого полосы (70% и 20%)")
    bare = ln["shareBare"]
    check("<span>≈50 GB · 50%</span>" in bare and 'style="width: 20%" title="20%"></span>' in bare,
          "плановый блок говорит свою долю, как остальные; блок без слов вызвавшего говорит в подсказке одну долю")
    nw = ln["shareNoWhole"]
    check(all("ui-lane-bar" not in html and "%" not in re.sub(r"--lane-bar: \d+%", "", html) and "—" not in html and "ui-lane-blk" not in html for html in nw),
          "negative: целого нет (null, 0, минус, не число, не сказано) — нет бруска и блоков, нигде ни доли, ни «—», ни «0%»: нет целого — ничего не показываем")
    check(ln["shareZero"].count("ui-lane-blk ") == 1 and "0 GB" not in ln["shareZero"] and 'title="t' not in ln["shareZero"],
          "negative: блок с нулём не рисуется — «0%» некому сказать")
    w = ln["shareWords"]
    check(w == ["<span>42 GB · 34%</span>", "<span>42 GB</span>", "<span>42 GB</span>", "", "<strong>n</strong><span>42 GB</span>", "t\n34%", "t", "34%", "", "t"],
          "Lane.inner: с долей — цифра и доля; без доли (пустая или не данная) — как было; доля без цифры — ничего; у полосы без стойки лицо прежнее, доля "
          "только в подсказке. Lane.hover: слова и доля строкой, одно из двух, ни одного")
    check(ln["shareCut"] == [[34, "34%"], [0.25, "<1%"], [65.75, "66%"]],
          "Meter.cut несёт долю словами CardFigures.share: «34%», «<1%»; обрезанная по целому говорит долю нарисованного (66%), а не 150%")

    lilac, blue, off, free = ln["groupCards"]
    check('class="ui-lane-head ui-lane-c ui-lane-c--s4"' in lilac["html"]
          and 'class="ui-lane-head ui-lane-c ui-lane-c--s2"' in blue["html"]
          and 'class="ui-lane-head"' in off["html"] and 'ui-lane-c--s' not in free["html"],
          "подпись карты принимает цвет группы, а у общей карты остаётся обычной")
    check(all('<span class="ui-badge">&lt;On demand&gt;</span>' in card["html"] for card in (lilac, blue, off))
          and "ui-badge" not in free["html"] and len({card["key"] for card in (lilac, blue, off, free)}) == 4,
          "метка карты группы не меняет цвет при переключении; ключ живой отрисовки различает изменение цвета и метки")
    check(ln["heads"] == '<div class="ui-lane-heads"><div class="ui-lane-metrics"><span class="ui-lane-metric">LOAD</span><span class="ui-lane-metric">&lt;M&gt;</span></div></div>',
          "заголовки столбцов — на дорожках сетки стойки, как полосы (ui.css .ui-lanes, issue #129): своей сетки и своего числа линий у них нет; слова экранированы")
    check("ui-lane-notes" not in rk and "ui-lane-note" not in rk, "negative: подписей у полосы нет: куча имён ушла в один список")
    check("ui-lane-bar" not in ln["rackBlind"] and "ui-lane-lead" not in ln["rackBlind"] and 'is-up is-down is-here' in ln["rackBlind"] and '<span class="ui-lane-foot">no size</span>' in ln["rackBlind"],
          "negative: размера нет — нет ни бруска, ни отвода, слова об этом есть, а линия мимо проходит")
    check(ln["linkBad"].startswith('Lane link part: no kind "ghost"'), "negative: незнакомый вид линии — отказ")
    lg = got["legend"]
    check('<div class="ui-legend"><div class="ui-legend-item" data-legend-key="cell:9"><button type="button" class="ui-legend-row ui-lane-c ui-lane-c--estimate" aria-pressed="false" title="t" data-lane-owner="9" data-p><span class="ui-lane-dot" aria-hidden="true"></span>'
          '<strong class="ui-legend-name">new &lt;one&gt;</strong><span class="ui-legend-figure">≈49.9 GB</span><span class="ui-legend-chev" aria-hidden="true"></span></button></div>' in lg["rows"],
          "строка списка: точка её цвета, имя (экранировано), сколько в сумме; кнопка, связанная со своими кусками")
    check('class="ui-legend-row ui-lane-c ui-lane-c--s3 is-on" aria-pressed="true" title="u" data-lane-owner="8" data-q>' in lg["rows"], "выбранная ячейка помечена")
    check('<div class="ui-legend-item" data-legend-key="other:Xorg"><div class="ui-legend-row ui-lane-c ui-lane-c--other" title="v" data-r>' in lg["rows"] and lg["rows"].count("<button") == 2
          and "aria-expanded" not in lg["rows"], "negative: чужой процесс — не кнопка и ни с чем не связан; строка, которой нечего раскрывать, о раскрытии молчит")
    check(lg["headed"].startswith('<div class="ui-legend"><div class="ui-legend-item" data-legend-key="cell:9"><button') and "ui-legend-heads" not in lg["headed"]
          and '<strong class="ui-legend-name">n</strong><span class="ui-legend-figure">1.0 GB</span>' in lg["headed"]
          and 'class="ui-legend-doing"' not in lg["headed"] and 'class="ui-legend-where"' not in lg["headed"],
          "issue #92 (владелец: «GB рядом со своими числами»): над списком нет строки заголовков — «GB» стоял справа, вдали от чисел; число с единицей "
          "стоит сразу за именем; negative: заголовок, отданный по-старому, не рисуется")
    check(lg["empty"] == '<div class="ui-legend"><p class="ui-legend-empty">Nothing &lt;holds&gt;</p></div>', "negative: никто ничего не держит: так и сказано, слова экранированы")
    check(lg["bad"] == 'Legend row part: no series "9" (1–6)', "negative: незнакомый цвет строки — отказ")
    op = lg["opens"]
    check(op.startswith('<div class="ui-legend" data-list>') and '<div class="ui-legend-item is-open" data-legend-key="cell:c1"><button type="button" class="ui-legend-row is-idle" aria-pressed="false" aria-expanded="true" data-lane-owner="c1" data-p>' in op
          and '</button><div class="ui-legend-more is-idle" data-m><i>more</i></div></div>' in op,
          "вариант Б (владелец, 2026-11-08): строка раскрывается — её кнопка говорит aria-expanded, раскрытая часть стоит в её же элементе списка сразу за ней; "
          "стоящая ячейка — свой вид (полая точка), без цвета серии")
    check('<div class="ui-legend-item" data-legend-key="cell:c2"><button type="button" class="ui-legend-row ui-lane-c ui-lane-c--s2" aria-pressed="false" aria-expanded="false"' in op
          and '<div class="ui-legend-more ui-lane-c ui-lane-c--s2" data-m2 hidden><i>two</i></div>' in op,
          "negative: закрытая строка — её раскрытая часть нарисована и спрятана (кнопки в ней привязаны при отрисовке доски)")
    check('<div class="ui-legend-item" data-legend-key="group:picked"><div class="ui-legend-cap" data-cap><b>Model &lt;x&gt;</b><span>· its cells</span></div></div>' in op
          and '<div class="ui-legend-item" data-legend-key="group:outside"><button type="button" class="ui-legend-cap" aria-expanded="false" data-fold><span class="ui-legend-fold" aria-hidden="true"></span><b></b>' not in op
          and '<button type="button" class="ui-legend-cap" aria-expanded="false" data-fold><span class="ui-legend-fold" aria-hidden="true"></span><span>Outside · 1</span></button>' in op,
          "подпись группы — имя модели и слова, экранированы; подпись-складка — кнопка, говорит, раскрыта ли")
    check('<div class="ui-legend-item" data-legend-key="cell:c3" data-folded hidden>' in op and '<div class="ui-legend-item" data-legend-key="note:empty"><p class="ui-legend-empty">Nothing &lt;here&gt;</p></div>' in op,
          "строка свёрнутой группы спрятана; группа без строк говорит словами, слова экранированы")
    check(lg["keys"] == ["k", "group:picked", "cell:c9", "other:Xorg"], "ключ элемента: свой, подписи — по группе, ячейки — по её имени, прочего — по имени процесса")
    ca = lg["calls"]
    check('<button type="button" class="ui-legend-row ui-lane-c is-calling" aria-pressed="false" aria-expanded="false" data-lane-owner="c5" data-p data-t-state="calling">' in ca
          and '</button><div class="ui-legend-call ui-lane-c is-on" aria-hidden="false" title="Slots 4 &lt;&amp;&gt;" data-c>2 requests · 1 waiting · &lt;42&gt; t/s</div>'
              '<div class="ui-legend-more ui-lane-c" data-m hidden>' in ca,
          "вариант B (владелец, 2026-11-08): ячейка, что отвечает, — кольцо у точки (is-calling), состояние для тестов, а под строкой её строка — "
          "сколько запросов, сколько ждут, скорость; слова экранированы; наведение разбирает то, что строка пишет коротко (issue #182), и тоже "
          "экранировано; строка — до раскрытой части")
    check('<button type="button" class="ui-legend-row ui-lane-c ui-lane-c--s2" aria-pressed="false" data-lane-owner="c6" data-q>' in ca
          and '<div class="ui-legend-call ui-lane-c ui-lane-c--s2" aria-hidden="true" data-d></div>' in ca
          and '<div class="ui-legend-row ui-lane-c ui-lane-c--other" data-r>' in ca and ca.count("ui-legend-call") == 2,
          "negative: ячейка, что не отвечает, — без кольца и состояния, её строка нарисована пустой и спрятана (появится на месте); "
          "у чужого процесса строки нет вовсе")
    own = lg["own"]
    sums = lg["sums"]
    check(own.startswith(f'<div class="ui-legend"><div class="ui-legend-item sec sec--top" data-legend-key="od:g1" data-legend-sum="{lg["ownSum"]}" data-sec>'
                         '<div class="top">Head <b>x</b></div></div>'),
          "issue #455: элемент своей разметки — разметка как есть, свои классы и метки элемента, его сумма (по ней живой патч не трогает его, "
          "пока она та же)")
    check('</button><div class="line">stands</div><div class="ui-legend-call is-idle" aria-hidden="true" data-c></div></div>' in own
          and '<div class="ui-legend-item sec sec--in" data-legend-key="od:g1:c1">' in own and own.count("<i>no</i>") == 0,
          "строка под строкой сборки — сразу под ней, до строки её запросов; negative: под подписью группы и под словами группы строки нет")
    check(sums[0] == sums[1] and sums[0] != sums[2] and sums[3] and all(isinstance(x, str) and x.isalnum() for x in sums) and lg["plain"] == [True, False, False, False],
          "сумма одной разметки одна, другой — другая; negative: элемент своей разметки — не строка данных, как и подпись и слова группы")
    check(ln["badSeries"] == 'Lane part: no series "9" (1–6)' and ln["badKind"].startswith('Lane part: no kind "ghost"')
          and ln["noLabel"] == "Lane: needs a label", "negative: незнакомый цвет, незнакомая доля, полоса без подписи — отказ")
    check(got["cut"] == [[40, 60], None, None], "одно правило долей для шкалы и полосы (Meter.cut): обрезка по целому; negative: итог 0 или не число — долей нет")

    print("вкладки, адрес, рамка, значки:")
    check(got["tabs"][0] == '<div class="ui-tabs ui-win-tabs" role="tablist" aria-label="Machine">'
          '<button type="button" role="tab" class="ui-tab" aria-selected="true" data-tab="cells">Cells<span class="ui-tab-count">28</span></button>'
          '<button type="button" role="tab" class="ui-tab" aria-selected="false">Disk</button></div>' and got["tabs"][1] == "Tabs: needs a label",
          "вкладки — список с подписью, выбранная говорит aria-selected, счёт — рядом; negative: без подписи — отказ")
    st = got["strip"]
    check(st["full"] == '<div class="ui-strip machine-models-strip" data-ui-strip="machine-models" data-t="machine-models-strip"><pills></div>'
          and st["bare"] == '<div class="ui-strip" data-ui-strip="k"></div>',
          "лента (issue #115) — один ряд частей с именем на странице (data-ui-strip), своим местом вызывающего и его крючками; содержимое — как дано")
    check(st["noKey"] == "Strip: needs a key",
          "negative: лента без имени — отказ: без имени страница не вернёт её прокрутку после отрисовки (MachinePanes)")
    a = got["addr"]
    check(a[0].startswith('<button type="button" class="ui-addr" title="Copy the address" data-copy="1"><span>10.0.0.5</span><svg class="caravan-icon" data-icon="copy" style="width:12px;height:12px"')
          and a[1] == "Addr: needs the address", "адрес — кнопка, что копирует себя; negative: без адреса — отказ")
    f = got["frame"]
    check(f["full"] == '<section class="ui-win" aria-label="Cell window" data-t="w"><div class="ui-win-head"><div class="ui-win-id"><div class="ui-win-title-row">'
          '<strong class="ui-win-title">Hermes &lt;4&gt;</strong><span class="ui-win-facts">chat · llama.cpp</span></div><a1></div><b1></div>'
          '<div class="ui-win-band"><band></div><tabs><div class="ui-win-body"><body></div><div class="ui-win-foot"></div></section>',
          "рамка: паспорт, полоса, вкладки, тело и место подвала — пустое, пока не применять нечего")
    check(f["noFoot"] == '<div class="ui-win"><div class="ui-win-head"><div class="ui-win-id"><div class="ui-win-title-row"><strong class="ui-win-title">Machine</strong></div></div></div></div>',
          "negative: подвал не нужен (null) — места нет; без полосы, вкладок и тела — без пустых обёрток")
    check(f["marked"] == '<div class="ui-win"><div class="ui-win-head"><div class="ui-win-id"><div class="ui-win-title-row">'
          '<span class="ui-win-mark" aria-hidden="true">🦙</span><strong class="ui-win-title">llama.cpp</strong><span class="ui-win-facts">LLM</span></div>'
          '<div class="ui-win-about"><note></div></div></div></div>',
          "рамка движка (issue #227): значок перед именем скрыт от чтеца — имя его называет; что сказано о нём — под строкой имени")
    check(f["unmarked"] == '<div class="ui-win"><div class="ui-win-head"><div class="ui-win-id"><div class="ui-win-title-row">'
          '<strong class="ui-win-title">llama.cpp</strong></div></div></div></div>',
          "negative: пустой значок и пустые слова о нём — ни пустой обёртки, ни пустого места")
    check(f["noTag"].startswith('Frame tag: no kind "aside"') and f["noTitle"] == "Frame: needs a title", "negative: незнакомый тег и рамка без имени — отказ")
    check(got["icon"][0].startswith('<svg class="caravan-icon" data-icon="close" style="width:12px;height:12px" viewBox="0 0 24 24"') and 'aria-hidden="true"' in got["icon"][0]
          and got["icon"][1].startswith('Icon: no kind "gear"'), "значки — из одного набора, скрыты от чтеца; negative: незнакомый — отказ")

    print("меню и страница:")
    mn = got["menu"]
    check(mn["full"].startswith('<div class="ui-menu" data-t="m"><button type="button" class="ui-btn ui-btn--icon" aria-label="Machine &lt;actions&gt;" '
                                'data-ui-menu-toggle aria-haspopup="menu" aria-expanded="false">')
          and '<div class="ui-menu-list" role="menu" aria-label="Machine &lt;actions&gt;" hidden>' in mn["full"]
          and '<button type="button" role="menuitem" class="ui-menu-item" title="a &quot;b&quot;" data-reboot-host="box">Reboot…</button>' in mn["full"]
          and '<div class="ui-menu-sep" role="separator"></div>' in mn["full"]
          and '<button type="button" role="menuitem" class="ui-menu-item ui-menu-item--danger" disabled>Power off…</button>' in mn["full"],
          "меню: кнопка «⋯» с подписью для чтеца, закрытый список role=menu, пункт с атрибутами доски, черта, красный закрытый пункт")
    check(mn["empty"].endswith('<div class="ui-menu-list" role="menu" aria-label="x" hidden></div></div>'),
          "boundary: меню без пунктов — пустой список, а не исключение")
    check(mn["over"].startswith('<div class="ui-menu"><button type="button" class="ui-btn ui-btn--icon" aria-label="Engine" data-ui-menu-toggle aria-haspopup="menu" '
                                'aria-expanded="false" data-t="acts" data-t-id="zeta">')
          and '<div class="ui-menu-list" role="menu" aria-label="Engine" popover="manual" hidden>' in mn["over"]
          and '<a href="/params?engine=a&amp;b" role="menuitem" class="ui-menu-item" data-t="go"><span aria-hidden="true"><svg></span> On &lt;params&gt;</a>' in mn["over"]
          and '<button type="button" role="menuitem" class="ui-menu-item" data-t="block">Block</button>' in mn["over"],
          "меню поверх страницы (#748): список идёт в верхний слой браузера, у кнопки свои крючки, пункт с адресом — ссылка со значком, соседний — кнопка")
    check(not any("popover" in mn[name] or "<a " in mn[name] for name in ("full", "empty", "choice")), "negative: без `over` и `href` меню прежнее: ни верхнего слоя, ни ссылок")
    check('aria-expanded="true"' in mn["choice"] and 'role="menu" aria-label="Group GPU 1">' in mn["choice"]
          and 'role="alert">shelf &lt;full&gt;' in mn["choice"] and 'No other &lt;cells&gt;' in mn["choice"]
          and 'aria-label="Assembly &lt;A&gt; on GPU 1" aria-description="needs &lt;more&gt;" disabled>Assembly &lt;A&gt;<small>needs &lt;more&gt;</small>' in mn["choice"],
          "открытое меню сохраняет отказ, а недоступный пункт показывает причину и имя группы")
    check(mn["noLabel"] == "Menu: needs a label" and mn["noWords"] == "Menu item: needs its words",
          "negative: меню без подписи и пункт без слов — отказ")
    pg = got["page"]
    check(pg["html"] == '<div class="ui-win ui-win--page"><div class="ui-win-head"><div class="ui-win-id"><div class="ui-win-title-row">'
          '<h1 class="ui-win-title" title="Box &lt;A&gt;">Box &lt;A&gt;</h1><span class="ui-win-facts" title="host">host</span></div></div></div>'
          '<div class="ui-win-band"><band></div><div class="ui-win-body"><map></div></div>',
          "рамка-страница: тот же паспорт и полоса, имя — заголовок страницы h1, без подвала; имя и факты — с подсказкой, где они целиком: "
          "шапка страницы — одна строка, и где ей тесно, они режутся (issue #117; negative — рамка окна выше: её шапка переносится, подсказок нет)")
    check(pg["noKind"].startswith('Frame: no kind "sheet"'), "negative: незнакомый вид рамки — отказ")

    print("экранирование:")
    # Word slots per part: the escaped word must appear once per slot (the meter's bar label joins three of them), the raw one never.
    slots = {"seg": 3, "pill": 2, "badge": 2, "row": 5, "meter": 9, "tabs": 3, "strip": 1, "addr": 2, "frame": 4, "lane": 9}
    for part, n in slots.items():
        html = got["escaped"][part]
        check("<x" not in html and html.count("&lt;x&amp;&quot;y&quot;&gt;") == n,
              f"{part}: каждое слово экранировано, мест — {n}; negative: сырого слова в разметке нет")

    print()
    if _fail:
        print(f"js ui-parts FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg.splitlines()[0])
        return 1
    print("js ui-parts OK: кнопка, переключатель, выбор, фильтр, метка, полоса, строка, шкала, вкладки, лента, адрес, рамка — значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
