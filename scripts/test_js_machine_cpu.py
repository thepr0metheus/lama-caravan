#!/usr/bin/env python3
"""Actual machine-cpu.js: a machine's processor and its memory, the first row of its Compute panel, by value (issue #82).

The row said "CPU 0.9%" in its head and drew the machine's RAM as the bar under it: on the main board 49.6 of 60.5 GB read as a processor at
82%, and the row's hover word told of the cells on the processor. What is pinned, on the real module (its words from en.js):
  - the processor keeps its own figure, its load, in the head; a load the scout did not measure is no figure, not "0%";
  - the RAM is a line of its own: its word, its bar, its figures — the bar is in that line and not under the head; the line's hover word says
    what is in use of what there is; a RAM that is not measured draws no fill (an empty bar would say "nothing in use") and says so;
  - the cells' hint is on the cells, and the row as a whole has no hover word; a machine with no cell on its processor draws no cells' line;
  - the live patch writes the same row again: after a patch the hooks hold what a drawing of the new reading holds.

Run: python3 scripts/test_js_machine_cpu.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent


def _en(key):
    """A string the pins expect, read out of static/js/i18n/en.js."""
    text = (ROOT / "static" / "js" / "i18n" / "en.js").read_text(encoding="utf-8")
    m = re.search(r'^\s*' + re.escape(key) + r':\s*(".*"),\s*$', text, re.M)
    return json.loads(m.group(1))


WORDS = {key: _en(key) for key in ("nodeCpuLoadTitle", "nodeRamTitle", "nodeRamUnmeasured", "topologyCpuCellsHint")}

PROBE = r'''
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const { MachineCpu } = await import(pathToFileURL(process.env.JS_ROOT + "/machine-cpu.js").href);
const W = JSON.parse(process.env.WORDS);
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
const esc = (s) => String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replaceAll("'", "&#39;");
const norm = (s) => String(s).replace(/\s+/g, " ").trim();
const box = (loadPct, ram) => ({ cpu: { loadPct, ...(ram === undefined ? {} : { ram }) } });
const LIVE = box(0.9, { usedGb: 49.6, totalGb: 60.5 });

// The head, the cells' line and the RAM's line of a drawn row, read back by value.
const read = (html) => {
  const h = norm(html);
  const head = (h.match(/<div class="node-gpu-head">(.*?)<\/div>/) || [])[1] ?? null;
  const line = h.match(/<div class="node-ram-line" data-live-ramline title="([^"]*)"> <span class="node-ram-word">([^<]*)<\/span> <div class="node-ram-bar" data-live-cpurambar><span( hidden)? style="width:([^"]*)"><\/span><\/div> <span class="node-ram-figures" data-live-cpuram>([^<]*)<\/span> <\/div>/);
  const cells = h.match(/<div class="node-gpu-meta"><span class="node-gpu-ports" title="([^"]*)">([^<]*)<\/span><\/div>/);
  return {
    row: (h.match(/^<div class="node-gpu-row node-cpu-row"([^>]*)>/) || [])[1] ?? null,
    head: head && { word: (head.match(/<strong>([^<]*)<\/strong>/) || [])[1] ?? null,
                    load: (head.match(/data-live-cpuload title="([^"]*)">([^<]*)</) || []).slice(1),
                    bar: head.includes("node-ram-bar") },
    ram: line && { title: line[1], word: line[2], hidden: !!line[3], width: line[4], figures: line[5] },
    cells: cells && { title: cells[1], names: cells[2] },
    order: ["node-gpu-head", "node-gpu-meta", "node-ram-line"].map((c) => h.indexOf(`class="${c}"`)),
  };
};

pin("the processor keeps its own figure: its load in the head, with its word", [MachineCpu.of(LIVE).loadWords(), MachineCpu.of(box(0)).loadWords(), MachineCpu.of(box(100)).loadWords()], ["0.9%", "0%", "100%"]);
pin("negative: a load the scout did not measure is no figure, not 0%", [MachineCpu.of(box(undefined)).loadWords(), MachineCpu.of(box(null)).loadWords(), MachineCpu.of({}).loadWords(), MachineCpu.of(null).loadWords(), MachineCpu.of(box("x")).loadWords()], ["", "", "", "", ""]);
pin("the RAM's share in use: 49.6 of 60.5 GB is 82; more than there is stops at 100; none in use is 0",
  [MachineCpu.of(LIVE).ramShare(), MachineCpu.of(box(1, { usedGb: 70, totalGb: 60 })).ramShare(), MachineCpu.of(box(1, { usedGb: 0, totalGb: 16 })).ramShare()], [82, 100, 0]);
pin("negative: a RAM that is not measured has no share (null, not 0): no use told, no size told, a size of 0, no reading at all",
  [MachineCpu.of(box(1, { totalGb: 16 })).ramShare(), MachineCpu.of(box(1, { usedGb: 3 })).ramShare(), MachineCpu.of(box(1, { usedGb: 3, totalGb: 0 })).ramShare(), MachineCpu.of(box(1)).ramShare(), MachineCpu.of({}).ramShare()],
  [null, null, null, null, null]);
pin("the RAM's figures after its bar; what is not told is a dash",
  [MachineCpu.of(LIVE).ramFigures(), MachineCpu.of(box(1, { totalGb: 16 })).ramFigures(), MachineCpu.of(box(1, { usedGb: 3 })).ramFigures(), MachineCpu.of(box(1)).ramFigures()],
  ["49.6/60.5 GB", "—/16 GB", "3/— GB", "—"]);
pin("the RAM line's hover word: what is in use of what there is; negative: not measured — said so, without figures",
  [MachineCpu.of(LIVE).ramTitle(), MachineCpu.of(box(1, { usedGb: 3, totalGb: 16 })).ramTitle(), MachineCpu.of(box(1, { totalGb: 16 })).ramTitle()],
  [W.nodeRamTitle.replace("{unit}", "GB").replace("{used}", "49.6").replace("{total}", "60.5"), W.nodeRamTitle.replace("{unit}", "GB").replace("{used}", "3.0").replace("{total}", "16.0"), W.nodeRamUnmeasured]);

const drawn = read(MachineCpu.of(LIVE).rowHtml([]));
pin("defect-history (issue #82): the RAM's bar is in the RAM's own line, after its word and before its figures — not under the head; the head holds CPU and its load",
  [drawn.ram, drawn.head], [{ title: esc(MachineCpu.of(LIVE).ramTitle()), word: "RAM", hidden: false, width: "82%", figures: "49.6/60.5 GB" },
                            { word: "CPU", load: [esc(W.nodeCpuLoadTitle), "0.9%"], bar: false }]);
pin("negative (issue #82): the row as a whole has no hover word — the cells' hint told of the cells over the RAM's bar; no cells, no cells' line",
  [drawn.row, drawn.cells], ["", null]);
const withCells = read(MachineCpu.of(LIVE).rowHtml(["Qwen3-8B", "a<b"]));
pin("the cells on the processor, by their names, carry the cells' hint; the order is the head, the cells, the RAM",
  [withCells.cells, withCells.order.every((at, i, all) => at >= 0 && (i === 0 || at > all[i - 1]))], [{ title: esc(W.topologyCpuCellsHint), names: "⟦active⟧ Qwen3-8B, a&lt;b" }, true]);
const blind = read(MachineCpu.of(box(null, { totalGb: 16 })).rowHtml([]));
pin("negative: a RAM that is not measured draws no fill and says why; a load that is not measured leaves the head's figure empty",
  [blind.ram, blind.head.load], [{ title: esc(W.nodeRamUnmeasured), word: "RAM", hidden: true, width: "0%", figures: "—/16 GB" }, [esc(W.nodeCpuLoadTitle), ""]]);

// The live patch writes the same hooks a drawing of the new reading holds.
const hooks = () => {
  const el = (text = "") => ({ textContent: text, title: "", hidden: false, style: {} });
  const h = { load: el("0.9%"), figures: el("49.6/60.5 GB"), line: el(), fill: el() };
  h.root = { querySelector: (sel) => ({ "[data-live-cpuload]": h.load, "[data-live-cpuram]": h.figures, "[data-live-ramline]": h.line, "[data-live-cpurambar] > span": h.fill })[sel] ?? null };
  return h;
};
const seen = (h) => ({ load: h.load.textContent, figures: h.figures.textContent, title: h.line.title, hidden: h.fill.hidden, width: h.fill.style.width });
const after = box(12.5, { usedGb: 30, totalGb: 60.5 });
const live = hooks(); MachineCpu.of(after).patch(live.root);
const fresh = read(MachineCpu.of(after).rowHtml([]));
pin("the live patch writes the row as a drawing of the new reading has it: the load, the figures, the line's word, the bar's fill",
  seen(live), { load: fresh.head.load[1], figures: fresh.ram.figures, title: MachineCpu.of(after).ramTitle(), hidden: fresh.ram.hidden, width: fresh.ram.width });
const lost = hooks(); MachineCpu.of(box(undefined, { totalGb: 60.5 })).patch(lost.root);
pin("negative: the RAM's reading lost — the patch hides the fill and says it is not known; the load goes blank, not 0%",
  seen(lost), { load: "", figures: "—/60.5 GB", title: W.nodeRamUnmeasured, hidden: true, width: "0%" });
pin("negative: a card drawn without the row (an old drawing) is let be: the patch writes nothing and does not throw",
  (() => { try { MachineCpu.of(LIVE).patch({ querySelector: () => null }); MachineCpu.of(LIVE).patch(null); return "let be"; } catch (e) { return String(e); } })(), "let be");

if (failed.length) { console.log(`\nFAILED (${failed.length}):`); process.exit(1); }
console.log(`js machine cpu OK: the real module in node, ${pins} pins by value`);
process.exit(0);
'''


def main():
    node = find_node()
    if node is None:
        print("js machine cpu: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_js_machine_cpu.tmp.mjs"
    probe.write_text(PROBE)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "form", "WORDS": json.dumps(WORDS),
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True,
                             env=env, cwd=ROOT, timeout=120)
    finally:
        probe.unlink(missing_ok=True)
    print(run.stdout, end="")
    if run.returncode != 0:
        print(run.stderr, end="", file=sys.stderr)
        print(f"js machine cpu FAILED: node вышел с кодом {run.returncode}")
    return run.returncode


if __name__ == "__main__":
    sys.exit(main())
