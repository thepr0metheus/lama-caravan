#!/usr/bin/env python3
"""#701. How long the bars of the machine's lanes are (rack-scale.js, ui-parts.js Lane, machine-head.js MachineRack and MachineHeadLive).

A card of 24 GB and a card of 32 GB had bars of one length, and the small one looked as large as the large one. The largest card on the page
takes the whole row now, and another card the share of it its size says: 24.0 of 31.8 is 75.4 percent of the row. The RAM and the disks take
the whole row, whatever their size. What lies on a bar goes to that bar's end, and a bar that stays on the screen takes its new length when the
cards of the machine change.

The modules are loaded FOR REAL. What only a browser knows — how wide a bar is, whether a word is covered, where a part can be let go — is held
by rack_bars.py (run by test_js_machine_rack.py).

Run: python3 scripts/test_js_rack_scale.py
"""
import json
import re
from pathlib import Path

from _css_rules import CssRules
from _js_pins import run

ROOT = Path(__file__).resolve().parent.parent

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
globalThis.__stubValues = { "topology-activity.ACTIVITY_SEEN": new Set() };
const { MachineHead, MachineHeadLive } = await import("../static/js/machine-head.js");
const { setState } = await import("../static/js/state.js");
const { RUNNING, machine } = await import("./_machine_sample.mjs");
const reset = () => setState({ models: [] });
const card = (index, total, used = 0) => ({ index, name: "GPU " + index, memoryTotalMiB: total, memoryUsedMiB: used });
const SMALL = card(0, 24576, 13100), LARGE = card(1, 32607, 25700);
const disk = (total) => ({ device: "nvme0n1", totalBytes: total * 2 ** 30, freeBytes: 2 ** 30 });
/** The machine of the sample with these cards; `over` — its other parts. */
const head = (gpus = [SMALL, LARGE], over = {}, servers = RUNNING()) => new MachineHead(machine(servers, { gpus, ...over }), {
  cells: new Map(servers.map((s) => [s.cellId, { key: s.cellId, name: s.cellId, fullName: "Lab/" + s.cellId, group: "running", fit: s.fit }])) });
/** What the page draws, a lane at a time: which device it is, how long its bar is and the look of one shorter than its row; "none" for no bar. */
const LANE = /<div class="(ui-lane ui-lane--rack[^"]*)" style="([^"]*)" data-t="machine-map-(?:lane|shelf)" data-t-id="([^"]*)"/;
const drawn = (h) => h.map.rackLanesHtml(h.map.lanes()).split('<div class="ui-lane ').slice(1).map((part) => {
  const html = '<div class="ui-lane ' + part, [, cls, style, id] = LANE.exec(html);
  return [id, html.includes('class="ui-lane-bar"') ? /--lane-bar: ([\d.]+)%/.exec(style)[1] + "%" : "none", cls.split(" ").includes("ui-lane--short")];
});
const bars = (h) => drawn(h).map(([id, bar, short]) => `${id} ${bar}${short ? " short" : ""}`);

/** The lanes as the page has them: elements a drawing writes anew (`box.innerHTML`) and a reading keeps. */
const page = () => {
  const lanes = [];
  const element = (html) => {
    const [, cls, style] = LANE.exec(html), props = new Map([...style.matchAll(/(--[\w-]+): ([^;]+)/g)].map(([, k, v]) => [k, v])), names = new Set(cls.split(" "));
    const blocks = [...html.matchAll(/<(?:button|span)[^>]*class="(ui-lane-blk[^"]*)"[^>]*>/g)].map(([tag, look]) => ({ dataset: { machinePick: /data-machine-pick="([^"]*)"/.exec(tag)?.[1] },
      classList: { contains: (c) => look.split(" ").includes(c) } }));
    const bar = html.includes('class="ui-lane-bar"') ? { querySelectorAll: () => blocks } : null, key = (name) => ({ dataset: { [name]: "" } });
    return { style: { setProperty: (k, v) => props.set(k, v) }, classList: { toggle: (c, on) => (on ? names.add(c) : names.delete(c)) },
      querySelector: (sel) => ({ ".ui-lane-bar": bar, "[data-lane-caption-key]": key("laneCaptionKey") })[sel] || null, querySelectorAll: () => [],
      says: () => `${props.get("--lane-bar")}${names.has("ui-lane--short") ? " short" : ""}` };
  };
  const box = { querySelectorAll: (sel) => (sel === ".ui-lane" ? lanes : []),
    set innerHTML(html) { lanes.splice(0, lanes.length, ...html.split('<div class="ui-lane ').slice(1).map((part) => element('<div class="ui-lane ' + part))); } };
  const list = { dataset: {}, querySelectorAll: () => [], querySelector: () => null, matches: () => false, closest: () => null };
  const map = { querySelector: (sel) => ({ ".machine-rack-lanes": box, "[data-machine-legend]": list })[sel] || null, querySelectorAll: () => [] };
  const root = { querySelector: (sel) => ({ "[data-machine-map]": map, "[data-machine-legend]": list, ".ui-lane": lanes[0] })[sel] || null, querySelectorAll: (sel) => box.querySelectorAll(sel) };
  const live = new MachineHeadLive();
  return { lanes, bars: () => lanes.map((el) => el.says()), read: (h) => { const was = [...lanes]; live.patch(root, h); return lanes.map((el) => was.includes(el)); } };
};
"""

PINS = [
    # ── Ж1 ──
    ("largest_is_whole", "", "bars(head())", '["gpu-0 75.37% short", "gpu-1 100%", "ram 100%"]', "Ж1: the largest card takes the whole row, 24.0 of 31.8 takes three quarters of it"),
    ("any_order", "", "bars(head([card(0, 32607), card(1, 24576)]))", '["gpu-0 100%", "gpu-1 75.37% short", "ram 100%"]', "Ж1: the largest is the largest wherever it stands"),
    ("one_card", "", "[bars(head([SMALL])), bars(head([]))]", '[["gpu-0 100%", "ram 100%"], ["ram 100%"]]', "Ж1: one card takes the whole row, and a machine without cards has the RAM's"),
    ("equal", "", "bars(head([card(0, 24576), card(1, 24576)]))", '["gpu-0 100%", "gpu-1 100%", "ram 100%"]', "Ж1: equal cards take the whole row both"),
    ("three", "", "bars(head([card(0, 8192), card(1, 24576), card(2, 12288)]))", '["gpu-0 33.33% short", "gpu-1 100%", "gpu-2 50% short", "ram 100%"]', "Ж1: every card is weighed against the largest"),
    ("almost", "", "bars(head([card(0, 24576), card(1, 24564)]))", '["gpu-0 100%", "gpu-1 99.95% short", "ram 100%"]', "Ж1: two cards of 24 GB by name that differ by 12 MiB differ by a hair here"),
    ("text_sizes", "", 'bars(head([card(0, "24576"), card(1, "32607")]))', '["gpu-0 75.37% short", "gpu-1 100%", "ram 100%"]', "Ж1: a size the report gives as text is the same size"),
    # ── Ж2 ──
    ("ram_and_disks", "const RAM = (totalGb) => ({ cpu: { ram: { totalGb, usedGb: 1 } }, modelCache: { keep: 1, dir: '/a', disk: disk(916), work: { dir: '/b', chosen: true, disk: { ...disk(8), device: 'sda' } } } });",
     "[16, 60.5, 1024].map((gb) => bars(head([SMALL, LARGE], RAM(gb))).slice(1))", json.dumps([["gpu-1 100%", "ram 100%", "cache 100%", "work 100%"]] * 3),
     "Ж2: the RAM and the disks take the whole row whatever their size, and do not touch the cards'"),
    # ── Ж3 ──
    ("no_size", "", "[null, undefined, 0, ''].map((total) => bars(head([SMALL, card(1, total)])))", json.dumps([["gpu-0 100%", "gpu-1 none", "ram 100%"]] * 4),
     "Ж3: a card whose size nobody reported has no bar, and the other one is not weighed against it"),
    # ── Ж6 ──
    ("second_came", "const p = page(); p.read(head([SMALL])); const alone = p.bars(); const kept = p.read(head());", "[alone, p.bars(), kept]", '[["100%", "100%"], ["75.37% short", "100%", "100%"], [false, false, false]]',
     "Ж6: the second card came with the next report: the first one's bar, its blocks the same, is shorter at once"),
    ("second_left", "const p = page(); p.read(head()); p.read(head([SMALL]));", "p.bars()", '["100%", "100%"]', "Ж6: the second card gone, the first one's bar takes the whole row"),
    ("lane_stays", "const p = page(); p.read(head([SMALL, card(1, 32607, 17000)])); const seen = [p.bars()]; const kept = [[49152, 4], [24576, 3], [18432, 2], [32607, 1]].map(([total]) => { const k = p.read(head([SMALL, card(1, total, 17000)])); seen.push(p.bars()); return k.every(Boolean); });",
     "[seen, kept]", json.dumps([[["75.37% short", "100%", "100%"], ["50% short", "100%", "100%"], ["100%", "100%", "100%"], ["100%", "75% short", "100%"], ["75.37% short", "100%", "100%"]], [True] * 4]),
     "Ж6: another card in the same place, the lanes with the same blocks stay on the page and take their new lengths, the look of a short one with them"),
    ("same_cards", "const p = page(); p.read(head()); const kept = p.read(head([card(0, 24576, 13900), LARGE]));", "[p.bars(), kept]", '[["75.37% short", "100%", "100%"], [true, true, true]]', "Ж6: a reading that moves the figures alone leaves the lengths as they were"),
    # ── Ж4 ──
    ("free_from", "const lanes = head().map.lanes(); const links = lanes.map((l) => l.links.map((k) => [k.owner, k.from]));", "[links[0].map(([o]) => o), links[0].every(([, from]) => from > 0 && from < 100)]", '[["crun2", "crun3"], true]',
     "Ж4: a line to another lane leaves the bar where its free part starts, in the bar's own percent"),
]


class BarCss:
    """The styles the length relies on: one source of it, the lane's own `--lane-bar`, read by everything that lies on the bar."""

    def __init__(self):
        css = "\n".join((ROOT / "static" / "css" / name).read_text(encoding="utf-8") for name in ("ui.css", "machine.css", "launch-path.css"))
        self.everywhere = CssRules.rules(css.replace("@container", "").replace("@media", ""))
        self.rules = CssRules.rules(CssRules.split(CssRules.split(css)[0], at="container")[0])

    def says(self, selector):
        return {name: value for one, body in self.rules if one == selector for name, value in body.items()}

    def check(self):
        warned = ".ui-lane--rack .rack-facts .rack-warning:not(:empty)"
        warning, caption = self.says(warned), self.says(".train-length .train-caption")
        bad = [message for ok, message in (
            (not [one for one, body in self.everywhere if "--lane-bar" in body], "Ж1, Ж8: no style gives a lane a length of its own, on a phone neither: the lane says it"),
            (self.says(".ui-lane--rack .ui-lane-bar").get("width") == "var(--lane-bar)", "Ж1: the bar is as long as its lane says"),
            (self.says(".train-length").get("width") == "var(--lane-bar)", "Ж4: the strip of a part's new place is as long as the bar under it"),
            (all("var(--lane-bar)" in self.says(one).get("left", "") for one in (".ui-lane-lead", ".ui-lane-grip")), "Ж4: a line and a handle stand on the bar's own percent"),
            (re.sub(r"\s", "", self.says(".ui-lane--short").get("--beside", "")).startswith("max(100%-var(--lane-bar),"), "Ж4: beside a short bar is the room it leaves of the row"),
            (warning.get("max-width") == "var(--beside)" and warning.get("white-space") == "normal" and warning.get("-webkit-line-clamp") == "2", "Ж4: the warning of the row stands in it, in two lines where it must"),
            (self.says(".ui-lane--rack:has(.rack-warning:not(:empty)) .train-caption").get("inset-inline-end") == "var(--beside)", "Ж4: a forecast's warning too: its whole row is a whole bar's"),
            ("var(--lane-bar)" in caption.get("inset-inline-end", ""), "Ж4: the words of a forecast end with the strip"),
        ) if not ok]
        for message in bad:
            print("  FAIL " + message)
        return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(run("rack scale", "_js_rack_scale_probe.mjs", PREAMBLE, PINS) or BarCss().check())
