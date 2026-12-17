#!/usr/bin/env python3
"""Snapshot of static/js/rack-flow.js — the drops along the blocks of a cell that answers a request, on the rack of a machine's page.

The owner, 2026-11-08, picked variant A from the mockup (Papyrus caravan-machine-page-call): while a cell answers, the board's own drops run
along its blocks — on a card and in the RAM at once for a cell split over both — and go down when it stops. Loaded FOR REAL with
cable-flow.js (the drops' clock); what is pinned:

  * the tracks: one per request the cell answers, around the block's middle, up to four; none for a cell that answers none, not told,
    a fraction or a negative;
  * the runs: from end to end of the block, a little in from its edges; a track that would cross the block's figure runs up to it and
    on after it, each run clear at its own ends; a track that passes over or under the figure is not cut; a run too short for a drop
    is not drawn; a block with no figure has one run a track;
  * the markup: each run the board's twin (`cable-flow` paths both ways, a gradient), keyed by the cell, the lane, the track and the
    run under the rack's own scope; the tracks of one block stand at different places in the lap;
  * the drawing: a layer over the lanes made when missing, drawn from the blocks that say `data-calls`; a block that stops answering has
    its drops go down, and the layer forgets them after; a rack with nothing to draw and nothing going down is left untouched;
  * the scope: the rack's drawing does not end the drops of another layer (the board's cables), nor draw its going down.

Run: python3 scripts/test_js_rack_flow.py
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

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const { RackFlow } = await import(pathToFileURL(process.env.JS_ROOT + "/rack-flow.js").href);
const { CableFlow } = await import(pathToFileURL(process.env.JS_ROOT + "/cable-flow.js").href);
const NOW = 1000000;
const BOX = { left: 100, right: 400, top: 40, bottom: 66 };      // a block 300 px long, 26 px high: its middle at 53
const WORDS = { left: 230, right: 270, top: 47, bottom: 59, width: 40 };    // its figure, 40 px in the middle, 12 px high
// A rack as the page has it: lanes with blocks that say how many requests their cell answers, each with its rectangle and its figure's.
const rack = (blocks) => {
  const lanes = { children: [], html: "", svg: null, frame: { left: 10, top: 20, width: 900, height: 120 } };
  lanes.getBoundingClientRect = () => ({ ...lanes.frame, right: lanes.frame.left + lanes.frame.width, bottom: lanes.frame.top + lanes.frame.height });
  lanes.querySelectorAll = (sel) => (sel === ".ui-lane-blk[data-calls]" ? blocks.filter((b) => b.dataset.calls) : []);
  lanes.querySelector = (sel) => (sel === ":scope > .machine-rack-flow" ? lanes.svg : null);
  lanes.insertAdjacentHTML = (_where, html) => {
    lanes.made = (lanes.made || 0) + 1;
    const attrs = {};
    lanes.svg = { writes: 0, _html: "", setAttribute: (k, v) => { attrs[k] = v; }, attrs, made: html };
    Object.defineProperty(lanes.svg, "innerHTML", { get: () => lanes.svg._html, set: (v) => { lanes.svg._html = v; lanes.svg.writes += 1; } });
  };
  return lanes;
};
const block = (cell, lane, calls, rect, words) => ({
  dataset: { machinePick: cell, ...(calls ? { calls: String(calls) } : {}) },
  closest: (sel) => (sel === ".ui-lane" ? { dataset: { tId: lane } } : null),
  getBoundingClientRect: () => rect,
  querySelector: (sel) => (sel === "span" && words ? { getBoundingClientRect: () => words } : null),
});
const keysOf = (html) => [...html.matchAll(/<path class="cable-flow fwd[^"]*"/g)].length;
const delays = (html) => [...html.matchAll(/class="cable-flow fwd[^"]*" d="[^"]*" style="[^"]*animation-delay:-(\d+)ms/g)].map((m) => Number(m[1]));
const out = {};
"""

PINS = [
    ("tracks", '',
     '[1, 2, 3, 4, 7, 0, undefined, "2", 1.5, -1].map((n) => RackFlow.tracks(n))',
     '[[0],[-4.5,4.5],[-7,0,7],[-8.25,-2.75,2.75,8.25],[-8.25,-2.75,2.75,8.25],[],[],[-4.5,4.5],[0],[]]',
     "дорожка на каждый запрос вокруг середины блока, не больше четырёх; число строкой — то же число; дробь — целая часть; "
     "negative: 0, несказанное, отрицательное — ни одной"),
    ("one_request_goes_round_the_figure", 'CableFlow.reset();',
     'RackFlow.runs(BOX, WORDS, 1)',
     '[{"track":0,"part":"0","y":53,"x1":103,"x2":223},{"track":0,"part":"1","y":53,"x1":277,"x2":395}]',
     "один запрос: капли от края до края блока, чуть отступив от его краёв, и обходят надпись — бегут до неё и дальше после неё, по 7 px с каждой стороны"),
    ("both_name_and_number_clear", '',
     'RackFlow.runs(BOX, [{...WORDS,left:350,right:395},{...WORDS,left:105,right:170}], 1)',
     '[{"track":0,"part":"1","y":53,"x1":177,"x2":343}]',
     "когда имя и размер на разных концах отрезка, капли проходят между ними при обоих направлениях текста"),
    ("tracks_over_and_under_the_figure_are_whole", '',
     'RackFlow.runs(BOX, WORDS, 4).map((r) => [r.track, r.part, r.y])',
     '[[0,"whole",44.8],[1,"0",50.3],[1,"1",50.3],[2,"0",55.8],[2,"1",55.8],[3,"whole",61.3]]',
     "четыре запроса: крайние дорожки проходят над и под надписью целиком, средние её обходят"),
    ("no_figure_one_run", '',
     'RackFlow.runs(BOX, null, 2).map((r) => [r.track, r.part, r.x1, r.x2])',
     '[[0,"whole",103,395],[1,"whole",103,395]]',
     "блок без надписи — одна дорожка на запрос от края до края"),
    ("short_runs_are_not_drawn", '',
     '[RackFlow.runs({ left: 0, right: 20, top: 0, bottom: 26 }, null, 1), RackFlow.runs({ left: 0, right: 80, top: 0, bottom: 26 }, { left: 20, right: 60, top: 7, bottom: 19 }, 1).map((r) => r.part), '
     'RackFlow.runs(null, null, 1), RackFlow.runs(BOX, WORDS, 0)]',
     '[[],[],[],[]]',
     "boundary: прогон короче 16 px не рисуется — ни у узкого блока, ни у надписи почти во весь блок; negative: нет блока, нет запросов — ничего"),
    ("block_markup", 'CableFlow.reset();',
     '(() => { const html = RackFlow.blockHtml("c22035", "gpu-1", BOX, WORDS, 1, NOW); return [keysOf(html), html.includes(\'class="cable-flow back\'), '
     'html.includes("<linearGradient"), [...CableFlow.seen.keys()]]; })()',
     '[2,true,true,["rack:c22035|gpu-1|0|0","rack:c22035|gpu-1|0|1"]]',
     "разметка блока — двойник каната доски на каждый прогон, в обе стороны, с градиентом; ключи — своя область стойки, ячейка, полоса, дорожка, прогон"),
    ("tracks_stand_apart_in_the_lap", 'CableFlow.reset();',
     'delays(RackFlow.blockHtml("c1", "ram", BOX, null, 2, NOW))',
     '[220,30]',
     "две дорожки одного блока стоят в разных местах круга (сдвиг на полкруга), чтобы капли не стояли столбиками; negative для сдвига 0 — в cable-flow"),
    ("draw_makes_the_layer", 'CableFlow.reset();',
     '(() => { const lanes = rack([block("c22035", "gpu-1", 1, { left: 110, right: 410, top: 60, bottom: 86 }, { left: 240, right: 280, top: 67, bottom: 79, width: 40 }), '
     'block("c22035", "ram", 1, { left: 110, right: 700, top: 91, bottom: 117 }, null), block("c22036", "gpu-0", 0, { left: 110, right: 200, top: 29, bottom: 55 }, null)]); '
     'RackFlow.draw(lanes, NOW); return [lanes.made, lanes.svg.made, lanes.svg.attrs.viewBox, keysOf(lanes.svg.innerHTML), [...CableFlow.seen.keys()].sort()]; })()',
     '[1,"<svg class=\\"machine-rack-flow\\" aria-hidden=\\"true\\" focusable=\\"false\\"></svg>","0 0 900 120",3,'
     '["rack:c22035|gpu-1|0|0","rack:c22035|gpu-1|0|1","rack:c22035|ram|0|whole"]]',
     "стойка рисует слой, которого нет, — по блокам, что говорят data-calls: ячейка на карте и в RAM — капли на обоих её блоках; "
     "координаты — от слоя; negative: блок ячейки, что не отвечает, без капель"),
    ("stopped_goes_down_then_is_forgotten", 'CableFlow.reset();',
     '(() => { const b = block("c1", "ram", 1, { left: 110, right: 400, top: 60, bottom: 86 }, null); const lanes = rack([b]); RackFlow.draw(lanes, NOW); '
     'delete b.dataset.calls; RackFlow.draw(lanes, NOW + 100); const going = lanes.svg.innerHTML.includes("fading"); '
     'RackFlow.draw(lanes, NOW + 1200); return [going, keysOf(lanes.svg.innerHTML), [...CableFlow.seen.keys()].length, lanes.made]; })()',
     '[true,0,0,1]',
     "ячейка перестала отвечать — её капли гаснут (fading), за 900 мс уходят, и слой их забывает; слой не делается заново"),
    ("idle_rack_is_untouched", 'CableFlow.reset();',
     '(() => { const lanes = rack([block("c1", "ram", 0, BOX, null)]); RackFlow.draw(lanes, NOW); const none = lanes.svg; '
     'const busy = rack([block("c1", "ram", 1, BOX, null)]); RackFlow.draw(busy, NOW); busy.querySelectorAll = () => []; '
     'RackFlow.draw(busy, NOW + 2000); const going = busy.svg.writes; RackFlow.draw(busy, NOW + 3000); const cleared = busy.svg.writes; '
     'RackFlow.draw(busy, NOW + 4000); return [none, going, cleared, busy.svg.writes, busy.svg.innerHTML]; })()',
     '[null,2,3,3,""]',
     "negative: стойка, где никто не отвечает и ничего не гаснет, не трогается — слой не делается; погасшие капли стираются один раз, "
     "дальше слой не переписывается каждую секунду"),
    ("scope_keeps_other_layers", 'CableFlow.reset();',
     '(() => { CableFlow.round(); CableFlow.twin("M0 0H50", "", NOW, { key: "main:a", from: { x: 0, y: 0 }, to: { x: 50, y: 0 } }); '
     'RackFlow.draw(rack([block("c1", "ram", 1, BOX, null)]), NOW); const mainDrawn = CableFlow.drawn.has("main:a"); '
     'const lanes = rack([]); lanes.svg = null; const idle = rack([block("c1", "ram", 0, BOX, null)]); RackFlow.draw(idle, NOW + 100); '
     'return [mainDrawn, (idle.svg?.innerHTML || "").includes("main"), [...CableFlow.seen.keys()].sort()]; })()',
     '[true,false,["main:a","rack:c1|ram|0|whole"]]',
     "своя область ключей: рисунок стойки не гасит капли каната доски и не рисует их угасание у себя"),
]

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 11:
        print(f"js rack-flow FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js rack-flow: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0

    def blocks(pins, sink):
        return [f"try {{ {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} "
                f"catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}"
                for pid, setup, expr, _exp, _msg in pins]

    # Pins don't depend on each other: the same set run in reverse order must give the same values.
    probe = (PREAMBLE + "\n".join(blocks(PINS, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(PINS)), "rev"))
             + emit("{ out, rev }"))
    harness = ROOT / "scripts" / "_js_harness.mjs"
    path = ROOT / "scripts" / ".probe_js_rack_flow.tmp.mjs"
    path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n,utils",
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(
            probe_args(node, harness, path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout)
        print(run.stderr)
        print(f"js rack-flow FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("капли по блокам стойки: дорожки, обход надписи, разметка, слой, угасание, своя область ключей:")
    for pid, _s, _e, expected, msg in PINS:
        want, have = json.loads(expected), got.get(pid, "\0missing")
        check(have == want, msg if have == want else
              f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:400]}"
              f"\n        получено  {json.dumps(have, ensure_ascii=False)[:400]}")
        if have != rev.get(pid, "\0missing"):
            _fail.append(f"пин {pid} зависит от порядка")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print(f"js rack-flow OK: настоящие модули в node, {len(PINS)} пинов значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
