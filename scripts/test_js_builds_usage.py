#!/usr/bin/env python3
"""#653. What a build that does not run is said to take, in the drawer «Builds» of the machine's page (build-usage.js, build-limit.js).

Its engine may take all the memory its card has free (Basalt, Strata): the row said the room the card had free that minute as the build's own
size — «≈6.7 GiB» of a model that holds 71. Now the row says the most the build's runs held (`server.peak`, PeakMark), and its hover the
parts, the moment and the RAM limit. The machine here is one like the owner's: two cards, three running builds with limits of their own, a
group of three on the second card, a peak that stands, one of older settings and none, a build on fields and one on values of aliases.

The modules are loaded FOR REAL, with the words of the page; no browser, no controller: the questions are counted.

Run: python3 scripts/test_js_builds_usage.py
"""
from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
globalThis.__stubValues = { "topology-activity.ACTIVITY_SEEN": new Set() };
const { MachineMap } = await import("../static/js/machine-head.js");
const { OnDemandView } = await import("../static/js/on-demand-view.js");
const { OnDemandCeilings } = await import("../static/js/on-demand-ceilings.js");
const { PeakMark } = await import("../static/js/peak-mark.js");
const { RamPlanAsk } = await import("../static/js/ram-plan.js");
const { setLang } = await import("../static/js/i18n.js");
const { setState } = await import("../static/js/state.js");
const usage = await import("../static/js/build-usage.js").catch(() => ({}));
const limit = await import("../static/js/build-limit.js").catch(() => ({}));
const { AT, FILES, FREE, GIB, RUNNING, cell, group, machine, peak } = await import("./_machine_sample.mjs");
setState({ models: [] });
const reset = () => { globalThis.__fetchCalls.length = 0; };
/** The drawer of the machine: `builds` stand beside the three that run; `ids` of them are in the group. `rig` — the asking of the limits. */
const drawer = (builds, { ids = [], run = {}, chosen = "", admin = true, platform = "linux", rig = null, waiting = false } = {}) => {
  const servers = [...RUNNING(), ...builds];
  const node = machine(servers, { platform, waiting });
  const cells = new Map(servers.map((s) => [s.cellId, { key: s.cellId, name: s.cellId, fullName: "Lab/" + s.cellId, group: MachineMap.groupOf(s.phase), fit: s.fit || FREE }]));
  const said = { answer: { groups: ids.length ? [group(["crun1", ...ids], run)] : [] } };
  const view = new OnDemandView({ node: () => node, read: () => said, admin: () => admin, doc: rig?.doc || globalThis.document });
  if (rig) view._ceilings = rig.ceilings;
  const map = new MachineMap(node, { cells, groups: view.list(node), chosen });
  map.workspace = true;
  const rows = map.rack.legend(map.lanes());
  return { map, node, rows, row: (id) => rows.find((r) => r.pick && r.tId === id), html: map.legendHtml(rows), view };
};
const unescape = (s) => s.replaceAll("&quot;", '"').replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&#39;", "'").replaceAll("&amp;", "&");
const attr = (html, name) => unescape(new RegExp(` ${name}="([^"]*)"`).exec(html.split("<button ").find((one) => one.includes("build-pick")))?.[1] ?? "");
/** What a person gets of a row: the figure they see, the name a screen reader says, the lines of the hover. */
const seen = (row) => ({ figure: unescape(/ui-legend-figure">([^<]*)</.exec(row.html)?.[1] ?? "?"), name: attr(row.html, "aria-label"), hover: attr(row.html, "title").split("\n").slice(1) });
const figure = (row) => seen(row).figure;
/** The room the second card has free now, as the row said it before: what must stand nowhere in it. */
const freeRoom = (d) => MachineMap.gb(d.map.fit(d.map.serverOf(d.node.servers.at(-1).cellId)).needGb);
/** The asking of the limits with a hand on its clock and its answers: `calls` — the bodies sent. */
const asking = (answers = {}) => {
  const calls = [], pending = [], turns = [], patched = [];
  const ceilings = new OnDemandCeilings({ timers: { setTimeout: (fn) => turns.push(fn) },
    asking: () => new RamPlanAsk({ delay: 0, timers: { setTimeout: (fn) => { fn(); return 0; }, clearTimeout() {} },
      call: (path, options) => { const body = JSON.parse(options.body); calls.push(body);
        return new Promise((done, fail) => pending.push(() => { const a = answers[body.cellId]; return a instanceof Error ? fail(a) : done(a); })); } }) });
  const listeners = {};
  const doc = { addEventListener: (name, fn) => { (listeners[name] ??= []).push(fn); }, querySelectorAll: () => [], querySelector: () => null };
  const step = async () => { for (let i = 0; i < 6; i += 1) { turns.splice(0).forEach((fn) => fn()); await new Promise((r) => setImmediate(r)); } };
  const answer = async () => { pending.splice(0).forEach((one) => one()); await step(); };
  const on = async (name, d, id) => {
    const row = d.html.split('<div class="ui-legend-item').find((one) => one.includes(`data-build-id="${id}"`));
    const item = { dataset: { buildId: id }, hasAttribute: (a) => row.split(">")[0].includes(" " + a) };
    const target = { closest: (sel) => (sel.includes("[data-build-ask-limit]") && !item.hasAttribute("data-build-ask-limit") ? null : item) };
    for (const fn of listeners[name] || []) fn({ target });
    await step();
  };
  return { ceilings, calls, pending, doc, step, answer, on, patched,
    bind: (d) => limit.BuildLimit.bind(doc, { node: () => d.node, ceilings: () => ceilings, patch: () => patched.push(1) }) };
};
const CEILING = (highMiB, over = {}) => ({ ok: true, ram: { reserveMiB: 1536, who: "Rule" }, headroomMiB: 2048,
  ceiling: { highMiB, maxMiB: highMiB + 512, totalMiB: 128512, raised: true, ...over } });
const inRu = async (say) => { await setLang("ru"); try { return say(); } finally { await setLang("en"); } };
"""

PINS = [
    # ── А1 ──
    ("measured", 'const d = drawer([cell("c1", "stopped", { peak: peak(41141, 31762) }), cell("c2", "stopped", { peak: peak(1075, 1075) })]);',
     '[figure(d.row("c1")), figure(d.row("c2")), seen(d.row("c1")).name.includes("≈71.2 GiB")]', '["≈71.2 GiB", "≈2.1 GiB", true]',
     "A1: a build whose engine takes all its card has free says what its run held, cards and RAM, the MiB added and rounded once (1075 + 1075 is 2.1, not 1.0 + 1.0); its accessible name says the same"),
    ("measured_ru", "", 'await inRu(() => figure(drawer([cell("c1", "stopped", { peak: peak(41141, 31762) })]).row("c1")))', '"≈71,2 ГиБ"',
     "A1: the look of the accepted picture"),
    ("many_cards", "", '''figure(drawer([cell("c1", "stopped", { peak: { ...peak(2048, null), cards: [{ card: 1, mib: 1024, at: AT }, { card: 0, mib: 3072, at: AT }] } })]).row("c1"))''',
     '"≈6.0 GiB"', "A1: every card the run held is counted"),
    # ── А2 ──
    ("chosen", '''const say = (chosen) => { const d = drawer([cell("c1", "stopped", { peak: peak(41141, 31762) })], { chosen });
        return [figure(d.row("c1")), d.map.lanes()[1].blocks.filter((b) => b.ghostOf).map((b) => b.figure)]; };''',
     '[say(""), say("c1")]', '[["≈71.2 GiB", []], ["≈71.2 GiB", ["≈6.5\u00a0GiB"]]]',
     "A2: the figure is the same whether the row is chosen or not; the dashes on the lane keep the forecast of a start this minute"),
    # ── А3 ──
    ("never_ran", '''const d = drawer([cell("c0"), cell("c1", "stopped", { peak: PeakMark.forgotten(peak(41141, 31762)) }), cell("c2", "stopped", { peak: { state: "unmeasured", checked: true, ram: null, cards: null, warn: false } })]);
        const said = ["c0", "c1", "c2"].map((id) => seen(d.row(id)));''',
     '[said.map((s) => s.figure), said.map((s) => s.hover.filter((line) => /first run/.test(line))), d.html.includes("≈"), freeRoom(d), d.html.includes(freeRoom(d)), /free memory/.test(d.html)]',
     '[["", "", ""], [["What it takes will be known after its first run."], ["What it takes will be known after its first run."], ["What it takes will be known after its first run."]], false, "6.5", false, false]',
     "A3: with no measurement, or a forgotten one, there is no figure and the hover says when it will be known; the room the card has free stands nowhere — no figure, no hover, no accessible name"),
    ("never_ran_ru", 'const d = await inRu(() => drawer([cell("c0")]));', '[seen(d.row("c0")).hover.at(-2), seen(d.row("c0")).hover.length]',
     '["Сколько займёт, станет известно после первого запуска.", 4]', "A3: the words of the task"),
    ("half", '''const d = drawer([cell("c1", "stopped", { peak: peak(41141, null) }), cell("c2", "stopped", { peak: peak(null, 31762) }), cell("c3", "stopped", { peak: peak(0, 0) })]);''',
     '["c1", "c2", "c3"].map((id) => [figure(d.row(id)), seen(d.row(id)).hover.includes("Only part of the memory usage is known")])', '[["≥40.2 GiB", true], ["≥31.0 GiB", true], ["", false]]',
     "A3: a run of which only the RAM or only the card was read says «at least», as a running build does; a peak of nought is no measurement"),
    # ── А4 ──
    ("stale", 'const d = drawer([cell("c1", "stopped", { peak: peak(41141, 31762, { state: "stale" }) })]);',
     '[figure(d.row("c1")), seen(d.row("c1")).hover.filter((line) => /settings/.test(line))]',
     '["≈71.2 GiB", ["Its settings changed after that, and it has not run with them."]]', "A4: the figure of older settings stands, and the hover says the settings changed and the build has not run with them"),
    # ── А5 ──
    ("coming", '''const way = (extra) => { const d = drawer([cell("c1", "starting", extra)]); return [figure(d.row("c1")), seen(d.row("c1")).hover.some((line) => /first run/.test(line))]; };''',
     '[way({ peak: peak(41141, 31762) }), way({}), way({ gpuIndexes: [1], gpuMem: { 1: 2048 }, ramBytes: GIB, peak: peak(41141, 31762) })]',
     '[["≈71.2 GiB", false], ["", true], ["3.0 GiB", false]]',
     "A5: a start nobody measured yet follows the same rules; once its process is measured the row says what it holds, as before"),
    ("running", 'const d = drawer([]), r = d.row("crun1"); r.peak = 1;', '[r.figure, seen(r).hover.some((line) => /Measured on|first run/.test(line))]', '["42.4 GiB", false]',
     "A5: a build that runs and is measured is said as before"),
    ("stopping", 'const d = drawer([cell("c1", "stopping", { peak: peak(41141, 31762) })]);', '[figure(d.row("c1")), seen(d.row("c1")).hover]', '["", ["Stopping", "Lab/c1"]]',
     "A5: a build on its way out with nothing measured keeps no figure: its memory leaves"),
    ("pending", 'const d = drawer([cell("c1", "stopped", { peak: peak(41141, 31762) })], { waiting: true });', '[figure(d.row("c1")), [...new Set(seen(d.row("c1")).hover)]]', '["", ["Waiting for a report: none since the controller started"]]',
     "a machine that has not reported yet says neither a state nor a figure"),
    # ── А6 ──
    ("others", '''const say = (chosen) => { const d = drawer([cell("c1", "stopped", { fit: FILES, peak: peak(41141, 31762) })], { chosen });
        return [figure(d.row("c1")), seen(d.row("c1")).hover.some((line) => /Measured on|GPU 1 —|first run/.test(line))]; };''',
     '[say(""), say("c1")]', '[["≈1.0 GiB", false], ["≈1.0 GiB", false]]', "A6: a build of any other engine keeps the figure it had, whatever its runs held"),
    # ── А7 ──
    ("hover_ru", 'const d = await inRu(() => drawer([cell("c1", "stopped", { peak: peak(41141, 31762), slotConfig: { MEMORY_CEILING_GB: "44" } })]));', 'seen(d.row("c1")).hover',
     '["Остановлена", "Lab/c1 · ≈71,2 ГиБ", "GPU 1 — 31,0\u00a0ГиБ, ОЗУ — 40,2\u00a0ГиБ", "Замер от 17.12.2026 14:05", "влезет на GPU 1", "Предел ОЗУ — 44\u00a0ГиБ: дальше модель замедлится"]',
     "A7: the hover of the picture: the parts, the moment of the measurement, the RAM limit"),
    ("hover_no_date", 'const d = drawer([cell("c1", "stopped", { peak: { ...peak(1024, 1024), ram: { mib: 1024, at: null }, cards: [{ card: 1, mib: 1024, at: null }] } })]);',
     'seen(d.row("c1")).hover.filter((line) => /Measured|1970/.test(line))', '[]', "A7: a measurement with no moment says none"),
    # ── А8 ──
    ("limit_own", '''const own = (value, extra = {}) => { const d = drawer([cell("c1", "stopped", { fit: FILES, slotConfig: { MEMORY_CEILING_GB: value }, ...extra })]); return seen(d.row("c1")).hover.filter((line) => /limit/i.test(line)); };''',
     '[own("44"), own(46.5), own("44", { slotValues: { a1: "x" }, engineId: "e1a" }), own(""), own("0"), own("wide"), own("-5"), __fetchCalls.length]',
     '[["RAM limit: 44\u00a0GiB, past it the model slows down"], ["RAM limit: 46.5\u00a0GiB, past it the model slows down"], ["RAM limit: 44\u00a0GiB, past it the model slows down"], [], [], [], [], 0]',
     "A8: every build that stands says its own limit out of its settings, whatever its engine and whether it stands on fields or on values; what is no number names no limit, and a drawing asks nothing"),
    ("limit_failed", 'const d = drawer([cell("c1", "error", { fit: FILES, slotConfig: { MEMORY_CEILING_GB: "44" } })]);', 'seen(d.row("c1")).hover.some((line) => /RAM limit: 44/.test(line))', 'true',
     "A8: a build whose start failed stands too"),
    ("limit_of_one_that_stands_only", '''const own = { slotConfig: { MEMORY_CEILING_GB: "44" } };
        const d = drawer([cell("c1", "stopping", own), cell("c2", "starting", own), cell("c3", "unknown", own)]);''',
     '["c1", "c2", "c3", "crun1"].map((id) => seen(d.row(id)).hover.some((line) => /RAM limit: 44/.test(line)))', '[false, false, false, false]',
     "A8: a build that stops, starts or runs, and one whose state nobody knows, does not stand: the limit of its next start is not said"),
    ("limit_viewer_own", 'const d = drawer([cell("c1", "stopped", { slotConfig: { MEMORY_CEILING_GB: "44" } })], { admin: false });', 'seen(d.row("c1")).hover.some((line) => /RAM limit: 44/.test(line))', 'true',
     "A8: its own limit is read off the settings a viewer sees as well"),
    ("limit_mac", '''const rig = asking({ c1: CEILING(8530) }), d = drawer([cell("c1"), cell("c2", "stopped", { slotConfig: { MEMORY_CEILING_GB: "44" } })], { platform: "darwin", rig });
        rig.bind(d); await rig.on("mouseover", d, "c1");''', '[seen(d.row("c2")).hover.some((line) => /limit/i.test(line)), rig.calls.length]', '[false, 0]',
     "A8: macOS holds no build to a limit of its own, so none is said and none is asked"),
    ("limit_asked", '''const values = { a1: "44" };
        const rig = asking({ c1: CEILING(8530), c2: CEILING(47104) });
        const mk = () => drawer([cell("c1"), cell("c2", "stopped", { slotValues: values, engineId: "e1a" }), cell("c3")], { rig });
        const say = (d, id) => seen(d.row(id)).hover.filter((line) => /limit/i.test(line));
        let d = mk(); rig.bind(d); const drawn = rig.calls.length;
        await rig.on("mouseover", d, "c1"); await rig.on("mouseover", d, "c1");
        const asked = [rig.calls.length, say(mk(), "c1")];
        await rig.answer(); const after = [rig.patched.length, say(mk(), "c1")];
        d = mk(); await rig.on("focusin", d, "c2"); await rig.answer(); d = mk();
        await rig.on("mouseover", d, "c1"); await rig.on("focusin", d, "c2");''',
     '[drawn, asked, after, say(d, "c2"), say(d, "c3"), rig.calls.map((b) => [b.hostId, b.cellId, b.values ?? null, b.engineId ?? null]), rig.patched.length]',
     '''[0, [1, []], [1, ["RAM limit: 8.3\u00a0GiB, past it the model slows down"]], ["RAM limit: 46\u00a0GiB, past it the model slows down"], [],
         [["box", "c1", null, null], ["box", "c2", {"a1": "44"}, "e1a"]], 2]''',
     "A8: with no limit of its own the row asks when the pointer or the focus comes to it, once for a build and its settings — a build on values with its values; the answer redraws the row, and a row nobody came to is not asked"),
    ("limit_passed_over_again", '''const rig = asking({ c1: CEILING(8530), c2: CEILING(8530), c3: CEILING(8530) }), d = drawer([cell("c1"), cell("c2"), cell("c3")], { rig }); rig.bind(d);
        for (const id of ["c1", "c2", "c1", "c2", "c1", "c3"]) { await rig.on("mouseover", d, id); await rig.answer(); }''',
     '[rig.calls.map((b) => b.cellId), rig.ceilings.onWire.size]', '[["c1", "c2", "c3"], 0]',
     "A8: a row whose limit is known takes no place on the wire when the pointer comes again: the question of the next row still goes"),
    ("limit_settings_changed", '''const rig = asking({ c1: CEILING(8530) }); let file = "one";
        const mk = () => drawer([cell("c1", "stopped", { slotConfig: { MODEL_FILE: file } })], { rig });
        const say = () => seen(mk().row("c1")).hover.filter((line) => /limit/i.test(line)).length;
        let d = mk(); limit.BuildLimit.bind(rig.doc, { node: () => d.node, ceilings: () => rig.ceilings, patch() {} });
        await rig.on("mouseover", d, "c1"); await rig.answer(); const before = say();
        file = "two"; d = mk(); const changed = say(); await rig.on("mouseover", d, "c1"); await rig.answer();''',
     '[before, changed, say(), rig.calls.map((b) => b.config.MODEL_FILE)]', '[1, 0, 1, ["one", "two"]]',
     "A8: other settings are another question, and the limit of the settings before is not said under them"),
    ("limit_not_said", '''const rig = asking({ c1: new Error("down"), c2: { ok: true, ram: null }, c3: { ...CEILING(8530), ceiling: null } });
        const mk = () => drawer([cell("c1"), cell("c2"), cell("c3")], { rig });
        let d = mk(); rig.bind(d);
        for (const id of ["c1", "c2", "c3", "c1", "c2", "c3"]) { await rig.on("mouseover", d, id); await rig.answer(); d = mk(); }''',
     '[["c1", "c2", "c3"].map((id) => seen(d.row(id)).hover.some((line) => /limit|answer|memory/i.test(line))), rig.calls.length]', '[[false, false, false], 3]',
     "A8: no answer, no figure in it or no memory of the machine: not a word of a limit, and the question is not sent again"),
    ("limit_at_start", '''const rig = asking({ c1: { ok: true, ram: null, need: { cacheMiB: 4096 }, ceiling: { highMiB: 30000, maxMiB: 33000, totalMiB: 128512, measured: false } } });
        const mk = () => drawer([cell("c1")], { rig }); let d = mk(); rig.bind(d); await rig.on("mouseover", d, "c1"); await rig.answer(); d = mk();''',
     'seen(d.row("c1")).hover.filter((line) => /limit|ceiling/i.test(line))', '["The memory ceiling depends on available RAM at launch."]',
     "A8: a limit the machine draws at the start out of what is free then has no figure: the hover says so in the page's own words"),
    ("limit_viewer", '''const rig = asking({ c1: CEILING(8530) }), d = drawer([cell("c1")], { admin: false, rig }); rig.bind(d); await rig.on("mouseover", d, "c1"); await rig.answer();''',
     '[rig.calls.length, seen(d.row("c1")).hover.some((line) => /limit/i.test(line))]', '[0, false]', "A8: a viewer asks nothing and reads no word of a limit"),
    ("limit_pointer_left", '''const ids = Array.from({ length: 12 }, (_, i) => "c" + i), rig = asking({}), d = drawer(ids.map((id) => cell(id)), { rig }); rig.bind(d);
        for (const id of ids) await rig.on("mouseover", d, id);''', '[rig.calls.length, rig.ceilings.waiting.size]', '[2, 1]',
     "A8: a pointer run over twelve rows sends two questions, the limit of the wire, and keeps only the row it stands on waiting"),
    # ── А9 ──
    ("in_group", '''const own = { slotConfig: { MEMORY_CEILING_GB: "44" } };
        const mk = (run) => drawer([cell("c1", "stopped", { peak: peak(41141, 31762), ...own }), cell("c2", "stopped", own), cell("c3", "stopped", { fit: FILES, ...own })], { ids: ["c1", "c2", "c3"], run });
        const d = mk({ c1: { state: "stopped" }, c2: { state: "failed", error: "no room" }, c3: { state: "stopped" } }), u = mk({ c1: { state: "unknown" }, c2: { state: "starting" } });''',
     '[["c1", "c2", "c3"].map((id) => seen(d.row(id)).hover), figure(d.row("c1")), seen(u.row("c1")).hover, figure(u.row("c1")), seen(u.row("c2")).hover]',
     '''[[["Stopped", "GPU 1 — 31.0\u00a0GiB, RAM — 40.2\u00a0GiB", "Measured on 17.12.2026 14:05", "RAM limit: 44\u00a0GiB, past it the model slows down"],
          ["Failed", "no room", "What it takes will be known after its first run.", "RAM limit: 44\u00a0GiB, past it the model slows down"],
          ["Stopped", "RAM limit: 44\u00a0GiB, past it the model slows down"]], "≈71.2 GiB", ["Unknown"], "", ["Starting", "What it takes will be known after its first run."]]''',
     "A9: in a group the hover is written by the group's own report of the process: the parts, the moment and the limit reach it too; a process nobody can name keeps neither a figure nor its words, and one that starts says no limit of a build that stands"),
    ("in_group_no_report", 'const d = drawer([cell("c1", "stopped", { peak: peak(41141, 31762), slotConfig: { MEMORY_CEILING_GB: "44" } })], { ids: ["c1"] });',
     'seen(d.row("c1")).hover.slice(2)', '["GPU 1 — 31.0\u00a0GiB, RAM — 40.2\u00a0GiB", "Measured on 17.12.2026 14:05", "fits on GPU 1", "RAM limit: 44\u00a0GiB, past it the model slows down"]',
     "A9: a row of a group with no report of its process says the same"),
    # ── А10 (the press «Forget peak» itself is in test_js_main.py) ──
    ("measured_again", '''const at = (said) => { const d = drawer([cell("c1", "stopped", said ? { peak: said } : {})]);
          return /data-legend-key="cfg:c1" data-legend-sum="([^"]*)"/.exec(d.html)[1]; };
        const none = at(null), first = at(peak(41141, 31762)), same = at(peak(41141, 31762)), more = at(peak(42200, 31762));''',
     '[none === first, first === same, first === more]', '[false, true, false]',
     "A10: a measurement that came, went or grew changes the sum the page's live patch compares, so the row is written again in place; the same one leaves it alone"),
    # ── А11 ──
    ("no_line", '''const rig = asking({ c1: CEILING(8530) }), d = drawer([cell("c1")], { ids: ["c1"], rig }); await rig.step();''',
     '[d.html.includes("on-demand-list-ceiling"), d.html.includes("Counting the memory ceiling"), rig.calls.length, "ceilingHtml" in Object.getPrototypeOf(d.view.list(d.node))]', '[false, false, 0, false]',
     "A11: the line of the limit under a name (#479) was never drawn; it is gone, and a drawing of the list asks nothing"),
    ("one_question_apart", '''const rig = asking({ c1: { ...CEILING(8530), vram: { device: 1, reserveMiB: 13374, who: "Rule", why: "by its estimate" } } });
        const server = cell("c1", "stopped", { slotValues: { a1: "44" }, engineId: "e1a" }), mk = () => drawer([server], { rig });
        const lay = () => rig.ceilings.reserve("box", "c1", server.slotConfig, [{ index: 0 }, { index: 1 }]);
        lay(); let d = mk(); rig.bind(d); await rig.step(); await rig.on("mouseover", d, "c1"); await rig.answer();
        for (let i = 0; i < 3; i += 1) { lay(); d = mk(); await rig.on("mouseover", d, "c1"); await rig.answer(); }''',
     '[lay()?.card.reserveMiB, seen(d.row("c1")).hover.some((line) => /RAM limit: 8.3/.test(line)), rig.calls.length]', '[13374, true, 2]',
     "A8: a build the page also lays by the answer (#574) is asked twice at most: the two questions differ, and neither takes the other's answer away"),
]

if __name__ == "__main__":
    raise SystemExit(run("builds usage", "_js_builds_usage_probe.mjs", PREAMBLE, PINS, "topology-activity"))
