#!/usr/bin/env python3
"""Value snapshot: the parts' strips take the mouse wheel (static/js/ui-strips.js, UiStrips; issue #115).

A strip (ui-parts.js Strip, ui.css .ui-strip) is a row of parts that scrolls only sideways: the head of the list of models on a machine's
page holds its filters and pills of work in one (the owner, 2026-11-15: «это давай в одну строку, а не в 3. Пусть прокрутка будет»). A
mouse with no tilt wheel could not reach what lies past its edge, so a turn up or down moves it sideways. Pinned by value, each claim
with its negative:
  * where a turn leaves a strip (`slide`): moved by the turn's pixels, its lines (16 px each) or its pages (the strip's width), never past
    either end; no turn of the strip's (null) for a sideways turn — the browser scrolls that one itself —, for a strip whose parts all fit,
    and for a strip at its end that way: the page under it scrolls then, or a strip coming under the pointer would stop the page. Within a
    pixel of its end is its end: on the stand a strip stopped at 734.5 of the 735 its whole widths said, and kept every turn at its end;
  * a turn that is the strip's moves it and is kept from the page (`turn`, preventDefault); one that is not leaves the strip and the page
    alone;
  * the strip the pointer comes onto takes a wheel listener of its own, once an element (`reach`): one that may cancel a scroll on the
    document would make the browser wait for the page's script before any scroll at all; a pointer over no strip binds nothing; the
    document has one mouseover listener, bound once (`bind`);
  * one hook: the attribute UiStrips finds a strip by is the one ui-parts.js Strip writes, and the one machine-head.js MachinePanes keeps a
    strip's place by across a drawing; main.js binds the strips once, beside the menus.

The module is loaded FOR REAL, on stand-ins for the elements.

Run: python3 scripts/test_js_ui_strips.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r'''
import "./_js_globals.mjs";
const { UiStrips } = await import("../static/js/ui-strips.js");
const { Strip } = await import("../static/js/ui-parts.js");
const out = {};
const at = (left, room, width = 300) => ({ left, room, width });
out.slide = {
  down: UiStrips.slide({ deltaY: 100 }, at(0, 500)),
  up: UiStrips.slide({ deltaY: -40 }, at(100, 500)),
  lines: UiStrips.slide({ deltaY: 3, deltaMode: 1 }, at(0, 500)),
  pages: UiStrips.slide({ deltaY: 1, deltaMode: 2 }, at(0, 500, 300)),
  pastEnd: UiStrips.slide({ deltaY: 900 }, at(400, 500)),
  pastStart: UiStrips.slide({ deltaY: -900 }, at(100, 500)),
  small: UiStrips.slide({ deltaY: 0.5 }, at(100, 500)),
  sideways: UiStrips.slide({ deltaX: 40, deltaY: 10 }, at(100, 500)),
  even: UiStrips.slide({ deltaX: 30, deltaY: -30 }, at(100, 500)),
  fits: UiStrips.slide({ deltaY: 100 }, at(0, 0)),
  fitsHalf: UiStrips.slide({ deltaY: 100 }, at(0, 0.5)),
  atEnd: UiStrips.slide({ deltaY: 100 }, at(500, 500)),
  atEndHalf: UiStrips.slide({ deltaY: 100 }, at(734.5, 735)),
  nearEnd: UiStrips.slide({ deltaY: 100 }, at(733, 735)),
  atEndBack: UiStrips.slide({ deltaY: -100 }, at(500, 500)),
  atStart: UiStrips.slide({ deltaY: -100 }, at(0, 500)),
  atStartOn: UiStrips.slide({ deltaY: 100 }, at(0, 500)),
  none: UiStrips.slide({}, at(100, 500)),
  nothing: UiStrips.slide(undefined, undefined),
};
// A strip of stand-ins: its scroll and widths as the browser says them.
const strip = (left, scrollWidth, clientWidth) => ({ scrollLeft: left, scrollWidth, clientWidth });
const wheel = (o) => ({ ...o, prevented: 0, preventDefault() { this.prevented += 1; } });
const turned = (s, e) => { const took = UiStrips.turn(e, s); return [took, e.prevented, s.scrollLeft]; };
out.turn = {
  taken: turned(strip(10, 900, 300), wheel({ deltaY: 120 })),
  lines: turned(strip(0, 900, 300), wheel({ deltaY: 2, deltaMode: 1 })),
  sideways: turned(strip(10, 900, 300), wheel({ deltaX: 50, deltaY: 5 })),
  fits: turned(strip(0, 300, 300), wheel({ deltaY: 120 })),
  atEnd: turned(strip(600, 900, 300), wheel({ deltaY: 120 })),
  atStart: turned(strip(0, 900, 300), wheel({ deltaY: -120 })),
  noStrip: UiStrips.turn(wheel({ deltaY: 120 }), null),
};
// The document and its elements: a strip under the pointer, a part inside it, a part outside any strip.
class El {
  constructor(attrs = {}, parent = null) { this.attrs = attrs; this.parent = parent; this.listeners = []; }
  matches(sel) { return sel === "[data-ui-strip]" && Object.prototype.hasOwnProperty.call(this.attrs, "data-ui-strip"); }
  closest(sel) { for (let n = this; n; n = n.parent) if (n.matches(sel)) return n; return null; }
  addEventListener(type, fn, opts) { this.listeners.push({ type, fn, opts }); }
}
const heard = [];
const doc = { addEventListener: (type, fn, opts) => heard.push({ type, fn, opts }) };
const strips = new UiStrips(doc);
strips.bind();
strips.bind();
out.bind = heard.map(({ type, opts }) => [type, opts ?? null]);
const one = new El({ "data-ui-strip": "machine-models" }), pill = new El({}, one), away = new El({});
const reached = strips.reach(pill);
out.reach = {
  first: reached === one,
  again: strips.reach(pill),
  itself: strips.reach(one),
  listeners: one.listeners.map(({ type, opts }) => [type, opts]),
  away: strips.reach(away),
  awayListeners: away.listeners.length,
  nothing: strips.reach(null),
};
// The listener reach gave is the strip's turn: a wheel over the strip moves it.
Object.assign(one, { scrollLeft: 0, scrollWidth: 800, clientWidth: 200 });
const over = wheel({ deltaY: 90 });
one.listeners[0].fn(over);
out.reach.wheel = [over.prevented, one.scrollLeft];
// A strip drawn anew is another element: the pointer coming onto it gives it a listener of its own.
const fresh = new El({ "data-ui-strip": "machine-models" });
out.reach.fresh = strips.reach(new El({}, fresh)) === fresh && fresh.listeners.length === 1;
// Through the document: a pointer that comes onto a part of a strip.
const viaDoc = new El({ "data-ui-strip": "other" });
heard[0].fn({ target: new El({}, viaDoc) });
out.reach.viaDoc = viaDoc.listeners.length;
out.noDoc = (() => { const s = new UiStrips(undefined); s.bind(); return s.bound; })();
out.hook = { drawn: new Strip({ key: "machine-models" }).html(), selector: UiStrips.STRIP };
''' + emit("out")


def main():
    node = find_node()
    if node is None:
        print("js ui-strips: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_ui_strips.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT,
                              env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js ui-strips: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:2000])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])

    print("where a turn of the wheel leaves a strip:")
    sl = got["slide"]
    check(sl["down"] == 100 and sl["up"] == 60, "a turn down moves the strip right by its pixels, a turn up moves it left")
    check(sl["lines"] == 48 and sl["pages"] == 300, "a turn counted in lines moves 16 px a line; one counted in pages, the strip's width")
    check(sl["pastEnd"] == 500 and sl["pastStart"] == 0, "never past either end: a long turn stops at the room the strip has, and at its start")
    check(sl["small"] == 100.5, "a turn of half a pixel is the strip's too: a slow swipe never flickers between the strip and the page")
    check(sl["sideways"] is None and sl["even"] is None,
          "negative: a sideways turn, or one as much sideways as down, is not the strip's: the browser scrolls a sideways swipe itself")
    check(sl["fits"] is None and sl["fitsHalf"] is None, "negative: a strip whose parts all fit takes no turn: the page under it scrolls")
    check(sl["atEnd"] is None and sl["atStart"] is None,
          "negative: at its end that way the turn is the page's — a strip that kept every turn would stop the page as it came under the pointer")
    check(sl["atEndHalf"] is None and sl["nearEnd"] == 735,
          "within a pixel of its end is its end (734.5 of 735, seen on the stand); two pixels short, it still moves the rest of the way")
    check(sl["atEndBack"] == 400 and sl["atStartOn"] == 100, "from either end the turn the other way is the strip's")
    check(sl["none"] is None and sl["nothing"] is None, "negative: no turn at all moves nothing, and says it is no turn of the strip's")

    print("a turn over a strip:")
    tu = got["turn"]
    check(tu["taken"] == [True, 1, 130] and tu["lines"] == [True, 1, 32], "the strip's turn moves it and is kept from the page (preventDefault once)")
    for name, why in (("sideways", "a sideways turn"), ("fits", "a strip whose parts all fit"), ("atEnd", "a turn past its end"),
                      ("atStart", "a turn back past its start")):
        check(tu[name][0] is False and tu[name][1] == 0, f"negative: {why} is left to the browser and the page: nothing prevented")
    check(tu["fits"][2] == 0 and tu["atEnd"][2] == 600 and tu["sideways"][2] == 10, "negative: and the strip stays where it stood")
    check(tu["noStrip"] is False, "negative: no strip, no turn")

    print("who takes the wheel:")
    check(got["bind"] == [["mouseover", None]], "the document listens once, for the pointer coming onto a strip — bound twice, it listens once; no wheel listener on it")
    rc = got["reach"]
    check(rc["first"] is True and rc["listeners"] == [["wheel", {"passive": False}]],
          "the strip the pointer comes onto takes a wheel listener of its own, one that may keep the turn from the page")
    check(rc["again"] is None and rc["itself"] is None and len(rc["listeners"]) == 1, "negative: once an element — the pointer coming back gives no second listener")
    check(rc["away"] is None and rc["awayListeners"] == 0 and rc["nothing"] is None, "negative: a pointer over no strip binds nothing")
    check(rc["wheel"] == [1, 90], "the listener is the strip's turn: a wheel over it moves it, and the page is kept out")
    check(rc["fresh"] is True, "a strip drawn anew is another element, and takes a listener of its own when the pointer comes onto it")
    check(rc["viaDoc"] == 1, "the document's mouseover finds the strip from a part inside it")
    check(got["noDoc"] is False, "negative: with no document nothing is bound (a module read in node)")

    print("one hook:")
    hook = got["hook"]
    attribute = hook["selector"].strip("[]")
    check(hook["selector"] == "[data-ui-strip]" and f' {attribute}="machine-models"' in hook["drawn"],
          "the attribute UiStrips finds a strip by is the one ui-parts.js Strip writes, with the strip's name")
    head = (ROOT / "static/js/machine-head.js").read_text(encoding="utf-8")
    main_js = (ROOT / "static/js/main.js").read_text(encoding="utf-8")
    check(head.count("root?.querySelectorAll?.(UiStrips.STRIP)") == 2 and "data-ui-strip" not in head,
          "machine-head.js MachinePanes keeps a strip's place by the same selector, read from UiStrips, not written again")
    check('import { UI_STRIPS } from "./ui-strips.js";' in main_js and main_js.count("UI_STRIPS.bind();") == 1,
          "main.js binds the strips once")

    print()
    if _fail:
        print(f"js ui-strips FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg)
        return 1
    print("js ui-strips OK: the wheel turns a strip sideways while it has room that way; the page keeps the rest; one listener a strip")
    return 0


if __name__ == "__main__":
    sys.exit(main())
