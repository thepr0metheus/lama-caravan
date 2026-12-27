#!/usr/bin/env python3
"""How high the bars of the «Quant» step stand and which lines of memory are drawn over them, as a table (issue #749; quant-scale.js).

The picture answers one question: does the file go into a card. So the bars and the lines are of one scale, and what is drawn over the bars is
only what they can be compared with. The rule is the accepted mock-up's (`scale`):
  * the tallest bar sets the height — but a file of full precision (F16, BF16, F32) more than 1.4 times the next one is cut: it is drawn as if it
    were 1.12 of that one, and stands to the very top, so it is above every line;
  * a card's line is drawn when it is no higher than 1.7 of the tallest bar, the line of all the cards together when no higher than 1.25;
  * of the lines under the smallest file only the highest stays;
  * no line fits: the smallest card is named as standing above the chart;
  * a card that says no memory has no line, and the sum with it is not known either; equal cards are one line.

Run: python3 scripts/test_js_quant_scale.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import emit  # noqa: E402
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
A, B = {"name": "RTX 3090", "gib": 24}, {"name": "RTX 5090", "gib": 31.8}
QUIET, C = {"name": "RTX 4090", "gib": None}, {"name": "RTX 6000", "gib": 48}
#: The files' sizes — a number, or [number, True] for one of full precision —, the machine's cards, and what is drawn: the lines from the lowest,
#: the card named above the chart, the sizes of the files that are cut.
CASES = {
    # The mock-up's fillings.
    "two lines": ([10, 20, 33.5, [57, True]], [A, B], ["RTX 3090 · 24,0\u00a0ГиБ", "RTX 5090 · 31,8\u00a0ГиБ"], "", [57]),
    "the sum too": ([14.6, 30, 46, 84.8], [A, B], ["RTX 3090 · 24,0\u00a0ГиБ", "RTX 5090 · 31,8\u00a0ГиБ", "обе карты · 55,8\u00a0ГиБ"], "", []),
    "all above the sum": ([140.1, 268.2, 304], [A, B], ["обе карты · 55,8\u00a0ГиБ"], "", []),
    "none fits": ([3.2, 4.7, 8], [A, B], [], "RTX 3090 · 24,0\u00a0ГиБ, выше графика", []),
    # One of the cards is low enough, the other is not.
    "one line": ([10, 16], [A, B], ["RTX 3090 · 24,0\u00a0ГиБ"], "", []),
    # The edges of the two rules: 24 / 1.7 = 14.118, 55.8 / 1.25 = 44.64.
    "just reaches": ([14.12], [A, B], ["RTX 3090 · 24,0\u00a0ГиБ"], "", []),
    "just short": ([14.11], [A, B], [], "RTX 3090 · 24,0\u00a0ГиБ, выше графика", []),
    "the sum just reaches": ([20, 44.64], [A, B], ["RTX 3090 · 24,0\u00a0ГиБ", "RTX 5090 · 31,8\u00a0ГиБ", "обе карты · 55,8\u00a0ГиБ"], "", []),
    "the sum just short": ([20, 44.63], [A, B], ["RTX 3090 · 24,0\u00a0ГиБ", "RTX 5090 · 31,8\u00a0ГиБ"], "", []),
    # Lines under the smallest file: the highest of them alone.
    "two under": ([33, 40], [A, B], ["RTX 5090 · 31,8\u00a0ГиБ"], "", []),
    "one under": ([25, 40], [A, B], ["RTX 3090 · 24,0\u00a0ГиБ", "RTX 5090 · 31,8\u00a0ГиБ"], "", []),
    "a line at the smallest": ([24, 40], [A, B], ["RTX 3090 · 24,0\u00a0ГиБ", "RTX 5090 · 31,8\u00a0ГиБ"], "", []),
    # What is cut: the largest alone, of full precision alone, more than 1.4 times the next.
    "a cut reference": ([8, 10, [30, True]], [], [], "", [30]),
    "not cut at 1.4": ([10, [14, True]], [], [], "", []),
    "not cut, no reference": ([10, 15], [], [], "", []),
    "a file alone": ([[60, True]], [], [], "", []),
    "two references": ([10, [20, True], [40, True]], [], [], "", [40]),
    # A line lifts the chart: the reference goes under its top and is drawn as it is.
    "a line above it": ([10, [15, True]], [{"name": "RTX 2080", "gib": 18}], ["RTX 2080 · 18,0\u00a0ГиБ"], "", []),
    # The machine's cards.
    "no cards": ([10, 20], [], [], "", []),
    "one card": ([20, 40], [A], ["RTX 3090 · 24,0\u00a0ГиБ"], "", []),
    "one card says nothing": ([20, 60], [A, QUIET], ["RTX 3090 · 24,0\u00a0ГиБ"], "", []),
    "no card says anything": ([20, 60], [QUIET], [], "", []),
    "two equal": ([20, 60], [A, A], ["2 × RTX 3090 · 24,0\u00a0ГиБ", "обе карты · 48,0\u00a0ГиБ"], "", []),
    "two equal, small files": ([3, 5], [A, A], [], "2 × RTX 3090 · 24,0\u00a0ГиБ, выше графика", []),
    "three": ([20, 90], [A, B, C], ["RTX 3090 · 24,0\u00a0ГиБ", "RTX 5090 · 31,8\u00a0ГиБ", "RTX 6000 · 48,0\u00a0ГиБ", "все карты · 103,8\u00a0ГиБ"], "", []),
    "three, two equal": ([20, 90], [A, B, A], ["2 × RTX 3090 · 24,0\u00a0ГиБ", "RTX 5090 · 31,8\u00a0ГиБ", "все карты · 79,8\u00a0ГиБ"], "", []),
    "a card with no name": ([20], [{"name": "", "gib": 24}], ["24,0\u00a0ГиБ"], "", []),
    # No file says its size: there is nothing to compare a line with.
    "no sizes": ([None, None], [A, B], [], "", []),
    "nothing": ([], [A, B], [], "", []),
}
PROBE = r"""
import "./_js_globals.mjs";
const { LANG_KEY } = await import("../static/js/i18n-data.js");
localStorage.setItem(LANG_KEY, "ru");
const { initLanguage } = await import("../static/js/i18n.js");
await initLanguage();
const { QuantScale } = await import("../static/js/quant-scale.js");
const CASES = JSON.parse(""" + repr(json.dumps(CASES)) + r""");
const out = {};
for (const [name, [sizes, cards]] of Object.entries(CASES)) {
  const files = sizes.map((one) => (Array.isArray(one) ? { gib: one[0], reference: one[1] } : { gib: one, reference: false }));
  const scale = new QuantScale(files, cards);
  out[name] = { lines: scale.lines.map((one) => [one.words, scale.height(one.gib)]), above: scale.above, cut: files.filter((one) => scale.cuts(one.gib)).map((one) => one.gib),
    heights: files.map((one) => scale.height(one.gib)) };
}
""" + emit("out")


def scales():
    node = find_node()
    if node is None:
        return None
    path = ROOT / "scripts" / ".probe_quant_scale.tmp.mjs"
    path.write_text(PROBE, encoding="utf-8")
    try:
        done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path), capture_output=True, text=True, cwd=ROOT, timeout=90,
                              env={**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "", "TZ": "UTC"})
    finally:
        path.unlink(missing_ok=True)
    if done.returncode:
        raise SystemExit(done.stdout[-2000:] + done.stderr[-4000:])
    return json.loads(done.stdout)


def wrong(name, got):
    """What is drawn and is not what the table says; "" where all of it is."""
    sizes, _, lines, above, cut = CASES[name]
    if [words for words, _ in got["lines"]] != lines:
        return f"lines {got['lines']}"
    if got["above"] != above:
        return f"above {got['above']!r}"
    if got["cut"] != cut:
        return f"cut {got['cut']}"
    known = sorted((size[0] if isinstance(size, list) else size, height) for size, height in zip(sizes, got["heights"]) if size is not None)
    heights = [height for _, height in known]
    if any(height is not None for size, height in zip(sizes, got["heights"]) if size is None):
        return f"a bar of a size nobody knows: {got['heights']}"
    if heights != sorted(heights) or any(not 0 < height <= 100 for height in heights):
        return f"heights {known}"
    # One scale for the bars and the lines: a file is above a line on the picture where it is larger than the card, and only there.
    for words, line in got["lines"]:
        gib = float(words.split("·")[-1].split()[0].replace(",", "."))
        if any((size > gib) != (height > line) for size, height in known if abs(size - gib) > 0.05):
            return f"{words} stands at {line} among {known}"
    # And in it: the bars that are not cut are as high as they are large.
    whole = [(size, height) for size, height in known if size not in cut]
    if any(abs(height / size - whole[0][1] / whole[0][0]) > 0.01 for size, height in whole):
        return f"not one scale: {whole}"
    return "" if all(height == 100 for size, height in known if size in cut) else f"a cut bar does not stand to the top: {known}"


def main():
    got = scales()
    if got is None:
        print("quant scale: SKIPPED — no node")
        return 0
    failed = {name: said for name in CASES if (said := wrong(name, got[name]))}
    for name, said in failed.items():
        print(f"  FAIL {name}: {said}")
    # The highest line leaves room over it for its words, a chart of no lines a little of it.
    tops = {name: max([height for _, height in one["lines"]], default=0) for name, one in got.items()}
    room = {name: top for name, top in tops.items() if top > 87}
    if room:
        failed["room"] = room
        print(f"  FAIL no room for the words over the highest line: {room}")
    print(f"quant scale: {'FAILED' if failed else 'OK'} — {len(CASES) - len(failed)} of {len(CASES)} pictures as the rule draws them")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
