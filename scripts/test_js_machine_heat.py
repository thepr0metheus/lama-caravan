#!/usr/bin/env python3
"""Actual machine-heat.js: the hottest sensor in the head of a machine's card, by value (issue #341).

The scout (2.68) puts the machine's sensors in its report, `nodes[].temperatures`, each `{sensor, part, tempC}`. The head says the hottest one;
the hover word lists them all. What is pinned, on the real module (its words from en.js), on one machine's nine sensors as a scout measured them
on 2026-12-01:
  - the hottest sensor is chosen by its degree among ALL parts — not by the part, not an average; it is said as a whole degree, "°C" once;
  - the chip's name is the part in words; a part with no word is called by its sensor's name up to the "@", and the whole name is in the hover;
  - the hover lists every sensor on a line of its own, hottest first, "°C" once on a line;
  - each answer is its own word: sensors; an empty list with the scout's reason (`temperaturesUnread`, #371) — "no sensors" only for
    `no-sensors`, the reason's own words for the others (a Mac's scout: root alone); an empty list with no reason ("reason not said", a scout
    from before the reason); no list at all ("not reported"); a machine waiting for its first report says nothing. The page's reasons are
    the table's (`contract/machine_temperatures.json` `unreadWords`), and the reason is read from the report, never guessed from the system;
  - the limits by part (processor and card 80/90, disk 50/55, memory 55/65, network and unknown parts never painted), with 3 °C of return:
    80 → 79 → 80 does not blink; the colour a sensor held is what lets 79 be yellow;
  - an old report (more than 90 s, or no time at all) is dim; 90 s itself is fresh;
  - the live patch writes the chip as a drawing of the same reading has it, and writes NOTHING while the reading is the same.

The wiring of the two heads is pinned too (issue #341 made the board's glance card, #359 the machine's own page): both ask THIS class, one
time each, and neither reads `temperatures`, defines a limit or a dimness threshold, or writes the chip of its own — a second engine of the
same fact is how a page and a board come to say different things about one machine. Remove the wiring, and these pins go red.

Run: python3 scripts/test_js_machine_heat.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _board_source import BoardSource  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
KEYS = ("nodeHeatPartProcessor", "nodeHeatPartCard", "nodeHeatPartDisk", "nodeHeatPartMemory", "nodeHeatPartNetwork", "nodeHeatWords",
        "nodeHeatNone", "nodeHeatNoneTitle", "nodeHeatSilent", "nodeHeatSilentTitle", "nodeHeatListTitle", "nodeHeatLine", "nodeHeatStale",
        "nodeHeatNoHwmon", "nodeHeatNoHwmonTitle", "nodeHeatRootOnly", "nodeHeatRootOnlyTitle", "nodeHeatNoReader", "nodeHeatNoReaderTitle",
        "nodeHeatUnexplained", "nodeHeatUnexplainedTitle")


def _en(key):
    """A string the pins expect, read out of static/js/i18n/en.js."""
    text = (ROOT / "static" / "js" / "i18n" / "en.js").read_text(encoding="utf-8")
    m = re.search(r'^\s*' + re.escape(key) + r':\s*(".*"),\s*$', text, re.M)
    return json.loads(m.group(1))


WORDS = {key: _en(key) for key in KEYS}

PROBE = r'''
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const { MachineHeat, HeatTones, HEAT_REASONS } = await import(pathToFileURL(process.env.JS_ROOT + "/machine-heat.js").href);
const TABLE = JSON.parse(process.env.TABLE);
const W = JSON.parse(process.env.WORDS);
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
const fill = (s, v) => s.replace(/\{(\w+)\}/g, (_, k) => v[k]);
const NINE = [
  { sensor: "k10temp@0000:00:18.3", part: "processor", tempC: 75.5 }, { sensor: "amdgpu@0000:7b:00.0", part: "card", tempC: 46.0 },
  { sensor: "gpu@0", part: "card", tempC: 52.0 }, { sensor: "gpu@1", part: "card", tempC: 50.0 },
  { sensor: "nvme@nvme0", part: "disk", tempC: 49.9 }, { sensor: "nvme@nvme1", part: "disk", tempC: 49.9 },
  { sensor: "spd5118@1-0051", part: "memory", tempC: 44.5 }, { sensor: "spd5118@1-0053", part: "memory", tempC: 42.5 },
  { sensor: "r8169_0_d00:00@r8169-0-d00:00", part: "network", tempC: 55.5 },
];
const NET = NINE[8].sensor;
const node = (temperatures, more = {}) => ({ id: "sierra", online: true, ...(temperatures === undefined ? {} : { temperatures }), ...more });
// Each pin gets a memory of its own: what one machine's sensors held must not reach another pin.
const heat = (n, age = 5, tones = new HeatTones()) => new MachineHeat(n, { age, tones });
const sensor = (part, tempC, name = `${part}@x`) => ({ sensor: name, part, tempC });

// --- the hottest sensor, among all parts.
const sky = heat(node(NINE));
pin("the hottest sensor is the one with the highest degree, whatever its part: 75.5 on the processor, not the network's 55.5 nor an average",
  [sky.hottest().sensor, sky.hottest().whole, sky.state()], ["k10temp@0000:00:18.3", 76, "reading"]);
pin("it is said as a whole degree, '°C' once, with its part in words", [sky.words(), (sky.words().match(/°C/g) || []).length],
  [fill(W.nodeHeatWords, { temp: 76, part: W.nodeHeatPartProcessor }), 1]);
pin("the order the scout named them in does not decide: the same sensors reversed give the same hottest",
  heat(node([...NINE].reverse())).words(), sky.words());
pin("a disk can be the hottest, and is called a disk",
  heat(node([sensor("processor", 40), sensor("disk", 61.4), sensor("memory", 50)])).words(), fill(W.nodeHeatWords, { temp: 61, part: W.nodeHeatPartDisk }));
pin("negative: the hottest is not the first told: the first here is the coldest",
  heat(node([sensor("memory", 20), sensor("processor", 30), sensor("card", 25)])).hottest().part, "processor");
pin("negative: no sensor is made hotter by being many: three at 50 and one at 60 say 60, not a sum or a mean",
  heat(node([sensor("disk", 50, "a@1"), sensor("disk", 50, "a@2"), sensor("disk", 50, "a@3"), sensor("memory", 60)])).hottest().whole, 60);

// --- the name: the part in words; the sensor's short name for a part with no word; the whole name in the hover.
const hotNet = heat(node([sensor("network", 90, NET), sensor("processor", 40)]));
pin("the network chip is in the head by its part's word, not by its name 'r8169_0_d00:00@r8169-0-d00:00'",
  [hotNet.words(), hotNet.words().includes("r8169")], [fill(W.nodeHeatWords, { temp: 90, part: W.nodeHeatPartNetwork }), false]);
pin("a part with no word in the page is called by its sensor's name up to the '@'",
  heat(node([{ sensor: "acpitz@acpi-0", part: "board", tempC: 66.2 }])).words(), fill(W.nodeHeatWords, { temp: 66, part: "acpitz" }));
pin("the whole name of the network chip is in the hover, on its own line", hotNet.title().split("\n").some((l) => l.includes(NET)), true);

// --- the hover: every sensor on its own line, hottest first.
const lines = sky.title().split("\n");
pin("the hover opens with its words and lists all nine sensors, one to a line", [lines[0], lines.length], [W.nodeHeatListTitle, 10]);
pin("the lines are the hottest first, each with its part, its whole name and its degree",
  [lines[1], lines[2], lines[9]], [fill(W.nodeHeatLine, { part: W.nodeHeatPartProcessor, sensor: "k10temp@0000:00:18.3", temp: 76 }),
    fill(W.nodeHeatLine, { part: W.nodeHeatPartNetwork, sensor: NET, temp: 56 }),
    fill(W.nodeHeatLine, { part: W.nodeHeatPartMemory, sensor: "spd5118@1-0053", temp: 43 })]);
pin("'°C' once on a line", lines.slice(1).every((l) => (l.match(/°C/g) || []).length === 1), true);

// --- each answer its own word.
const NONE = { temperaturesUnread: "no-sensors" };
const withList = heat(node(NINE)), empty = heat(node([], NONE)), absent = heat(node(undefined)), asNull = heat(node(null));
pin("an empty list says 'no sensors', and no list says 'not reported': two words, neither a degree",
  [empty.words(), absent.words(), empty.state(), absent.state()], [W.nodeHeatNone, W.nodeHeatSilent, "none", "silent"]);
pin("the two have their own hover words, and neither is the other's, nor a list's",
  [empty.title(), absent.title(), new Set([empty.title(), absent.title(), withList.title()]).size], [W.nodeHeatNoneTitle, W.nodeHeatSilentTitle, 3]);
pin("negative: neither reads as 0 or a dash of a degree", [empty.words(), absent.words()].map((w) => /°C|\b0\b|—/.test(w)), [false, false]);
pin("a list that is null is no list: 'not reported', as an absent one", asNull.words(), absent.words());
pin("sensors with no number are not cold ones: left out; a list of nothing but them says no degree, not 0",
  [heat(node([{ sensor: "a@1", part: "disk", tempC: null }, { sensor: "b@1", part: "disk", tempC: "x" }, sensor("memory", 41)])).hottest().whole,
   heat(node([{ sensor: "a@1", part: "disk", tempC: null }, { sensor: "b@1", part: "disk" }], NONE)).words()], [41, W.nodeHeatNone]);

// --- why a list is empty: the scout's word (#371).
const why = (reason) => heat(node([], reason === undefined ? {} : { temperaturesUnread: reason }));
pin("the page's reasons are the table's: the scout's, the controller's and the page's one vocabulary", HEAT_REASONS, TABLE.unreadWords);
pin("each reason is its own state, words and hover; 'no sensors' only where the scout read and found none",
  TABLE.unreadWords.map((r) => [r, why(r).state(), why(r).words(), why(r).title()]),
  [["no-sensors", "none", W.nodeHeatNone, W.nodeHeatNoneTitle], ["no-hwmon", "unread", W.nodeHeatNoHwmon, W.nodeHeatNoHwmonTitle],
   ["root-only", "unread", W.nodeHeatRootOnly, W.nodeHeatRootOnlyTitle], ["no-reader", "unread", W.nodeHeatNoReader, W.nodeHeatNoReaderTitle]]);
pin("a Mac's scout says the system gives its thermometers to root alone: the chip says that, not 'no sensors'",
  [why("root-only").words() !== W.nodeHeatNone, why("root-only").title().includes("root")], [true, true]);
pin("an empty list with no reason is a scout from before the reason: its own word, not 'no sensors', not 'not reported'",
  [why(undefined).state(), why(undefined).words(), why(undefined).title()], ["unexplained", W.nodeHeatUnexplained, W.nodeHeatUnexplainedTitle]);
pin("negative: a reason this page has no words for is no reason here — said as not said, never as one of the others",
  [why("cosmic-rays").state(), why(7).state(), why(null).state()], ["unexplained", "unexplained", "unexplained"]);
pin("negative: a list that reads is read, whatever reason rides beside it", heat(node(NINE, { temperaturesUnread: "root-only" })).state(), "reading");
pin("negative: the platform says nothing — a darwin machine with no reason is 'reason not said', a linux one with 'root-only' is root's",
  [heat(node([], { platform: "darwin", os: "Darwin" })).state(), heat(node([], { platform: "linux", temperaturesUnread: "root-only" })).words()],
  ["unexplained", W.nodeHeatRootOnly]);
pin("five quiet answers, five words: none of them is another's", new Set([why("no-sensors"), why("no-hwmon"), why("root-only"), why("no-reader"),
  why(undefined), absent].map((h) => h.words())).size, 6);
pin("a machine that has not reported since the controller started says nothing: no words, no hover, hidden",
  [heat(node(NINE, { waiting: true })).words(), heat(node(NINE, { waiting: true })).title(), /\bhidden\b/.test(heat(node(NINE, { waiting: true })).html())], ["", "", true]);

// --- the limits by part.
const level = (part, whole) => MachineHeat.level(part, whole, 0);
pin("processor and card: yellow from 80, red from 90", [79, 80, 89, 90].map((d) => [level("processor", d), level("card", d)]), [[0, 0], [1, 1], [1, 1], [2, 2]]);
pin("disk: yellow from 50, red from 55", [49, 50, 54, 55].map((d) => level("disk", d)), [0, 1, 1, 2]);
pin("memory: yellow from 55, red from 65", [54, 55, 64, 65].map((d) => level("memory", d)), [0, 1, 1, 2]);
pin("the network is never painted, at 99; nor a part this page has no limits for", [level("network", 99), level("board", 120), level("", 120)], [0, 0, 0]);
pin("the head wears its hottest sensor's tone: the processor at 82 is warn, at 91 bad, the nine sensors' 76 plain",
  [heat(node([sensor("processor", 82)])).tone(), heat(node([sensor("processor", 91)])).tone(), sky.tone()], ["warn", "bad", ""]);
pin("the tone is by the part's own limits: 56 on a disk is red where 56 on a processor is plain",
  [heat(node([sensor("disk", 56)])).tone(), heat(node([sensor("processor", 56)])).tone()], ["bad", ""]);

// --- the return: no blinking at a limit.
const series = (part, temps, from = 0) => {
  let before = from;
  return temps.map((d) => { before = MachineHeat.level(part, d, before); return before; });
};
pin("80 → 79 → 80 stays yellow all along: the way back is 3 °C below the limit", series("processor", [80, 79, 80]), [1, 1, 1]);
pin("yellow lets go below 77 (76), not at 77", series("processor", [80, 78, 77, 76, 77, 79]), [1, 1, 1, 0, 0, 0]);
pin("negative: without the memory 79 is plain — it is the colour held that keeps it yellow", series("processor", [79]), [0]);
pin("red lets go at 87 and below: 90 → 88 stays red, 86 is yellow, and yellow keeps to 77 on the way down",
  series("processor", [90, 88, 87, 86, 78, 76]), [2, 2, 2, 1, 1, 0]);
pin("the same on a disk (50/55): 50 → 49 → 50 yellow, 47 still yellow, 46 plain; 55 → 53 red, 51 yellow, 46 plain",
  [series("disk", [50, 49, 50, 47, 46]), series("disk", [55, 53, 51, 46])], [[1, 1, 1, 1, 0], [2, 2, 1, 0]]);
// Through the class: a machine's memory of its tones is between its readings, kept by the id and the sensor.
const kept = new HeatTones();
const at = (d, id = "m") => new MachineHeat({ id, online: true, temperatures: [sensor("processor", d, "cpu@0")] }, { age: 5, tones: kept }).tone();
pin("through the class: 80 → 79 → 80 is warn, warn, warn; then 76 is plain, and 79 after it stays plain", [at(80), at(79), at(80), at(76), at(79)], ["warn", "warn", "warn", "", ""]);
pin("one reading asked three times (a drawing and the patch of one tick) says the same, and does not move the colour held: warn after 80",
  [at(80, "t"), at(79, "t"), at(79, "t"), at(79, "t")], ["warn", "warn", "warn", "warn"]);
pin("what one machine held does not reach another: m is warn at 79 after 80, n is plain at 79",
  [at(80, "m"), at(79, "m"), at(79, "n")], ["warn", "warn", ""]);

// --- an old report is dim.
const dim = (age) => heat(node(NINE), age).stale();
pin("a report of 90 s is fresh, of 91 s is dim; a machine that names no time is not known fresh", [dim(0), dim(90), dim(91), dim(180), dim(null)], [false, false, true, true, true]);
pin("a dim reading wears the dim class and says why in its hover; a fresh one does neither",
  [heat(node(NINE), 120).classes().includes("node-heat--stale"), heat(node(NINE), 120).title().endsWith(fill(W.nodeHeatStale, { s: 90 })),
   heat(node(NINE), 5).classes().includes("node-heat--stale"), heat(node(NINE), 5).title().includes(fill(W.nodeHeatStale, { s: 90 }))], [true, true, false, false]);
pin("what says no sensor is not 'old': no dim class on 'no sensors', 'needs root' or 'not reported'",
  [heat(node([], NONE), 500).stale(), heat(node([], { temperaturesUnread: "root-only" }), 500).stale(), heat(node(undefined), 500).stale()], [false, false, false]);

// --- the drawing and the live patch.
const el = (key = "") => {
  const el = { writes: 0, dataset: { heatKey: key }, _t: "", _title: "", _cls: "", _hid: false };
  for (const [prop, field] of [["textContent", "_t"], ["title", "_title"], ["className", "_cls"], ["hidden", "_hid"]]) {
    Object.defineProperty(el, prop, { get: () => el[field], set: (v) => { el.writes++; el[field] = v; } });
  }
  return el;
};
const root = (chip) => ({ querySelector: (sel) => (sel === "[data-live-heat]" ? chip : null) });
const readChip = (html) => {
  const m = html.replace("⟦temperature⟧ ", "").match(/<span class="([^"]*)" data-live-heat data-heat-key="[^"]*" data-t="node-heat" data-t-state="([^"]*)"\s+title="([^"]*)"( hidden)?>([^<]*)<\/span>/);
  return m && { cls: m[1], state: m[2], title: m[3], hidden: !!m[4], text: m[5] };
};
const unesc = (s) => s.replaceAll("&#10;", "\n").replaceAll("&quot;", '"').replaceAll("&amp;", "&").replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&#39;", "'");
const shown = (n, age = 5) => heat(n, age);
const drawn = readChip(shown(node(NINE)).html());
pin("the chip is drawn with its class, its state, its hover and its words (the hover keeps its line breaks)",
  drawn && [drawn.cls, drawn.state, drawn.hidden, drawn.text, unesc(drawn.title) === sky.title()], ["node-heat", "reading", false, sky.words(), true]);
pin("the chip is always drawn, its state said: 'no sensors', 'needs root', 'reason not said', 'not reported' and a machine still waiting",
  [shown(node([], NONE)).html(), shown(node([], { temperaturesUnread: "root-only" })).html(), shown(node([])).html(), shown(node(undefined)).html(),
   shown(node(NINE, { waiting: true })).html()].map((h) => readChip(h)?.state), ["none", "unread", "unexplained", "silent", "waiting"]);
pin("a quiet chip (no sensors / needs root / not reported) wears the quiet class, a reading does not",
  [readChip(shown(node([], NONE)).html()).cls, readChip(shown(node([], { temperaturesUnread: "root-only" })).html()).cls,
   readChip(shown(node(NINE)).html()).cls.includes("quiet")], ["node-heat node-heat--quiet", "node-heat node-heat--quiet", false]);

const compact = el();
compact.dataset.compactHeat = "";
compact.setAttribute = (key, value) => { compact[key] = value; };
sky.patch(root(compact));
pin("#694: live patch keeps the source in the accessible name and hover only",
  [compact.innerHTML, compact["aria-label"], compact.title], ["⟦temperature⟧ " + sky.hottest().whole + " °C", sky.words(), sky.title()]);
const chip = el();
const first = new HeatTones();
const patch = (n, age = 5) => new MachineHeat(n, { age, tones: first }).patch(root(chip));
patch(node(NINE));
pin("the patch writes the chip as a drawing of the reading has it: words, hover, class, hidden",
  [chip.innerHTML.replace("⟦temperature⟧ ", ""), chip.title, chip.className, chip.hidden], [sky.words(), sky.title(), "node-heat", false]);
const written = chip.writes;
patch(node(NINE)); patch(node(NINE)); patch(node(NINE.map((s) => ({ ...s }))), 5);
pin("the same reading again — as the page takes it every 1.5 s — writes nothing: not one node touched", chip.writes - written, 0);
patch(node(NINE), 30);
pin("a report that is 30 s old is still the same reading: nothing written", chip.writes - written, 0);
patch(node(NINE.map((s) => (s.part === "processor" ? { ...s, tempC: 81.2 } : s))));
pin("a changed reading is written: 81 °C, yellow", [chip.innerHTML.replace("⟦temperature⟧ ", "").includes("81"), chip.className], [true, "node-heat node-heat--warn"]);
const w2 = chip.writes;
patch(node(NINE.map((s) => (s.part === "processor" ? { ...s, tempC: 81.4 } : s))));
pin("a degree that moved under the same whole number is not a change: nothing written", chip.writes - w2, 0);
patch(node(NINE.map((s) => (s.part === "processor" ? { ...s, tempC: 79.4 } : s))));
pin("79 after 81 keeps the head yellow (the page's memory held through the patch), the word says 79", [chip.innerHTML.replace("⟦temperature⟧ ", "").includes("79"), chip.className], [true, "node-heat node-heat--warn"]);
patch(node(NINE), 100);
pin("the report growing old dims the same reading: written once, with the dim class", [chip.className.includes("node-heat--stale"), chip.title.includes(fill(W.nodeHeatStale, { s: 90 }))], [true, true]);
const w3 = chip.writes;
patch(node(NINE), 101); patch(node(NINE), 150);
pin("and stays: a still older report writes nothing more", chip.writes - w3, 0);
patch(node([], NONE));
pin("the sensors lost, the patch says 'no sensors' — not the old degree", [chip.innerHTML.replace("⟦temperature⟧ ", ""), chip.className], [W.nodeHeatNone, "node-heat node-heat--quiet"]);
patch(node([], { temperaturesUnread: "root-only" }));
pin("the scout's reason changed, the patch writes its words and its state", [chip.innerHTML.replace("⟦temperature⟧ ", ""), chip.dataset.tState], [W.nodeHeatRootOnly, "unread"]);
patch(node(undefined));
pin("then 'not reported' — another word", chip.innerHTML.replace("⟦temperature⟧ ", ""), W.nodeHeatSilent);
pin("a card drawn without the chip (an old drawing) is let be: the patch writes nothing and does not throw",
  (() => { try { new MachineHeat(node(NINE), { age: 5 }).patch({ querySelector: () => null }); new MachineHeat(node(NINE), { age: 5 }).patch(null); return "let be"; } catch (e) { return String(e); } })(), "let be");

if (failed.length) { console.log(`\nFAILED (${failed.length}):`); process.exit(1); }
console.log(`js machine heat OK: the real module in node, ${pins} pins by value`);
process.exit(0);
'''


def code_of(path):
    """A module's code without its comments: a comment that only names a field is not the module reading it, and a comment that warns about
    a field must not make the pin red."""
    text = re.sub(r"/\*.*?\*/", " ", (ROOT / path).read_text(encoding="utf-8"), flags=re.S)
    return "\n".join(line for line in text.split("\n") if not re.match(r"\s*(//|\*)", line))


def wiring():
    """Where the chip is drawn, by whom, and what no head is allowed to know of its own (issues #341 and #359)."""
    problems = []
    head, nodes, render = code_of("static/js/machine-head.js"), BoardSource.code(), code_of("static/js/topology-render.js")
    if 'from "./machine-heat.js"' not in head:
        problems.append("machine-head.js does not import machine-heat.js — the machine's page draws its sensor chip without the class")
    if head.count("MachineHeat.of(") != 1:
        problems.append("machine-head.js must ask MachineHeat.of(...) once: a second call would read the report a second way in one drawing")
    if "MachineHeat.of(this.node).html({ compact: true })" not in head:
        problems.append("machine-head.js must draw the chip as MachineHeat.of(this.node).html({ compact: true }): its words, classes and hover are the class's")
    if "addr: `${this.oldScout}${this.heatHtml()}`" not in (ROOT / "static/js/machine-head.js").read_text(encoding="utf-8"):
        problems.append("the sensor chip must stand in the passport right after the scout chip (the order of chips a machine's head wears)")
    for word in ("temperatures", "data-live-heat", "data-heat-key", "node-heat", "STALE_AFTER", "LIMITS"):
        if word in head:
            problems.append(f"machine-head.js carries “{word}” of its own — the rule, the markup or the words of the sensor chip would live twice")
    if len(re.findall(r"\$\{ModelCacheLine\.of\(n\)\.diskChipHtml\(\)\}\s*\$\{MachineHeat\.of\(n\)\.html\(\)\}", nodes)) != 1:
        problems.append("the glance head must draw the sensor chip right after the disk chip, once (topology-nodes.js)")
    if render.count("MachineHeat.of(n).patch(") != 1:
        problems.append("topology-render.js must patch the chip once (MachineHeat.of(n).patch(nodeEl)) — the page's head is inside the same .node-card")
    for name in sorted((ROOT / "static" / "js").glob("*.js")):
        own = code_of(f"static/js/{name.name}")
        for word in ("STALE_AFTER", "LIMITS"):
            if word in own and name.name != "machine-heat.js":
                problems.append(f"static/js/{name.name} defines {word}: a second copy of the limits or the dimness lets the board and the page diverge")
    return problems


def main():
    problems = wiring()
    if problems:
        print("js machine heat FAILED (wiring):")
        for line in problems:
            print("  - " + line)
        return 1
    print("  ok  both heads ask the class, once each, and no head keeps a limit, a threshold or the report's field of its own")
    node = find_node()
    if node is None:
        print("js machine heat: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_js_machine_heat.tmp.mjs"
    probe.write_text(PROBE)
    try:
        table = json.loads((ROOT / "contract" / "machine_temperatures.json").read_text(encoding="utf-8"))
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "form", "WORDS": json.dumps(WORDS),
               "TABLE": json.dumps({"unreadWords": table["unreadWords"]}),
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True,
                             env=env, cwd=ROOT, timeout=120)
    finally:
        probe.unlink(missing_ok=True)
    print(run.stdout, end="")
    if run.returncode != 0:
        print(run.stderr, end="", file=sys.stderr)
        print(f"js machine heat FAILED: node вышел с кодом {run.returncode}")
    return run.returncode


if __name__ == "__main__":
    sys.exit(main())
