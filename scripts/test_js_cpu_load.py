#!/usr/bin/env python3
"""#653. The processor's load on the machine's own page (cpu-load.js): one number, the last point of the series its little chart draws.

The number beside the chart was another measurement: the load average of the last minute (`cpu.loadPct` of the machine's report), while the chart
draws the scout's samples, a second apart (`cpuPct`). On 2026-12-22 at 15:36:52 the number was 0.3 % and the chart 8.4 %. The number stands in
three places of the RAM's lane — its column, the word beside the lane's name, the hover of that word — and in the lane's opened details. The
monitor's tick comes once a second and the machine's report less often, so whichever writes last, all of them say the same.

The modules are loaded FOR REAL; the tick is the page's own `drawNodeTelemetry` over the elements of the lane the page draws.

Run: python3 scripts/test_js_cpu_load.py
"""
import json

from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
globalThis.__stubValues = { "topology-activity.ACTIVITY_SEEN": new Set() };
const { MachineHead } = await import("../static/js/machine-head.js");
const { MachineCpu } = await import("../static/js/machine-cpu.js");
const { RackGauge } = await import("../static/js/rack-gauge.js");
const { Lane } = await import("../static/js/ui-parts.js");
const { drawNodeTelemetry } = await import("../static/js/charts.js");
const { setLang } = await import("../static/js/i18n.js");
const st = await import("../static/js/state.js");
const { machine } = await import("./_machine_sample.mjs");
st.setState({ models: [] });
(await import("../static/js/board-view.js")).BOARD_VIEW.machine = "box"; // the machine's page says GiB
const reset = () => { st.ui.latestSystemMonitor = null; st.setTopology({ nodes: [] }); };
/** What the monitor holds: `rows` of a machine, a second apart, each with the processor's load it sampled (null: that sample read none). */
const sampled = (loads, id = "box", over = {}) => { st.ui.latestSystemMonitor = { hosts: { [id]: loads.map((cpuPct, i) => ({ t: 100 + i, cpuPct, ram: { usedGb: 24 }, gpus: [] })), ...over } }; };
/** The report of the owner's machine: the average of the last minute is 0.3 %, whatever the samples say. */
const box = (over = {}) => machine([], { cpu: { loadPct: 0.3, ram: { totalGb: 125.5, usedGb: 24 } }, ...over });
/** The RAM's lane as the page draws it, in the rack's own box: its elements that hold words alone, as the page's selectors find them. */
const drawn = (node = box()) => {
  const html = new Lane(new MachineHead(node, { cells: new Map(), chosen: "" }).map.lanes().map(RackGauge.display).at(-1)).html();
  const page = { html, els: [], sparks: {} };
  /** Elements of `more` markup come onto the page: a copy of the details, a lane written again. */
  page.put = (more) => { for (const [, , attrs, text] of more.matchAll(/<(span|p|small)((?:\s+[\w-]+(?:="[^"]*")?)*)\s*>([^<]*)<\/\1>/g)) {
    const at = Object.fromEntries([...attrs.matchAll(/([\w-]+)(?:="([^"]*)")?/g)].map(([, name, value]) => [name, value ?? ""]));
    const el = { at, textContent: text, title: at.title ?? "", closest: (sel) => (sel === ".machine-rack-lanes" ? {} : null) };
    if (at["data-node-metric-spark"]) Object.defineProperty(el, "innerHTML", { get: () => page.sparks[at["data-node-metric-spark"]] ?? "", set: (svg) => { page.sparks[at["data-node-metric-spark"]] = svg; } });
    page.els.push(el);
  } };
  page.put(html);
  const fits = (el, sel) => { const m = sel.match(/^\[([\w-]+)="([^"]*)"\]$/); return !!m && el.at[m[1]] === m[2]; };
  page.tick = () => {
    const was = [document.querySelector, document.querySelectorAll];
    document.querySelector = (sel) => page.els.find((el) => fits(el, sel)) ?? null;
    document.querySelectorAll = (sel) => page.els.filter((el) => fits(el, sel));
    st.setTopology({ nodes: [node] });
    try { drawNodeTelemetry(); } finally { [document.querySelector, document.querySelectorAll] = was; }
    return page;
  };
  /** The number where it is read: the column, the word by the name, its hover, every line of the details that says it. */
  page.said = () => {
    const name = page.els.find((el) => el.at.class === "ui-lane-side");
    return { column: page.els.find((el) => el.at["data-node-metric-val"] === "box:cpu")?.textContent, name: name?.textContent, hover: name?.title,
             notes: page.els.filter((el) => el !== name && !el.at["data-node-metric-val"] && /CPU/.test(el.textContent)).map((el) => el.textContent) };
  };
  /** Where the little chart ends, in percent: its last point's height back from the picture (charts.js miniSparklineSvg, 14 px over 0..100). */
  page.ends = () => { const last = (page.sparks["box:cpu"] || "").match(/([\d.]+)"/g) && (page.sparks["box:cpu"].match(/points="([^"]*)"/) || [])[1]?.split(" ").at(-1); return last ? Math.round((14 - Number(last.split(",")[1])) / 14 * 100) : null; };
  return page;
};
const all = (figure, size = "125,5\u00a0ГиБ") => ({ column: figure, name: `CPU ${figure}`, hover: `${size} · CPU ${figure}`, notes: [`${size} · CPU ${figure}`] });
const same = (page, figure, size) => { const said = page.said(), want = all(figure, size); return JSON.stringify(said) === JSON.stringify(want) ? "same" : said; };
await setLang("ru");
"""

#: (id, setup, expression, expected JSON, message)
PINS = [
    # В1, В2 — the last point of the series, in every place, as the page is drawn.
    ("one_series", 'sampled([1.2, 0.3, 3, 8.4]); const p = drawn();', '[same(p, "8,4%"), p.html.includes("0,3")]', '["same",false]',
     "В1, В2: число — последний отсчёт (8,4%), а не среднее за минуту из отчёта (0,3%): в столбце, у имени полосы, в её подсказке и в раскрытых подробностях"),
    ("the_chart_s_end", 'sampled([1.2, 40, 83]); const p = drawn().tick();', '[same(p, "83,0%"), p.ends()]', '["same",83]',
     "В1: график кончается там же, где стоит число: 83"),
    ("last_sample_read_nothing", 'sampled([1.2, 40, 57, null]); const p = drawn(); const first = same(p, "57,0%"); p.tick();', '[first, same(p, "57,0%"), p.ends()]', '["same","same",57]',
     "В1: в последнем отсчёте нагрузки нет — число стоит на последней точке графика, а не пропадает"),
    # В2 — the monitor's tick writes all of them; so does a report between two ticks.
    ("the_tick", 'sampled([1.2, 8.4]); const p = drawn(); p.put(p.html.match(/<div hidden class="rack-notes">.*?<\\/div>/s)[0].replace("rack-notes", "rack-detail")); sampled([1.2, 8.4, 60.1]); p.tick();',
     '[p.said(), p.ends()]', '[{"column":"60,1%","name":"CPU 60,1%","hover":"125,5\u00a0ГиБ · CPU 60,1%","notes":["125,5\u00a0ГиБ · CPU 60,1%","125,5\u00a0ГиБ · CPU 60,1%"]},60]',
     "В2: новый отсчёт без отчёта машины — все места говорят его сразу, и раскрытые подробности полосы тоже"),
    ("the_report", 'sampled([1.2, 8.4]); const p = drawn(box({ cpu: { loadPct: 77, ram: { totalGb: 125.5, usedGb: 30 } } }));', '[same(p, "8,4%"), same(p.tick(), "8,4%")]', '["same","same"]',
     "В2: пришёл отчёт машины с другим средним — число прежнее, и тик монитора пишет то же"),
    ("another_machine", 'sampled([90, 95], "other"); const p = drawn(); const first = same(p, "—"); p.tick();', '[first, same(p, "—")]', '["same","same"]',
     "отсчёты другой машины сюда не попадают"),
    # В3 — nothing sampled.
    ("no_samples", 'const p = drawn(); const first = same(p, "—");', '[first, same(p.tick(), "—"), p.ends(), p.html.includes("0,3")]', '["same","same",null,false]',
     "В3: отсчётов нет — «—» во всех местах, графика нет, среднего за минуту на полосе нет"),
    ("no_figure_in_any_sample", 'sampled([null, null]); const p = drawn();', '[same(p, "—"), same(p.tick(), "—"), p.ends()]', '["same","same",null]',
     "В3: отсчёты есть, нагрузки в них нет — «—», а не 0%"),
    ("idle", 'sampled([0, 0]); const p = drawn();', '[same(p, "0,0%"), same(p.tick(), "0,0%"), p.ends()]', '["same","same",0]',
     "В3, обратный случай: процессор свободен — это 0,0%, а не «—»"),
    ("no_ram_said", 'sampled([1, 8.4]); const p = drawn(box({ cpu: { loadPct: 0.3 } }));', '[p.said().hover, p.tick().said().hover]', '["CPU 8,4%","CPU 8,4%"]',
     "объём ОЗУ не сказан — в подсказке одна нагрузка"),
    # В4 — a silent machine: the last that was heard stays, as the RAM's figure beside it does.
    ("silent", 'sampled([1.2, 8.4]); const p = drawn(box({ online: false, lastSeen: 1 })); const ram = () => p.els.find((el) => el.at["data-node-metric-val"] === "box:ram").textContent; const before = [same(p, "8,4%"), ram()]; p.tick();',
     '[before, same(p, "8,4%"), ram()]', '[["same","19,1%"],"same","19,1%"]', "В4: машина не на связи — стоит последнее услышанное, как у числа ОЗУ рядом"),
    # В5 — the board's Compute panel keeps the average of the last minute.
    ("compute_panel", 'sampled([1.2, 8.4]);', '[MachineCpu.of(box()).loadWords()]', '["0.3%"]', "В5: панель «Compute» главной доски по-прежнему пишет среднее за минуту"),
    ("english", 'sampled([1.2, 8.4]); await setLang("en"); let p; try { p = drawn(); } finally { await setLang("ru"); }', 'p.said()',
     '{"column":"8.4%","name":"CPU 8.4%","hover":"125.5\u00a0GiB · CPU 8.4%","notes":["125.5\u00a0GiB · CPU 8.4%"]}', "по-английски — те же места, своя десятичная точка"),
]

if __name__ == "__main__":
    raise SystemExit(run("cpu load", ".probe_cpu_load.tmp.mjs", PREAMBLE, PINS, stubs="polling,topology-activity"))
