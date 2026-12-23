#!/usr/bin/env python3
"""The live patch of a cell's line: what topology-render.js writes into the line on every poll tick (1.3.588).

The line is drawn twice. The card builder writes it whole (test_js_topology_nodes.py reads the table of cases for that), the live patch rewrites
the speed, the breathing and the hint in place, and a fact told in two places drifts. This snapshot reads the SAME table
(scripts/cell_speed_cases.py) for the patch: the switch's `busy`, the speed's `held`, its words and its title must come out as the builder's do.

Beyond the table, what only the patch can get wrong: a hint set on a held speed must be taken off when the cell starts to work (a title left
behind would explain a plain figure as a held one, and an empty title would hide the row's own title from the pointer), and the speed of a
cell that stops must go with it.

The launch block of a machine's page says the same speed once more, in the row of facts of its Power node (stage-parts.js, issue #676), with how
fast the last prompt was read beside it — and the patch finds the block where it found the full card. The row has room for the figure alone:
that it is the last answer's and not this moment's, and why there is none, is said after it to a reader of the screen and is the first line of
the hover, so its pins read all three.

topology-render.js is loaded for real with the real polling.js (so the number is written by the board's own formatTps, not by a copy of it);
the rest of the board is stubbed as in test_js_topology_render.py, and the words the pins expect are read out of static/js/i18n/en.js.

Run: python3 scripts/test_js_cell_speed_live.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402
from cell_speed_cases import CASES, HELP, LAST, en  # noqa: E402

STUBS = ("topology-modals,cables,routers,charts,cloud,history,dialogs,"
         "llama-edit,form,favorites,config-locator,system-panels,onboarding,topology-dnd,canvas,"
         "usage-stats,dialog-llamas,models-page,system-page,onboarding-tours,memory,command-preview,model-meta,"
         "hf,models,settings,auth,onboarding-strings")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { Page } from "./_js_dom.mjs";
import { pathToFileURL } from "node:url";
globalThis.__stubValues = { ...(globalThis.__stubValues || {}),
  "topology-dnd.topologyPointerDrag": null, "canvas._cvDrag": null };
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
st.setState({ config: {} });
st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });
const m = await import(pathToFileURL(process.env.JS_ROOT + "/topology-render.js").href);
const { CellSpeed } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-speed.js").href);
const { StageParts } = await import(pathToFileURL(process.env.JS_ROOT + "/stage-parts.js").href);
const { formatTps } = await import(pathToFileURL(process.env.JS_ROOT + "/polling.js").href);
const reset = () => { st.setState({ config: {} }); st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} }); };
globalThis.CSS = { escape: (x) => x };
// A line and its speed as the browser holds them, recording what the patch writes: the classes it toggles, the title it sets or takes off.
const SPAN = () => { const el = { textContent: "", attrs: {}, classes: {}, style: {}, dataset: {} };
  el.classList = { toggle: (name, on) => { el.classes[name] = !!on; } };
  el.setAttribute = (k, v) => { el.attrs[k] = String(v); };
  el.removeAttribute = (k) => { delete el.attrs[k]; };
  return el; };
const LINE = () => { const span = SPAN(); const el = { classes: {}, span };
  el.querySelector = (sel) => (sel === "[data-live-rowtps]" ? span : null);
  el.classList = { toggle: (name, on) => { el.classes[name] = !!on; } };
  return el; };
// One tick of the patch over one cell, on the line that was there (or a new one): the line afterwards.
const tick = (server, running, kept) => {
  const line = kept || LINE();
  const card = { querySelector: () => null, querySelectorAll: () => [] };
  const nodeEl = { querySelector: (sel) => (sel.startsWith(".node-server[") ? card : sel.startsWith(".cell-row[") ? line : null) };
  const keep = document.querySelector;
  document.querySelector = (sel) => (sel.includes('data-node-id="h1"') ? nodeEl : null);
  st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, gpus: [],
    servers: [{ cellId: "c22001", port: 22001, isSlot: true, phase: running ? "running" : "stopped", ...server }] }] });
  try { m.syncTopologyLive(); } finally { document.querySelector = keep; }
  return line;
};
const said = (l) => ({ busy: !!l.classes.busy, held: !!l.span.classes.held, text: l.span.textContent, title: l.span.attrs.title || "" });
// The launch block showing the cell (launch-cell-stage.js) as the page holds it: its shell carries data-cell-details-live and the cell's id
// (data-cell-id — a cell holds a port only while it runs), and in it the row of facts an earlier report drew. The full card is not there — the
// block stands where it stood. It is in the small document of _js_dom.mjs, for the patch lays a fact over in place. Found by the id alone: a
// block asked for by a port is not this one.
const SLOTS = { id: "slots", word: "Slots", text: "1", state: "known" };
const BLOCK = (facts) => new Page(`<section data-cell-details-live="" data-cell-id="c22001">${StageParts.factsHtml(facts)}</section>`).body;
const drawn = (server) => BLOCK([...new CellSpeed(server, true).facts(formatTps), SLOTS]);
const tickBlock = (server, running, kept) => {
  const block = kept || drawn({});
  const nodeEl = { querySelector: (sel) => (sel.startsWith(".cell-row[") ? LINE() : sel.startsWith("[data-cell-details-live][") ? block.querySelector(sel) : null) };
  const keep = document.querySelector;
  document.querySelector = (sel) => (sel.includes('data-node-id="h1"') ? nodeEl : null);
  st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, gpus: [],
    servers: [{ cellId: "c22001", port: running ? 22001 : null, isSlot: true, phase: running ? "running" : "stopped", ...server }] }] });
  try { m.syncTopologyLive(); } finally { document.querySelector = keep; }
  return block;
};
// What the row says: each fact a person sees — its figure, the words said after it to a reader of the screen, its hover.
const factsOf = (block) => block.querySelectorAll('[data-t="machine-build-fact"]').filter((fact) => !fact.hasAttribute("hidden"));
const saidBlock = (block) => Object.fromEntries(factsOf(block).map((fact) => { const [figure, said] = fact.querySelector("dd").childNodes;
  return [fact.getAttribute("data-t-id"), [figure.textContent, (said?.textContent || "").replace(/^, /, ""), fact.getAttribute("title")]]; }));
// A load line as the browser holds it (1.3.662): its words, and the bar beside them with its fill.
const LOADEL = () => { const fill = { style: {} };
  const bar = { classes: {}, fill, classList: { toggle: (n, on) => { bar.classes[n] = !!on; } }, querySelector: (sel) => (sel === "span" ? fill : null) };
  const text = { textContent: "drawn", parentElement: { querySelector: (sel) => (sel === ".msl-bar" ? bar : null) } };
  return { text, bar, querySelectorAll: () => [], querySelector: (sel) => (sel === "[data-live-load]" ? text : null) }; };
const saidLoad = (r) => ({ text: r.text.textContent, looping: !!r.bar.classes.indeterminate, width: r.bar.fill.style.width ?? "" });
const tickLoad = (server) => {
  const card = LOADEL();
  // The folded line holds its strip's load words too, beside its own speed span.
  const line = LINE(); const strip = LOADEL(); const ownQuery = line.querySelector;
  line.querySelector = (sel) => (sel === "[data-live-load]" ? strip.text : ownQuery(sel));
  const nodeEl = { querySelector: (sel) => (sel.startsWith(".node-server[") ? card : sel.startsWith(".cell-row[") ? line : null) };
  const keep = document.querySelector;
  document.querySelector = (sel) => (sel.includes('data-node-id="h1"') ? nodeEl : null);
  st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, gpus: [],
    servers: [{ cellId: "c22001", port: 22001, isSlot: true, slotConfig: {}, ...server }] }] });
  try { m.syncTopologyLive(); } finally { document.querySelector = keep; }
  return { card: saidLoad(card), line: saidLoad(strip) };
};
const GIB = 2 ** 30, MIB = 2 ** 20;
"""

PINS = [
    (f"table_{name}",
     "",
     f"said(tick({json.dumps(server)}, {json.dumps(running)}))",
     json.dumps(want),
     f"the line from the live patch — {name}: {why}")
    for name, server, running, want, why in CASES
]

PINS += [
    ("a_hint_goes_when_the_work_starts",
     "",
     'said(tick({ genTps: 211.27, requestsProcessing: 1 }, true, tick({ genTps: 211.27, requestsProcessing: 0 }, true)))',
     json.dumps({"busy": True, "held": False, "text": "211.3 t/s", "title": ""}),
     "defect-history (a title would outlive the state): the cell held its speed, then a request came — the same line is plain again, the `held` "
     "class and the hint are gone, and no empty title is left behind to hide the row's own"),
    ("the_hint_comes_when_the_work_ends",
     "",
     'said(tick({ genTps: 211.27, requestsProcessing: 0 }, true, tick({ genTps: 211.27, requestsProcessing: 1 }, true)))',
     json.dumps({"busy": False, "held": True, "text": f"{LAST} 211.3 t/s", "title": HELP}),
     "the request ended: the same line stops breathing at once, the speed turns into the last one and takes its hint"),
    ("a_stopped_cell_loses_its_speed",
     "",
     'said(tick({ genTps: 211.27, requestsProcessing: 0 }, false, tick({ genTps: 211.27, requestsProcessing: 0 }, true)))',
     json.dumps({"busy": False, "held": False, "text": "", "title": ""}),
     "the cell stopped: the line says no speed, no `held`, no hint — a quiet figure of a cell that is not there would be a lie"),
    ("a_title_is_removed_not_emptied",
     "",
     '(() => { const l = tick({ genTps: 5, requestsProcessing: 0 }, true); tick({ genTps: 5, requestsProcessing: 1 }, true, l); return Object.keys(l.span.attrs); })()',
     "[]",
     "negative: the hint is taken off with removeAttribute — an empty `title=\"\"` would hide the row's own title from the pointer"),
]

PROMPT, NONE, UNREAD = en("cwPromptSpeed"), en("cwSpeedNone"), en("cwSpeedUnread")
NO_METRICS, NO_METRICS_NEXT = en("cwSpeedNoMetrics"), en("cwSpeedNoMetricsNext")
SLOTS = ["1", "", "1"]
PINS += [
    ("block_working",
     "",
     'saidBlock(tickBlock({ genTps: 41.7, promptTps: 912.4, requestsProcessing: 1 }, true))',
     json.dumps({"speed": ["41.7 t/s", "", "41.70 t/s"], "prompt": ["912 t/s", "", PROMPT.replace("{tps}", "912.4")], "slots": SLOTS}),
     "positive: the block of a cell answering a request — its row says the speed of this moment and the prompt's, each as short as the row has "
     "room for and exact in the hover; the speed is not called the last one"),
    ("block_waiting_holds_the_last",
     "",
     'saidBlock(tickBlock({ genTps: 41.7, requestsProcessing: 0 }, true))',
     json.dumps({"speed": ["41.7 t/s", f"{LAST} 41.70 t/s", f"{LAST} 41.70 t/s\n{HELP}"], "slots": SLOTS}),
     "the request ended: the figure stays and is called the last one, in the line's own words, where the row keeps what it has no room for; a "
     "prompt nobody read has no caption either"),
    ("block_waiting_no_speed",
     "",
     'saidBlock(tickBlock({ genTps: 0, requestsProcessing: 0 }, true))',
     json.dumps({"speed": [UNREAD, NONE, NONE], "slots": SLOTS}),
     "negative: no request measured yet — the row says that the speed is not measured and why, not «0 t/s» and not a dash"),
    ("block_not_told",
     "",
     'saidBlock(tickBlock({ genTps: 5 }, true)).speed',
     json.dumps(["5 t/s", f"{LAST} 5 t/s", f"{LAST} 5 t/s\n{HELP}"]),
     "negative: the server does not say how many requests run — the speed is held, as the line holds it: nobody claims that the cell answers"),
    # Issue #123: the Russian words said «запросов ещё не было» — there were no requests — of a Basalt cell whose log showed requests answered;
    # every other language said, as the board knows, that no request was MEASURED. The board cannot know that no request came.
    ("block_no_speed_in_russian",
     "",
     'await (async () => { const i18n = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href); await i18n.setLang("ru");'
     ' try { return saidBlock(tickBlock({ genTps: 0, requestsProcessing: 0 }, true)).speed.slice(0, 2); } finally { await i18n.setLang("en"); } })()',
     json.dumps(["не измерена", "ни один запрос ещё не измерен"], ensure_ascii=False),
     "issue #123: по-русски — «ни один запрос ещё не измерен», как во всех языках; negative: не «запросов ещё не было» — доска знает только, "
     "что замера нет, а не что запросов не было (Basalt отвечал, журнал это показывал)"),
    ("block_moves_with_the_cell",
     "",
     """(() => { const block = tickBlock({ genTps: 0, requestsProcessing: 0 }, true), at = (id) => block.querySelector(`[data-t-id="${id}"]`);
        const was = [at("speed"), at("prompt")];
        tickBlock({ genTps: 41.7, promptTps: 912.4, requestsProcessing: 1 }, true, block);
        const answers = saidBlock(block);
        tickBlock({ genTps: 41.7, requestsProcessing: 0 }, true, block);
        return [answers, saidBlock(block), was[0] === at("speed") && was[1] === at("prompt")]; })()""",
     json.dumps([{"speed": ["41.7 t/s", "", "41.70 t/s"], "prompt": ["912 t/s", "", PROMPT.replace("{tps}", "912.4")], "slots": SLOTS},
                 {"speed": ["41.7 t/s", f"{LAST} 41.70 t/s", f"{LAST} 41.70 t/s\n{HELP}"], "slots": SLOTS}, True]),
     "defect-history (1.3.621, до выкладки): the same block, a tick later — a request came: the figure and what is said of it are rewritten in "
     "place, the very same elements; negative: «no request measured yet» does not stay under a measured speed, nor the prompt's figure when its "
     "server says none any more"),
    ("block_no_metrics_next",
     "",
     'saidBlock(tickBlock({ noMetrics: true, metricsNext: true }, true)).speed',
     json.dumps([UNREAD, NO_METRICS_NEXT, NO_METRICS_NEXT]),
     "defect-history (Hermes, the owner 2026-10-26: «модель отвечала — почему не видно, сколько токенов в секунду?»): its server keeps no "
     "metrics (started without --metrics) — the row says the speed is not measured and that a restart brings it, not «no request "
     "measured yet»"),
    ("block_no_metrics",
     "",
     'saidBlock(tickBlock({ noMetrics: true, metricsNext: false }, true)).speed',
     json.dumps([UNREAD, NO_METRICS, NO_METRICS]),
     "negative: a server that keeps none and whose next start does not bring them (a box said off, another server) — only «not measured»"),
    ("block_no_metrics_as_text_is_not_told",
     "",
     'saidBlock(tickBlock({ noMetrics: "true", genTps: 0, requestsProcessing: 0 }, true)).speed',
     json.dumps([UNREAD, NONE, NONE]),
     "negative: the word as text is not the fact — read as not told, the words are the old ones"),
    ("block_stopped_untouched",
     "",
     '(() => { const block = drawn({ genTps: 5, requestsProcessing: 1 }), was = block.innerHTML;'
     ' tickBlock({ genTps: 41.7, requestsProcessing: 0 }, false, block); return block.innerHTML === was; })()',
     "true",
     "negative: a cell that is not running is repainted with the page, not patched — the patch leaves the block's words as drawn"),
    ("block_with_no_speed_gets_none",
     "",
     'saidBlock(tickBlock({ genTps: 0, requestsProcessing: 0 }, true, BLOCK([SLOTS])))',
     json.dumps({"slots": SLOTS}),
     "negative: a cell whose drawing says no speed — an embedding server, a transcriber — is not told «not measured» by the tick either"),
]

PINS += [
    ("load_line_moves",
     "",
     '(() => { const r = LOADEL(); m._liveLoad(r, { readBytes: 12 * GIB, modelBytes: 42 * GIB, readBytesPerSec: 480 * MIB, slotConfig: {} }, "warming"); return saidLoad(r); })()',
     json.dumps({"text": "loading model into VRAM… · 12.0/42.0 GB · 29% · 480 MB/s · ~2 min left", "looping": False, "width": "29%"}),
     "1.3.662: the load line of a cell on its way is patched in place — its words with how far, how fast and how long, and its bar "
     "stops looping and stands at the share"),
    ("load_line_unmeasured_loops",
     "",
     '(() => { const r = LOADEL(); m._liveLoad(r, { slotConfig: {} }, "warming"); return saidLoad(r); })()',
     json.dumps({"text": "loading model into VRAM…", "looping": True, "width": ""}),
     "negative: a load its scout does not measure keeps its words alone, and its bar loops — no 0 % drawn"),
    ("load_line_in_the_tick",
     "",
     'tickLoad({ phase: "warming", readBytes: 3 * GIB, modelBytes: 6 * GIB, readBytesPerSec: GIB })',
     json.dumps({"card": {"text": "loading model into VRAM… · 3.0/6.0 GB · 50% · 1.0 GB/s · ~5 s left", "looping": False, "width": "50%"},
                 "line": {"text": "loading model into VRAM… · 3.0/6.0 GB · 50% · 1.0 GB/s · ~5 s left", "looping": False, "width": "50%"}}),
     "the tick of the board patches a warming cell's card and its folded line's strip with its load (syncTopologyLive)"),
    ("load_line_not_while_running",
     "",
     'tickLoad({ phase: "running", readBytes: 3 * GIB, modelBytes: 6 * GIB, readBytesPerSec: GIB })',
     json.dumps({"card": {"text": "drawn", "looping": False, "width": ""}, "line": {"text": "drawn", "looping": False, "width": ""}}),
     "negative: a running cell keeps reading (a mapped model pages in) — neither its card nor its line says a load"),
]

# A machine's page (machine-head.js, 1.3.630): the same tick keeps its head current — the map's lanes and the band's words. The band's words
# are written as their markup (issue #97: the name of the one cell on its way has an element of its own), and the title reads back its text.
# The tick reads each cell's engine row out of the registry (`rowOf` of CellCalls, #651 step 5). llama-edit.js is stubbed here, so the pin
# gives it a registry that holds no row: the cell is read as a build on its fields, and the pin takes the stub back on its way out.
HEAD = ("(page => { const map = { innerHTML: '' };"
        " const title = { textContent: 'drawn', set innerHTML(v) { this.textContent = String(v).replace(/<[^>]*>/g, ''); } }; const sub = { innerHTML: '' };"
        " const band = { dataset: { tState: 'good' }, querySelector: (s) => ({ '.ui-band-title': title, '.ui-band-sub': sub }[s] || null) };"
        " const nodeEl = { matches: (s) => page && s === '.machine-page',"
        " querySelector: (sel) => ({ '[data-machine-map]': map, '[data-machine-band]': band }[sel] || null) };"
        " const keep = document.querySelector; document.querySelector = (sel) => (sel.includes('data-node-id=\"h1\"') ? nodeEl : null);"
        " st.setTopology({ ...st.topology, nodes: [{ id: 'h1', role: 'host', online: true, gpus: [], cpu: { ram: { totalGb: 16, usedGb: 4 } },"
        " servers: [{ cellId: 'c22001', port: 22001, isSlot: true, phase: 'running', ramBytes: 2 ** 31 }] }] });"
        " const returns = (globalThis.__stubReturns ||= {}); const had = returns['llama-edit.runnerRegistry']; returns['llama-edit.runnerRegistry'] = () => [];"
        " try { m.syncTopologyLive(); } finally { document.querySelector = keep;"
        " if (had === undefined) delete returns['llama-edit.runnerRegistry']; else returns['llama-edit.runnerRegistry'] = had; }"
        " return [map.innerHTML.includes('data-t=\"machine-map-lane\" data-t-id=\"ram\"'), title.textContent]; })")
PINS += [
    ("machine_head_live",
     "",
     f"{HEAD}(true)",
     json.dumps([True, en("machineBandRunning").replace("{n}", "1").replace("{m}", "1")]),
     "a machine's page: the tick writes its map's lanes (the RAM's among them) and its band's words in place (machine-head.js)"),
    ("machine_head_not_on_the_glance",
     "",
     f"{HEAD}(false)",
     json.dumps([False, "drawn"]),
     "negative: a node that is no machine page (the main board's glance) — its head is not patched: it has none"),
]

if __name__ == "__main__":
    sys.exit(run("js cell-speed live", ".probe_cell_speed_live.tmp.mjs", PREAMBLE, PINS, STUBS))
