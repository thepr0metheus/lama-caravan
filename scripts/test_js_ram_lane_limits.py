#!/usr/bin/env python3
"""#653. The RAM limits of the builds that run, on the RAM lane of the machine's page (ram-lane-limits.js, lane-light.js).

Three builds run, each with a soft and a hard limit: six lines lay on the lane in two places, one over another, and nobody could say whose
line is whose. Now the lane draws the lines of the build under the pointer, and says them in words under its bar. The pointer is on a block of
any lane or on the row of the list, the keyboard's focus does the same, a touch lights the model it came to. A reading writes the lines anew
every few seconds: with the pointer standing still they stay.

The modules are loaded FOR REAL, with the words of the page. What only a browser knows — where the words fall, what a real pointer and a real
key do — is held by rack_limits.py (run by test_js_machine_rack.py).

Run: python3 scripts/test_js_ram_lane_limits.py
"""
import json
from pathlib import Path

from _css_rules import CssRules
from _js_pins import run

ROOT = Path(__file__).resolve().parent.parent

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
globalThis.__stubValues = { "topology-activity.ACTIVITY_SEEN": new Set() };
const { MachineHead, MachineHeadLive, MachinePanes } = await import("../static/js/machine-head.js");
const { LANE_LIGHT } = await import("../static/js/lane-light.js");
const { RackGauge } = await import("../static/js/rack-gauge.js");
const { setLang } = await import("../static/js/i18n.js");
const { setState } = await import("../static/js/state.js");
const { RUNNING, cell, limits, machine, runs } = await import("./_machine_sample.mjs");
setState({ models: [] });
(await import("../static/js/board-view.js")).BOARD_VIEW.machine = "box"; // the machine's page says GiB
const reset = () => { Object.assign(LANE_LIGHT, new LANE_LIGHT.constructor()); };
// The owner's machine of the accepted picture: 62.4 GiB, 6 of them the system's.
const RAM = (totalGb, usedGb) => ({ cpu: { ram: { totalGb, usedGb } } });
const head = (servers = RUNNING(), { chosen = "", over = {} } = {}) => new MachineHead(machine(servers, over), {
  cells: new Map(servers.map((s) => [s.cellId, { key: s.cellId, name: s.cellId, fullName: "Lab/" + s.cellId, group: "running", fit: s.fit }])), chosen });
const lane = (h) => h.map.lanes().map(RackGauge.display).at(-1);
/** The RAM lane as it is drawn, for one build of 20 GiB after 10 GiB of the system's on a machine of 100: the scale is the percent. */
const one = (charge, high, max, { total = 100, ram = 20, system = 10 } = {}) => head([runs("c1", 1, 1024, ram, limits(charge, high, max))], { over: RAM(total, system + ram) });
const LINE = /<span class="ui-lane-limit ui-lane-limit--(\w+)( is-off-scale)?" style="--limit-from: ([\d.]+)%; --limit-to: ([\d.]+)%" data-lane-owner="(\w+)"><\/span>/g;
const lines = (html) => [...String(html ?? "").matchAll(LINE)].map(([, kind, off, from, to, owner]) => [owner, kind, Number(from), Number(to), !!off]);
const WORDS = /<div class="ui-lane-limit-words" data-t="machine-ram-limit-words" data-t-id="(\w+)" data-lane-owner="(\w+)" style="([^"]*)">(.*?)<\/div>/g;
const words = (html) => [...String(html ?? "").matchAll(WORDS)].map(([, id, owner, style, inner]) => ({ owner: id === owner ? owner : `${id}≠${owner}`, style, said: [...inner.matchAll(/<span>([^<]*)<\/span>/g)].map((m) => m[1]) }));
const drawn = (h) => { const l = lane(h); return [lines(l.overlay).map((x) => x.slice(1)), words(l.under).map((w) => w.said).flat()]; };

/** The page as the light meets it: every element of the drawn head that belongs to a build, with its class; the pointer and the keys are sent
 *  to the listeners the page really binds. `lit()` — whose lines and words show: an element shows its lines only while it is `is-lit`. */
const page = (h = head()) => {
  const listeners = {}, root = { off: new Set() };
  const doc = { activeElement: null, documentElement: { cls: new Set(), classList: { contains: (c) => doc.documentElement.cls.has(c) } },
    addEventListener: (name, fn, capture) => { (listeners[name] ??= []).push(fn); root[name] = !!capture; }, querySelector: (sel) => root.querySelector(sel), querySelectorAll: () => [] };
  const element = (cls, owner, tag) => ({ cls: new Set(cls.split(" ")), dataset: { laneOwner: owner }, tag, keyed: false,
    classList: { toggle(c, on) { const it = this.of; if (on) it.cls.add(c); else it.cls.delete(c); } },
    closest(sel) { return sel === "[data-lane-owner]" ? (owner ? this : null) : null; }, matches(sel) { return sel === ":focus-visible" && this.keyed; } });
  const rack = { dataset: {}, cls: new Set(), els: [], ownerDocument: doc, reads: 0, querySelectorAll(sel) { this.reads += 1; return sel === "[data-lane-owner]" ? this.els : []; } };
  rack.classList = { toggle: (c, on) => (on ? rack.cls.add(c) : rack.cls.delete(c)) };
  /** What a drawing leaves: new elements, none of them marked. */
  const draw = (one = h) => {
    const map = one.map, html = map.rackLanesHtml(map.lanes()) + map.legendHtml(map.rack.legend(map.lanes()));
    rack.els = [...html.matchAll(/<(\w+)([^>]*)>/g)].filter(([, , a]) => a.includes("data-lane-owner="))
      .map(([, tag, a]) => { const el = element(/class="([^"]*)"/.exec(a)[1], /data-lane-owner="([^"]*)"/.exec(a)[1], tag); el.classList.of = el; return el; });
  };
  Object.assign(root, { ownerDocument: doc, querySelector: (sel) => (sel === "[data-machine-head]" ? root.rack : null), querySelectorAll: () => [], rack });
  let inner = "";
  Object.defineProperty(root, "innerHTML", { get: () => inner, set: (v) => { inner = v; doc.activeElement = null; rack.dataset = {}; rack.cls.clear(); draw(); } });
  draw();
  LANE_LIGHT.bind(doc);
  const send = (name, event) => { for (const fn of listeners[name] || []) fn({ target: null, relatedTarget: null, pointerType: "mouse", ...event }); };
  const el = (kind, owner) => rack.els.find((e) => e.cls.has(kind) && e.dataset.laneOwner === owner);
  const nothing = { closest: () => null, matches: () => false };
  return { rack, root, doc, draw, send, listeners,
    block: (owner) => el("ui-lane-blk", owner), row: (owner) => el("build-pick", owner) || el("ui-legend-row", owner), nothing,
    /** The mouse moved to `target`; `slides` — it stands still and the page moved under it, as Chrome says it: the same place, another element. */
    over(target) { this.at = (this.at ?? 0) + 1; send("mouseover", { target, screenX: this.at, screenY: 1 }); send("mousemove", { target, screenX: this.at, screenY: 1 }); },
    within(target) { this.at += 1; send("mousemove", { target, screenX: this.at, screenY: 1 }); },
    slides(target) { send("mouseover", { target, screenX: this.at, screenY: 1 }); }, leave() { send("mouseout", { relatedTarget: null }); },
    /** The keyboard's focus as the browser moves it: out of the old one, then into the new one; `keyed` — it wears the ring of the keys. */
    focus(target, keyed = true) { const was = doc.activeElement; doc.activeElement = null; if (was) send("focusout", { target: was, relatedTarget: target }); if (was) was.keyed = false;
      doc.activeElement = target; if (target) { target.keyed = keyed; send("focusin", { target, relatedTarget: was }); } },
    touch(target) { send("pointerdown", { target, pointerType: "touch" }); send("mouseover", { target }); if (target !== nothing) this.focus(target, false); else this.focus(null); },
    lit() { const on = rack.els.filter((e) => e.cls.has("is-lit"));
      const show = (cls) => [...new Set(on.filter((e) => e.cls.has(cls)).map((e) => e.dataset.laneOwner))].join("+");
      return [show("ui-lane-limit"), show("ui-lane-limit-words"), show("ui-lane-blk"), rack.cls.has("is-lighting")]; } };
};
const inEach = async (say) => { const out = {}; try { for (const lang of ["en", "ru", "de", "es", "zh", "ar"]) { await setLang(lang); out[lang] = say(); } } finally { await setLang("en"); } return out; };
"""

PINS = [
    # ── Б1 ──
    ("own_lines", "const l = lane(head());", '[lines(l.overlay).map((x) => x.slice(0, 2).join(" ")), words(l.under).map((w) => w.owner)]',
     '[["crun1 soft", "crun1 hard", "crun2 soft", "crun2 hard", "crun3 soft", "crun3 hard"], ["crun1", "crun2", "crun3"]]',
     "B1: every line and every pair of words belongs to a build, so the light can show one build's and no other's"),
    ("aside", "const p = page();", "[p.lit(), (p.over(p.nothing), p.lit()), p.rack.reads]", '[["", "", "", false], ["", "", "", false], 0]',
     "B1: with the pointer aside no line and no words are shown, and the page is not touched"),
    ("block", "const p = page(); p.over(p.block('crun1')); const a = p.lit(); p.over(p.block('crun2')); const b = p.lit(); p.over(p.nothing);", "[a, b, p.lit()]",
     '[["crun1", "crun1", "crun1", true], ["crun2", "crun2", "crun2", true], ["", "", "", false]]', "B1: a pointer on a block of a lane shows that build's lines and words and no other's; off it, none"),
    ("row", "const p = page(); p.over(p.row('crun3'));", "p.lit()", '["crun3", "crun3", "crun3", true]', "B1: a pointer on the build's row of the list shows the same"),
    ("every_lane", "const p = page(); p.over(p.row('crun1'));", "p.rack.els.filter((e) => e.cls.has('ui-lane-blk') && e.cls.has('is-lit')).length", "2", "the build's blocks are lit on every lane it lies on: its card and the RAM"),
    ("carried", '''const p = page(), live = new MachineHeadLive(); p.over(p.block("crun1")); p.doc.documentElement.cls.add("machine-dragging"); p.over(p.block("crun2")); const held = p.lit()[0];
        p.draw(); live.patch(p.root, head()); const drawn = p.lit()[0]; p.doc.documentElement.cls.delete("machine-dragging"); live.patch(p.root, head());''', "[held, drawn, p.lit()[0]]", '["crun1", "crun1", "crun2"]',
     "B1: while something is carried the light stays as it was, a drawing in between included; let go, the build under the pointer has it"),
    ("standing_row", "const p = page(head([...RUNNING(), cell('c9', 'stopped')])); p.over(p.row('c9'));", "[p.lit()[0], p.lit()[1]]", '["", ""]',
     "B1: a build that stands has no lines, and another's do not show for it"),
    ("still_pointer", "const p = page(); p.over(p.block('crun1')); const n = p.rack.reads; p.over(p.block('crun1')); p.over(p.block('crun1'));", "p.rack.reads - n", "0",
     "B1: a pointer that moves over the same build does not touch the page"),
    ("left_page", "const p = page(); p.over(p.block('crun1')); p.send('mouseout', { relatedTarget: {} }); const a = p.lit(); p.leave();", "[a, p.lit()]",
     '[["crun1", "crun1", "crun1", true], ["", "", "", false]]', "B1: a pointer that left the page shows nothing; one that crossed an edge inside it changes nothing"),
    ("places", "", "drawn(one(20, 60, 80))[0]", '[["soft", 30, 70, false], ["hard", 30, 90, false]]',
     "B1: the lines keep their places and length: from what the kernel charges to the limit, after the system's share"),
    # ── Б2 ──
    ("words_live", "", "await inEach(() => words(lane(head()).under)[0].said)",
     json.dumps({"en": ["slows down past 44.0", "at most 48.4"], "ru": ["замедлится после 44,0", "не больше 48,4"], "de": ["langsamer ab 44,0", "höchstens 48,4"],
                 "es": ["se ralentiza a partir de 44,0", "como máximo 48,4"], "zh": ["超过 44.0 会变慢", "最多 48.4"], "ar": ["يتباطأ بعد 44.0", "بحد أقصى 48.4"]}),
     "B2: the words of the accepted picture, in the six languages"),
    ("same_figures", '''const h = head([runs("c1", 1, 1024, 20, limits(20, 43.96, 128.04))], { over: RAM(200, 30) }), l = lane(h);
        const hover = l.blocks.find((b) => b.cellId === "c1").title;''', '[words(l.under)[0].said.map((w) => /[\\d.]+$/.exec(w)[0]).map((n) => [n, hover.includes(`: ${n} GiB`)])]', '[[["44.0", true], ["128.0", true]]]',
     "B2: the figures are the ones of the block's hover, rounded alike"),
    ("words_at_ends", "", "words(lane(one(20, 60, 80)).under)[0].style", '"--limit-a: 70%; --limit-b: 90%"', "B2: each word is given the end of its line"),
    ("heard_once", "const l = new (await import('../static/js/ui-parts.js')).Lane(lane(head()));", '[/<div class="ui-lane-under" aria-hidden="true">/.test(l.html()), /<div class="ui-lane-overlay" aria-hidden="true">/.test(l.html())]', "[true, true]",
     "B2: a screen reader hears the limits once, in the name of the block: the lines and the words under the bar are the eyes'"),
    # ── Б3 ──
    ("outside_the_bar", "const html = new (await import('../static/js/ui-parts.js')).Lane(lane(head())).html(); const bar = html.indexOf('<div class=\"ui-lane-bar\">'), under = html.indexOf('<div class=\"ui-lane-under\"');",
     "[bar >= 0 && under > bar, html.slice(bar, under).split('<div').length - html.slice(bar, under).split('</div>').length]", "[true, 0]",
     "B3: the words stand after the bar and not in it: the bar cuts off everything past its edge"),
    ("other_lanes", "", "head().map.lanes().map((l) => [l.device, l.under === undefined || l.under === null])", '[["card", true], ["card", true], ["ram", false]]', "B3: no other lane is given the room for words"),
    # ── Б4 ──
    ("readings", '''const p = page(); p.over(p.block("crun1")); const live = new MachineHeadLive(); const seen = [];
        for (let i = 0; i < 2; i += 1) { p.draw(); const bare = p.lit(); live.patch(p.root, head()); seen.push([bare[0], p.lit()]); }''', "seen",
     '[["", ["crun1", "crun1", "crun1", true]], ["", ["crun1", "crun1", "crun1", true]]]', "B4: a reading writes the lines anew, and in the same turn they are shown again: the pointer stands still"),
    ("whole_drawing", 'const p = page(); p.over(p.row("crun2")); MachinePanes.replace(p.root, "<new>");', "p.lit()", '["crun2", "crun2", "crun2", true]',
     "B4: a drawing of the whole page keeps the light of the build under the pointer"),
    ("gone_build", '''const p = page(); p.over(p.block("crun3")); p.draw(head(RUNNING().slice(0, 2))); new MachineHeadLive().patch(p.root, head()); const off = [p.lit(), p.rack.dataset.laneLit || ""];
        p.draw(); new MachineHeadLive().patch(p.root, head());''', "[off, p.lit()]",
     '[[["", "", "", false], ""], ["crun3", "crun3", "crun3", true]]', "B4: a build that left the page takes its light with it, and nothing else is dimmed for it; back under the pointer, it is lit"),
    ("limits_moved", '''const p = page(), live = new MachineHeadLive(), overlay = { innerHTML: "" }, under = { innerHTML: "" };
        const ram = { querySelector: (sel) => ({ ".ui-lane-overlay": overlay, ".ui-lane-under": under })[sel] || null, querySelectorAll: () => [] };
        const fill = (h) => { const lanes = h.map.lanes(); MachineHeadLive.fill({ querySelectorAll: (sel) => (sel === ".ui-lane" ? [{}, {}, ram] : []) }, lanes, []); return [lines(overlay.innerHTML).length, words(under.innerHTML).map((w) => w.said).flat()]; };''',
     "[fill(one(20, 60, 80)), fill(one(20, 50, 80)), fill(one(null, 60, 80))]", '[[2, ["slows down past 60.0", "at most 80.0"]], [2, ["slows down past 50.0", "at most 80.0"]], [0, []]]',
     "B4: a limit that changed changes its words on the lane that stays; a scope nobody reads takes them away"),
    # ── Б5 ──
    ("keyboard", '''const p = page(), row = p.row("crun1"), block = p.block("crun2"); p.focus(row); const a = p.lit(); p.focus(block); const b = p.lit(); p.focus(null);''', "[a, b, p.lit()]",
     '[["crun1", "crun1", "crun1", true], ["crun2", "crun2", "crun2", true], ["", "", "", false]]', "B5: the keyboard's focus on a row or a block shows the same, and leaves with it"),
    ("latest_wins", '''const p = page(); p.over(p.block("crun1")); p.focus(p.row("crun2")); const key = p.lit()[0]; p.over(p.block("crun3")); const mouse = p.lit()[0]; p.over(p.nothing);''', "[key, mouse, p.lit()[0]]",
     '["crun2", "crun3", "crun2"]', "B5: of the pointer and the keyboard the latest is shown; the pointer gone, the one the keyboard stands on"),
    ("moved_within", '''const p = page(), on = p.block("crun1"); p.over(on); p.focus(p.row("crun2")); const key = p.lit()[0]; p.within(on);''', "[key, p.lit()[0]]", '["crun2", "crun1"]',
     "B5: a mouse that moves again inside the build it lies on takes the light back from the keyboard"),
    ("still_mouse", '''const p = page(); p.over(p.row("crun3")); p.focus(p.row("crun1")); p.slides(p.row("crun2")); const key = p.lit()[0]; p.focus(null);''', "[key, p.lit()[0]]", '["crun1", "crun2"]',
     "B5: rows that slide under a mouse that stands still take nothing from the keyboard; the focus gone, the row under the mouse is lit"),
    ("focus_elsewhere", '''const p = page(); p.over(p.block("crun1")); p.focus({ keyed: true, closest: () => null, matches: () => true });''', "p.lit()[0]", '"crun1"',
     "B5: a focus that went to no build takes nothing from the pointer"),
    ("keyboard_reading", '''const p = page(); p.focus(p.row("crun1")); p.draw(); p.doc.activeElement = p.row("crun1"); p.doc.activeElement.keyed = true; new MachineHeadLive().patch(p.root, head());''', "p.lit()",
     '["crun1", "crun1", "crun1", true]', "B5: a reading keeps the lines of the build the keyboard stands on"),
    ("clicked", '''const p = page(); p.over(p.block("crun1")); p.focus(p.block("crun1"), false); const on = p.lit()[0]; p.over(p.nothing); const off = p.lit()[0]; new MachineHeadLive().patch(p.root, head());''', "[on, off, p.lit()[0]]",
     '["crun1", "", ""]', "B5: a click leaves its focus on the block without the ring of the keys: the pointer gone, no lines"),
    ("touch", '''const p = page(); p.touch(p.block("crun1")); const a = p.lit(); p.draw(); new MachineHeadLive().patch(p.root, head()); const b = p.lit(); p.touch(p.row("crun2")); const c = p.lit(); p.touch(p.nothing);''',
     "[a, b, c, p.lit()]", '[["crun1", "crun1", "crun1", true], ["crun1", "crun1", "crun1", true], ["crun2", "crun2", "crun2", true], ["", "", "", false]]',
     "B5: a touch shows the build it came to and a reading leaves it so; a touch elsewhere takes the lines away"),
    ("touch_aside", '''const p = page(); p.touch(p.block("crun1")); p.send("pointerdown", { target: p.nothing, pointerType: "touch" }); const finger = p.lit()[0]; p.over(p.block("crun1")); p.send("pointerdown", { target: p.nothing, pointerType: "mouse" });''',
     "[finger, p.lit()[0], p.root.pointerdown]", '["", "crun1", true]', "B5: a finger put elsewhere is enough, before any click, and no handler of the page can hide it; a mouse button is no touch"),
    # ── Б6 ──
    ("chosen", '''const h = head(RUNNING(), { chosen: "crun1" }), p = page(h); new MachineHeadLive().patch(p.root, h);''',
     '[p.lit(), h.map.lanes().at(-1).blocks.filter((b) => b.on).map((b) => b.cellId), /ui-lane-limit[^>]*is-(shown|on|lit)/.test(lane(h).overlay + lane(h).under)]', '[["", "", "", false], ["crun1"], false]',
     "B6: the chosen build shows no lines while the pointer is elsewhere"),
    # ── Б7 ──
    ("no_limit", "", "[drawn(one(20, null, null)), drawn(one(null, 60, 80)), drawn(one(20, null, 80)), drawn(one(20, 60, null))]",
     '[[[], []], [[], []], [[["hard", 30, 90, false]], ["at most 80.0"]], [[["soft", 30, 70, false]], ["slows down past 60.0"]]]',
     "B7: a limit the build has not, or nobody read, has neither a line nor a word; the other one stands alone"),
    ("alone_at_its_end", "", "words(lane(one(20, null, 80)).under)[0].style", '"--limit-a: 90%"', "B7: a word that stands alone ends at its own line's end"),
    ("equal", "", "drawn(one(20, 60, 60))", '[[["soft", 30, 70, false]], ["slows down past 60.0"]]', "B7: equal limits are one line and one word"),
    ("off_scale", "", "[drawn(one(20, 60, 120)), words(lane(one(20, 60, 120)).under)[0].style, drawn(one(20, 110, 120))]",
     '[[[["soft", 30, 70, false], ["hard", 30, 100, true]], ["slows down past 60.0", "at most 120.0"]], "--limit-a: 70%; --limit-b: 100%", [[["soft", 30, 100, true], ["hard", 30, 100, true]], ["slows down past 110.0", "at most 120.0"]]]',
     "B7: a limit past the end of the lane is a line to the edge with no tick, and the word still says its figure"),
    ("past_the_lane", "", "drawn(one(40, 60, 80, { system: 70 }))", '[[["soft", 100, 100, true], ["hard", 100, 100, true]], ["slows down past 60.0", "at most 80.0"]]',
     "B7: where what the kernel charges ends past the lane already, the lines have no length and the words still say the figures"),
    ("order", "", "[drawn(one(20, 80, 60)), words(lane(one(20, 80, 60)).under)[0].style]", '[[[["soft", 30, 90, false], ["hard", 30, 70, false]], ["at most 60.0", "slows down past 80.0"]], "--limit-a: 70%; --limit-b: 90%"]',
     "B7: a hard limit below the soft one keeps each word under its own line"),
    # ── Б8 ──
    ("hovers", 'const h = head(), hover = () => head().map.lanes().at(-1).blocks.find((b) => b.cellId === "crun1").title;', "[hover(), await (async () => { await setLang('ru'); try { return hover(); } finally { await setLang('en'); } })()]",
     json.dumps(["Lab/crun1 · 17.4 GiB · RSS of its processes · RAM charged to this assembly’s scope: 17.4 GiB. MemoryHigh (dashed): 44.0 GiB. 26.6 GiB of headroom. Above it, the kernel reclaims pages from the assembly and can slow it down. MemoryMax (hard limit): 48.4 GiB. 31.0 GiB of headroom. This limit has a solid mark when it differs from MemoryHigh. Other processes can use the available RAM. These limits reserve no RAM. — click to choose",
                 "Lab/crun1 · 17,4 ГиБ · RSS её процессов · Ядро учитывает за сборкой 17.4 ГиБ RAM. MemoryHigh (пунктир): 44.0 ГиБ. Запас 26.6 ГиБ. Выше этого предела ядро освобождает страницы сборки. Сборка может замедлиться. MemoryMax (жёсткий предел): 48.4 ГиБ. Запас 31.0 ГиБ. Если предел отличается от MemoryHigh, его показывает сплошная линия. Другие процессы могут использовать доступную RAM. Пределы не резервируют память. — щёлкните, чтобы выбрать"]), "B8: the hover of a block is the words it was"),
]


class LaneCss:
    """The styles the light relies on: what the page hides, what shows it, and that the words take no room of their own."""

    def __init__(self):
        css = "\n".join((ROOT / "static" / "css" / name).read_text(encoding="utf-8") for name in ("ui.css", "machine.css"))
        self.rules = CssRules.rules(CssRules.split(css)[0])

    def says(self, selector):
        return {name: value for one, body in self.rules if selector in [part.strip() for part in one.split(",")] for name, value in body.items()}

    def check(self):
        under = self.says(".ui-lane-under")
        bad = [message for ok, message in (
            (self.says(".ui-lane-limit:not(.is-lit)").get("display") == "none", "B1: a line that is not lit is not drawn"),
            (self.says(".ui-lane-limit-words:not(.is-lit)").get("display") == "none", "B1: words that are not lit are not drawn"),
            (under.get("position") == "absolute" and under.get("pointer-events") == "none", "B3: the words take no room of the lane and no press"),
            (self.says(".machine-rack-lanes .ui-lane:has(.train-length:not(:empty)) .ui-lane-under").get("visibility") == "hidden",
             "B3: the bar hidden under the train's strip hides its words too"),
        ) if not ok]
        for message in bad:
            print("  FAIL " + message)
        return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(run("ram lane limits", "_js_ram_lane_limits_probe.mjs", PREAMBLE, PINS) or LaneCss().check())
