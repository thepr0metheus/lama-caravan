#!/usr/bin/env python3
"""Снимок static/js/card-rows.js — свёрнутая строка карточки и место, где она стоит.

Строка — не вторая карточка: все факты ей передаёт сама карточка (имя, чип
памяти, атрибуты ▶, ручку каната), здесь они только раскладываются в линию.
Пинится ЗНАЧЕНИЯМИ: что строка показывает в каждом состоянии, где у неё
ручка каната (ровно одна — у строки), что показано у агента (только
заданное), что стоит в обёртке в каждом режиме и из чего сделано окно, в
котором открывается карточка ячейки (с 2026-09-25 вместо всплытия).

Подписи берутся из static/js/i18n/en.js программно, а не по памяти.

Запуск: python3 scripts/test_js_card_rows.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const root = process.env.JS_ROOT;
const { CellRow, AgentRow, FoldSlot, CellEye, CellFilter, EngineStrip, ShelfLine, CellContext } = await import(pathToFileURL(root + "/card-rows.js").href);
const en = (await import(pathToFileURL(root + "/i18n/en.js").href)).default;
const { BOARD_CLOCK } = await import(pathToFileURL(root + "/board-clock.js").href);
// A cell is known by its id (2026-11-08): the line's hook and its address in the DOM are the id, and it names no port.
const A = '<span class="topology-handle server-input" data-topology-llama-input="1" data-cell-id="c3f9a02b1"></span>';
const L = 'data-node-cell-launch="controller" data-cell-id="c3f9a02b1" data-node-cell-runner="llama-server"';
const S = 'data-node-cell-stop="controller" data-cell-id="c3f9a02b1"';
const C = '<span class="mbadge mbadge-vram-est">≈16.2G</span>';
// `port`: the old field, still handed here so that a line drawing it again would turn the negative check red.
const base = { cellId: "c3f9a02b1", port: 22002, name: "gemma-4-31B-it", chip: C, anchor: A };
const facts = (html) => ({
  cls: (html.match(/^<div class="([^"]+)"/) || [])[1] || null,
  hook: [(html.match(/data-t="([^"]+)"/) || [])[1], (html.match(/data-t-id="([^"]+)"/) || [])[1]],
  anchors: (html.match(/data-topology-llama-input/g) || []).length,
  anchorFirst: html.indexOf("topology-handle") < html.indexOf("fr-switch"),
  sw: (html.match(/<button type="button" class="fr-switch" role="switch" aria-checked="(true|false)" ([^>]*)><span class="fr-knob" aria-hidden="true"><\/span><\/button>/) || []).slice(1),
  name: (html.match(/<span class="fr-name">([^<]*)<\/span>/) || [])[1] ?? null,
  warn: html.includes("fr-warn"),
  tps: (html.match(/<span class="fr-tps" data-live-rowtps>([^<]*)<\/span>/) || [])[1] ?? null,
  chipLast: html.endsWith(C + "</div>"),
  // The line's address and what it shows: data-cell-id on the line itself; no port anywhere in its words, and no port's span or mark.
  address: (html.match(/^<div class="[^"]+" role="button" tabindex="0" data-t="cell-row"(?: data-t-state="failed")? data-t-id="([^"]*)" data-cell-id="([^"]*)"/) || []).slice(1),
  noPort: !/:\d{2,5}\b/.test(html.replace(/<[^>]*>/g, " ")) && !html.includes("fr-port") && !html.includes("data-llama-port"),
});
// The speed span of a line: its classes, its title attribute (null when there is none at all) and its words.
const speedOf = (html) => { const m = html.match(/<span class="(fr-tps[^"]*)" data-live-rowtps( title="([^"]*)")?>([^<]*)<\/span>/) || [];
  return { cls: m[1] ?? null, title: m[3] ?? null, text: m[4] ?? null }; };
const cell = {
  parked: facts(new CellRow({ ...base, state: "parked", launch: L, stop: S, why: "Start" }).html()),
  parkedNoLaunch: facts(new CellRow({ ...base, state: "parked", why: "Not stopped" }).html()),
  running: facts(new CellRow({ ...base, state: "running", launch: L, stop: S, why: "Stop", tps: "41.7 t/s", busy: true, cpu: true }).html()),
  runningNoStop: facts(new CellRow({ ...base, state: "running", launch: L, why: "Not running" }).html()),
  reserved: facts(new CellRow({ ...base, state: "reserved", name: "", launch: L, why: "Configure first" }).html()),
  whyEscaped: new CellRow({ ...base, state: "parked", why: '"><b>w' }).html(),
  unknownState: facts(new CellRow({ ...base, state: "weird" }).html()),
  warned: facts(new CellRow({ ...base, state: "parked", warn: true }).html()),
  noAnchor: facts(new CellRow({ ...base, state: "parked", anchor: "" }).html()),
  escaped: new CellRow({ ...base, name: '"><b>x', title: '"><i>t' }).html(),
  titleDefault: (new CellRow({ ...base, state: "running" }).html().match(/ title="([^"]*)">/) || [])[1],
  warnWords: new CellRow({ ...base, warn: true }).html().includes(`title="${en.cellRowWarnTitle}"`),
  // Issue #204: the ⚠ says what the card knows the trouble to be (the squeeze, in its own words); a ⚠ nobody
  // explained keeps the generic hover — an absence is not drawn as an explanation.
  warnHintWords: new CellRow({ ...base, warn: true, warnHint: "The kernel takes its pages back" }).html()
    .includes('class="fr-warn" title="The kernel takes its pages back"')
    && new CellRow({ ...base, warn: true, warnHint: "" }).html().includes(`title="${en.cellRowWarnTitle}"`)
    && new CellRow({ ...base, warnHint: "Nothing to say" }).html().indexOf("fr-warn") === -1,
  warnHintEscaped: new CellRow({ ...base, warn: true, warnHint: '"><b>q' }).html().includes('title="&quot;&gt;&lt;b&gt;q"'),
  // The window set / the most the model was trained for, as the line says it.
  ctx: Object.fromEntries([["both", { set: 131072, max: 131072 }], ["over", { set: 262144, max: 131072 }], ["setOnly", { set: 32768 }],
    ["maxOnly", { max: 40960 }], ["none", null], ["junk", { set: -5, max: "x" }],
    ["served", { set: 1792, max: 131072, served: true }], ["servedNoWindow", { max: 131072, served: true }],
    ["servedNotTrue", { set: 5000, max: 131072, served: "yes" }]].map(([k, ctx]) => {
    const h = new CellRow({ ...base, state: "parked", tps: "9 t/s", chip: "<C>", ctx }).html();
    const m = h.match(/<span class="fr-ctx( over)?" data-t="cell-row-ctx" data-t-state="([a-z]+)" title="([^"]*)">([^<]*)<\/span>/);
    return [k, m ? { over: !!m[1], state: m[2], title: m[3], text: m[4], order: h.indexOf("fr-tps") < h.indexOf("fr-ctx") && h.indexOf("fr-ctx") < h.indexOf("<C>") } : null];
  })),
  ctxWords: { set: en.cellRowCtxSet, max: en.cellRowCtxMax, over: en.cellRowCtxOver, served: en.cellRowCtxServed,
    fact: en.cwTileContext, unknown: en.cwMemUnknown },
  // The fact of the Power step's row by the same rule (issues #134, #676): the numbers in the row, whose the first one is in the hover.
  ctxFacts: [{ set: 1792, max: 131072, served: true }, { set: 5000, max: 131072 }, { set: 5000 }, { set: 262144, max: 131072 }, { max: 131072, served: true }]
    .map((ctx) => ({ ...new CellContext(ctx).fact(), title: new CellContext(ctx).title() })),
  // A failed cell (2026-10-17): the same thin line, red, with its word and its reason on hover; the switch still works.
  failed: facts(new CellRow({ ...base, state: "parked", failed: true, reason: "boom", launch: L, stop: S, why: "Start" }).html()),
  failedHtml: new CellRow({ ...base, state: "parked", failed: true, reason: 'a"><b>x', launch: L, why: "Start" }).html(),
  failedBroken: facts(new CellRow({ ...base, state: "running", failed: true, reason: "dead engine", launch: L, stop: S, why: "Stop" }).html()),
  notFailed: new CellRow({ ...base, state: "parked", reason: "left over" }).html(),
  failedWarned: new CellRow({ ...base, state: "parked", failed: true, reason: "r", warn: true, tps: "1 t/s" }).html(),
  failedWord: en.failed,
  // The start in the line (2026-10-18, start-strip.js): the card hands over the strip it built; the line puts it last, under its own row.
  strip: new CellRow({ ...base, state: "parked", tps: "1 t/s", strip: '<div class="fr-strip model-status-line" data-t="cell-row-strip"><span class="msl-text">x</span></div>' }).html(),
  noStrip: new CellRow({ ...base, state: "parked", tps: "1 t/s" }).html(),
  stripOfNull: new CellRow({ ...base, state: "parked", strip: null }).html() === new CellRow({ ...base, state: "parked" }).html(),
  reservedWords: en.topologyReservedCellLabel,
  shown: [new CellRow({ ...base, state: "reserved" }).shownName(), new CellRow({ ...base, state: "parked" }).shownName(),
          new CellRow({ ...base, state: "running", name: "" }).shownName()],
  engine: [facts(new CellRow({ ...base, state: "running", engine: "ollama", busy: true }).html()).cls,
           facts(new CellRow({ ...base, state: "parked", engine: "lmstudio" }).html()).cls,
           facts(new CellRow({ ...base, state: "parked", engine: 'x" onclick="y' }).html()).cls,
           facts(new CellRow({ ...base, state: "parked", engine: "Ollama" }).html()).cls],
  launcher: ["ollama", "lm-studio2", "", null, "Ollama", "a b", "9x", "x<"].map((x) => CellRow.launcher(x)),
  // The speed on the line (1.3.588): cell-speed.js decides what it is, the row only draws what it is handed.
  speedPlain: speedOf(new CellRow({ ...base, state: "running", tps: "41.7 t/s", busy: true }).html()),
  speedHeld: speedOf(new CellRow({ ...base, state: "running", tps: "last 211.3 t/s", held: true, tpsHint: 'Why <b>"x"' }).html()),
  speedHeldNoHint: speedOf(new CellRow({ ...base, state: "running", tps: "last 5 t/s", held: true }).html()),
  speedHintNotHeld: speedOf(new CellRow({ ...base, state: "running", tps: "5 t/s", tpsHint: "h" }).html()),
  speedBare: speedOf(new CellRow({ ...base, state: "parked" }).html()),
  speedHeldRow: facts(new CellRow({ ...base, state: "running", tps: "last 5 t/s", held: true }).html()).cls,
  speedHeldAndBusyRow: facts(new CellRow({ ...base, state: "running", tps: "last 5 t/s", held: true, busy: true }).html()).cls,
};

const H = (role) => `<span class="topology-handle output ${role}" data-topology-route-handle="1" data-route-role="${role}"></span>`;
const ok = { cls: "route-confirmed-tag", icon: "confirmed", tip: "taTitleConfirmedRoute" };
const q = { cls: "route-unverified-tag", icon: "unknown", tip: "taTitleUnverifiedRoute" };
const hotel = new AgentRow({ key: "agent:c1:hotel", name: "hotel", kind: "manual", routes: [
  { role: "primary", address: "https://caravan-api.example.org/v1", face: ok, model: "hemi-proxy", locked: true, waitSec: 1800, limit: 256000, anchor: H("primary") },
  { role: "fallback", port: "23002", face: q, anchor: H("fallback"), muted: true },  // old fields (a number, muted): ignored
] }).html();
const bare = new AgentRow({ key: "agent:c1:scribe", name: "scribe", kind: "manual", routes: [
  { role: "primary", face: ok, anchor: H("primary") }, null, { port: "23102" },
] }).html();
const agent = {
  hook: [(hotel.match(/data-t="([^"]+)"/) || [])[1], (hotel.match(/data-t-id="([^"]+)"/) || [])[1]],
  routes: (hotel.match(/class="ar-route /g) || []).length,
  anchors: (hotel.match(/data-topology-route-handle/g) || []).length,
  fallbackMark: hotel.includes(">⟦failover⟧ fallback<") && !hotel.includes("23002"),
  primaryRole: hotel.includes('<span class="ar-role" title="https://caravan-api.example.org/v1">primary</span>'),
  model: hotel.includes('<span class="ar-model">hemi-proxy ⟦locked⟧</span>'),
  wait: hotel.includes(`<span class="ar-meta">⟦queue⟧ ${en.routeWaitLabel.replace("{sec}", "1800")}</span>`),
  limit: hotel.includes(`<span class="ar-meta">⟦context-limit⟧ ${en.routeCtxLimit.replace("{value}", "256000")}</span>`),
  faces: [hotel.includes(`<span class="route-confirmed-tag" title="${en.taTitleConfirmedRoute}">⟦confirmed⟧</span>`),
          hotel.includes(`<span class="route-unverified-tag" title="${en.taTitleUnverifiedRoute}">⟦unknown⟧</span>`)],
  noStateHook: !hotel.includes('data-t="route-state"'),
  muted: hotel.includes("muted"),
  kind: hotel.includes('<span class="ar-kind">manual</span>'),
  bareRoutes: (bare.match(/class="ar-route /g) || []).length,
  bareEmpty: [bare.includes("ar-model"), bare.includes("ar-meta"), bare.includes("—")],
  escaped: new AgentRow({ key: "k", name: '"><b>x', kind: "<i>", routes: [] }).html(),
  noFace: new AgentRow({ key: "k", name: "n", routes: [{ role: "primary" }] }).html().includes('class="route-confirmed-tag"'),
  dot: (() => {
    const NOW = new Date(2026, 9, 8, 15, 0, 0).getTime();
    const today = new Date(2026, 9, 8, 9, 30, 0).getTime() / 1000, earlier = new Date(2026, 9, 5, 9, 30, 0).getTime() / 1000;
    const time = new Date(today * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    const day = new Date(earlier * 1000).toLocaleDateString([], { day: "numeric", month: "short" });
    return {
      unseen: AgentRow.dot(0, "ar-dot", NOW) === `<span class="ar-dot unseen" title="${en.agentDotUnseen}"></span>`,
      today: AgentRow.dot(today, "ar-dot", NOW) === `<span class="ar-dot" title="${en.agentDotSeen.replace("{time}", time)}"></span>`,
      earlier: AgentRow.dot(earlier, "topology-port-dot", NOW) === `<span class="topology-port-dot" title="${en.agentDotSeen.replace("{time}", day)}"></span>`,
      junk: [AgentRow.dot(undefined), AgentRow.dot("x")].every((h) => h.includes("unseen")),
      // "Today" is the caravan's today (issue #787): the page's own calendar is months away from the one it heard.
      heard: (() => { try { return [NOW, NOW + 3 * 86400e3].map((at) => { BOARD_CLOCK.hear(at / 1000); const said = AgentRow.dot(today); return said.includes(time) ? "time" : said.includes(new Date(today * 1000).toLocaleDateString([], { day: "numeric", month: "short" })) ? "day" : said; }); }
                      finally { BOARD_CLOCK.offset = 0; } })(),
      line: [hotel.includes('class="ar-dot unseen"'), new AgentRow({ key: "k", name: "n", seen: today, routes: [] }).html().includes('class="ar-dot" title=')],
    };
  })(),
};

const card = '<article class="node-server">card</article>';
const lineHtml = '<div class="fold-row cell-row parked">line</div>';
const slot = {
  line: new FoldSlot({ key: "controller:22002", lane: "cells", mode: "line", line: lineHtml, card }).html(),
  peek: new FoldSlot({ key: "controller:22002", lane: "cells", mode: "line", line: lineHtml, card, peek: true }).html(),
  open: new FoldSlot({ key: "controller:22002", lane: "cells", mode: "line", line: lineHtml, card, open: true }).html(),
  pinned: new FoldSlot({ key: "controller:22002", lane: "cells", mode: "pinned", line: lineHtml, card, peek: true, open: true }).html(),
  clients: new FoldSlot({ key: "agent:c:a", lane: "clients", mode: "line", line: lineHtml, card }).html(),
  clientsPinned: new FoldSlot({ key: "agent:c:a", lane: "clients", mode: "pinned", line: lineHtml, card }).html(),
  oddLane: new FoldSlot({ key: "k", lane: "nope", mode: "line" }).html(),
  oddMode: new FoldSlot({ key: "k", lane: "cells", mode: "full" }).html(),
  escaped: new FoldSlot({ key: '"><b>', lane: "cells", mode: "line" }).html(),
  pinWords: [en.foldPinTitle, en.foldUnpinTitle],
};
const eyes = {
  off: new CellEye({ hostId: "controller" }).html(),
  on: new CellEye({ hostId: "controller", on: true, hidden: 16 }).html(),
  badCount: new CellEye({ hostId: "h", on: true, hidden: "x" }).html(),
  negative: new CellEye({ hostId: "h", on: true, hidden: -3 }).html(),
  escaped: new CellEye({ hostId: '"><b>' }).html(),
  words: [en.cellsHideIdleOff, en.cellsHideIdleOn],
};
const OPTS = [{ id: "", label: "All", count: 5, title: "every" }, { id: "caravan", label: "Caravan", count: 3, title: "only caravan" },
              { id: "ollama", label: "Ollama", count: 1, up: true, title: "only ollama" },
              { id: "lmstudio", label: "LM Studio", count: 1, up: false, title: "only lms" }];
const filters = {
  full: new CellFilter({ hostId: "h1", chosen: "ollama", options: OPTS }).html(),
  none: new CellFilter({ hostId: "h1" }).html(),
  odd: new CellFilter({ hostId: '"><b>', chosen: "", options: [{ id: 'a b', label: "<i>x", count: "7.9", up: "yes", title: '"t' }, { id: "", count: -2 }] }).html(),
  label: en.cellsFilterLabel,
  anchored: new CellFilter({ hostId: "h1", options: [{ id: "", label: "All", count: 2 }, { id: "ollama", label: "Ollama", count: 1, up: true }],
    anchors: '<span class="topology-handle engine-input" data-output-id="eng:1"></span>' }).html(),
  oldMenu: new CellFilter({ hostId: "h1", options: [{ id: "ollama", label: "Ollama", count: 1, menu: true, open: true, menuTitle: "x" }] }).html(),
};
const strips = {
  full: new EngineStrip({ key: "h1:ollama:11434", engine: "ollama", state: "ok", label: "Ollama", version: "0.34.4",
    lever: "<L>", boot: "<B>", memory: "<M>", pull: "<P>", where: "<W>", notes: "<N>", title: 'loads "on demand"' }).html(),
  bare: new EngineStrip({ key: "k", label: "<i>x" }).html(),
  odd: new EngineStrip({ key: '"><b>', engine: "a b", label: "L", state: '"s' }).html(),
  caravan: new EngineStrip({ key: "h1:caravan", engine: "caravan", hook: "node-caravan", state: "ok", label: "Caravan",
    version: "b9947", pull: "<P>" }).html(),
  notesOnly: new EngineStrip({ key: "k", label: "L", notes: "<N>" }).html(),
  buildAndLinks: new EngineStrip({ key: "h1:caravan", engine: "caravan", hook: "node-caravan", state: "ok", label: "Caravan",
    version: "llama.cpp", build: "<C>", links: "<K>" }).html(),
  build: new EngineStrip({ key: "h1:caravan", engine: "caravan", hook: "node-caravan", state: "ok", label: "Caravan",
    version: "llama.cpp", build: "<C>" }).html(),
};
const shelf = {
  full: new ShelfLine({ key: "h1:ollama:qwen2.5:0.5b", engine: "ollama", name: "qwen2.5:0.5b", remote: "<R>", job: "<J>",
    params: "494.03M", memory: "<M>", reserve: 'data-engine-reserve="h1"', why: 'A cell with "q"',
    acts: "<A>", error: "<E>", loaded: true }).html(),
  noReserve: new ShelfLine({ key: "k", engine: "lmstudio", name: "m", why: "busy" }).html(),
  escaped: new ShelfLine({ key: '"><b>', engine: "a b", name: "<i>x", params: "<u>", why: '"w' }).html(),
};
// issue #267: the noun stands in the form of its number — the line passes the raw count into the ICU block,
// not a figure made before the string sees it. One language after another, then back to English.
const { setLang } = await import(pathToFileURL(root + "/i18n.js").href);
const ctxTitle = (ctx) => new CellContext(ctx).title();
await setLang("ru");
const ctxRu = { one: ctxTitle({ set: 1 }), few: ctxTitle({ set: 2 }), many: ctxTitle({ set: 5 }),
  one21: ctxTitle({ set: 21 }), fewBig: ctxTitle({ set: 131072 }), manyBig: ctxTitle({ set: 131075 }),
  servedOne: ctxTitle({ set: 1, served: true }) };
await setLang("ar");
const ctxAr = { two: ctxTitle({ set: 2 }), one: ctxTitle({ set: 1 }) };
await setLang("zh");
const ctxZh = { other: ctxTitle({ set: 1 }) };
await setLang("en");
""" + emit("{ cell, agent, slot, eyes, filters, strips, shelf, ctxRu, ctxAr, ctxZh }")

node = find_node()
if node is None:
    print("js card-rows: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
    sys.exit(0)
probe = ROOT / "scripts" / ".probe_card_rows.tmp.mjs"
probe.write_text(PROBE, encoding="utf-8")
try:
    env = {"JS_ROOT": str(ROOT / "static" / "js"), "PATH": "/usr/bin:/bin",
           "JS_STUBS": "command-preview,favorites,llama-edit,form,remote-cells,cloud,topology-render,polling"}
    proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True,
                          cwd=ROOT, env=env, timeout=60)
finally:
    probe.unlink(missing_ok=True)
if proc.returncode != 0:
    print("js card-rows: FAILED — харнесс не отработал")
    print(proc.stderr.strip()[:900])
    sys.exit(1)
got = json.loads(proc.stdout.strip().splitlines()[-1])
c, a, s, e = got["cell"], got["agent"], got["slot"], got["eyes"]

print("строка ячейки:")
check(c["parked"]["cls"] == "fold-row cell-row parked", "стоящая — класс parked, без cpu и busy")
check(c["failed"]["cls"] == "fold-row cell-row parked failed" and c["failedBroken"]["cls"] == "fold-row cell-row running failed",
      "упавшая — тот же класс строки и failed: красная, но тонкая; сломанная (процесс жив) — running failed")
check('data-t="cell-row" data-t-state="failed" data-t-id="c3f9a02b1"' in c["failedHtml"]
      and f'<span class="fr-fail" data-t="cell-row-failed" title="a&quot;&gt;&lt;b&gt;x">{c["failedWord"]}</span>' in c["failedHtml"]
      and c["failedHtml"].index("fr-name") < c["failedHtml"].index("fr-fail") < c["failedHtml"].index("fr-tps"),
      "упавшая говорит словом «failed» (en.js) между именем и скоростью, причина — в подсказке слова, экранирована; "
      "строка несёт data-t-state=failed")
check(c["failedWarned"].index("fr-name") < c["failedWarned"].index("fr-fail") < c["failedWarned"].index("fr-warn") < c["failedWarned"].index("fr-tps"),
      "слово failed стоит между именем и предупреждением ⚠: имя, failed, ⚠, скорость")
check(c["failed"]["sw"][0] == "false" and "data-node-cell-launch" in c["failed"]["sw"][1]
      and c["failedBroken"]["sw"][0] == "true" and "data-node-cell-stop" in c["failedBroken"]["sw"][1],
      "переключатель упавшей работает как обычно: стоящая включается (повторный запуск), сломанная выключается (стоп)")
check("fr-fail" not in c["notFailed"] and "failed" not in c["notFailed"].split(">")[0] and "data-t-state" not in c["notFailed"],
      "negative: у не упавшей ни слова, ни класса, ни data-t-state, даже если причина передана")
check(c["parked"]["hook"] == ["cell-row", "c3f9a02b1"], "у строки свой хук cell-row с именем ячейки (cellId)")
check(c["parked"]["anchors"] == 1 and c["parked"]["anchorFirst"],
      "ручка каната ровно одна и стоит первой — канат найдёт её, как находил на карточке")
check(c["noAnchor"]["anchors"] == 0, "строка без переданной ручки своей не выдумывает")
check(c["parked"]["sw"] == ["false", 'data-node-cell-launch="controller" data-cell-id="c3f9a02b1" data-node-cell-runner="llama-server" '
                                     'data-t="cell-row-start" data-t-id="c3f9a02b1" title="Start" aria-label="Start"'],
      "стоящая — тумблер выключен и несёт атрибуты ▶ карточки (тот же старт, то же подтверждение), хук cell-row-start; "
      "атрибуты ⏹ ей не нужны, даже если переданы")
check(c["running"]["sw"] == ["true", 'data-node-cell-stop="controller" data-cell-id="c3f9a02b1" '
                                      'data-t="cell-row-stop" data-t-id="c3f9a02b1" title="Stop" aria-label="Stop"'],
      "работающая — тумблер включён и несёт атрибуты ⏹ карточки, хук cell-row-stop; атрибуты ▶ ей не нужны")
check(c["parkedNoLaunch"]["sw"] == ["false", 'disabled title="Not stopped" aria-label="Not stopped"'],
      "negative: запустить нельзя — тумблер выключен и недоступен, с причиной, а не кнопка, ведущая в отказ")
check(c["runningNoStop"]["sw"] == ["true", 'disabled title="Not running" aria-label="Not running"'],
      "negative: остановить нельзя — тумблер включён, недоступен, с причиной; атрибуты ▶ не подставлены вместо ⏹")
check(c["reserved"]["sw"] == ["false", 'data-node-cell-launch="controller" data-cell-id="c3f9a02b1" data-node-cell-runner="llama-server" '
                                       'data-t="cell-row-start" data-t-id="c3f9a02b1" title="Configure first" aria-label="Configure first"'],
      "зарезервированная — выключен; запускать ли, решает переданное (у доски его не передают — см. снимок карточки)")
check('"><b>w' not in c["whyEscaped"] and "&quot;&gt;&lt;b&gt;w" in c["whyEscaped"], "причина экранируется")
check(c["strip"].endswith('<span class="fr-tps" data-live-rowtps>1 t/s</span><span class="mbadge mbadge-vram-est">≈16.2G</span>'
                          '<div class="fr-strip model-status-line" data-t="cell-row-strip"><span class="msl-text">x</span></div></div>'),
      "полоска запуска (2026-10-18) стоит последней в строке — под её собственной строкой, после скорости и чипа, как карточка её собрала")
check("fr-strip" not in c["noStrip"] and c["stripOfNull"] is True,
      "negative: без полоски (и с null вместо неё) строка прежняя до байта — у стоящей, работающей и упавшей строки ничего не прибавилось")
check(c["running"]["cls"] == "fold-row cell-row running cpu busy", "работающая на CPU и генерирующая — классы running cpu busy")
check(c["engine"] == ["fold-row cell-row running engine-ollama busy", "fold-row cell-row parked engine-lmstudio",
                      "fold-row cell-row parked", "fold-row cell-row parked"],
      "ячейка в движке — класс engine-<раннер> (цвет запускающего); negative: слово, не годное в имя класса "
      "(кавычки, заглавные), класса не даёт")
check(c["launcher"] == ["ollama", "lm-studio2", "", "", "", "", "", ""],
      "launcher: только строчное слово из букв, цифр и дефиса, с буквы — иначе пусто")
check(c["running"]["tps"] == "41.7 t/s", "живая скорость лежит в span data-live-rowtps — его и подменяет опрос")
check(c["parked"]["tps"] == "", "без скорости span пуст, но есть: опросу есть куда писать")
check(c["speedPlain"] == {"cls": "fr-tps", "title": None, "text": "41.7 t/s"},
      "a plain speed (1.3.588): class fr-tps alone, no title at all — hovering it shows the row's own title")
check(c["speedHeld"] == {"cls": "fr-tps held", "title": "Why &lt;b&gt;&quot;x&quot;", "text": "last 211.3 t/s"},
      "a held speed: the class `held` (drawn quiet), its hint as the title, escaped, and its words as handed over")
check(c["speedHeldNoHint"] == {"cls": "fr-tps held", "title": None, "text": "last 5 t/s"}
      and c["speedHintNotHeld"] == {"cls": "fr-tps", "title": "h", "text": "5 t/s"},
      "negative: the class and the hint are two fields — a held speed without a hint has no title attribute (not an empty one), a hint without `held` adds no class")
check(c["speedBare"] == {"cls": "fr-tps", "title": None, "text": ""},
      "a line with no speed keeps the empty span with no class and no title: the live patch has a place to write into")
check(c["speedHeldRow"] == "fold-row cell-row running" and c["speedHeldAndBusyRow"] == "fold-row cell-row running busy",
      "as-is: the row's `busy` and the speed's `held` are independent here — the row draws what it is handed, and cell-speed.js never hands both")
check(c["reserved"]["name"] == c["reservedWords"] and c["reserved"]["cls"] == "fold-row cell-row reserved",
      "зарезервированная без модели — вместо имени слово «reserved» из en.js")
check(c["unknownState"]["cls"] == "fold-row cell-row parked", "неизвестное состояние — как стоящая, а не пустой класс")
check(c["warned"]["warn"] and not c["parked"]["warn"], "⟦warn⟧ только когда карточке есть что показать (устаревший исходник, модель, диск)")
check(c["warnWords"], "подсказка ⟦warn⟧ — из en.js: cellRowWarnTitle")
check(c["warnHintWords"], "⟦warn⟧ коротко говорит то, о чём знает карточка (warnHint — слова задавленной сборки, issue #204); "
                          "без них — прежние слова, а без значка его нет")
check(c["warnHintEscaped"], "текст, который карточка дала ⟦warn⟧, экранирован")
check(c["parked"]["chipLast"], "чип карточки стоит последним как есть")
check(all(c[k]["address"] == ["c3f9a02b1", "c3f9a02b1"] for k in ("parked", "running", "reserved", "failed")),
      "строку находят по её адресу data-cell-id — имени ячейки, тому же, что в data-t-id (живой тик ищет её так); у упавшей тоже")
check(all(c[k]["noPort"] for k in ("parked", "running", "reserved", "failed", "warned")),
      "negative (2026-11-08): строка не называет порта — ни «:22002» в словах, ни fr-port, ни data-llama-port: порт есть у ячейки "
      "только пока она работает; ни у стоящей, ни у работающей, ни у зарезервированной, ни у упавшей")
check("<b>x" not in c["escaped"] and "&lt;b&gt;x" in c["escaped"] and "<i>t" not in c["escaped"],
      "имя и подсказка экранируются")
check(c["titleDefault"] == "gemma-4-31B-it", "без переданной подсказки подсказка — имя")
check(c["shown"] == [c["reservedWords"], "gemma-4-31B-it", ""],
      "показанное имя — одно правило для строки и окна: у зарезервированной слово из en.js, у прочих имя как есть, пустое пустым")

print("строка ячейки — контекст:")
cx, cw = c["ctx"], c["ctxWords"]


def en_count(word, figure):
    """The en block written with its number: the other branch (131,072 / 1,792 / 5,000 are all "other"),
    the rest of the sentence stays (issue #267)."""
    m = re.search(r"\{n, plural,.*?other\s*\{([^{}]*)\}\s*\}", word)
    return word.replace(m.group(0), m.group(1).replace("#", figure)) if m else word.replace("{n}", figure)


check(cx["both"] == {"over": False, "state": "both", "title": f"{en_count(cw['set'], '131,072')} · {cw['max'].replace('{n}', '131,072')}",
                     "text": "⟦context-window⟧ 131k / ⟦trained⟧ 131k", "order": True},
      "владелец, 2026-10-24: «писать, какой контекст установлен И какой максимально поддерживает модель» — 🪟 заданный / 🎓 наибольший, "
      f"сразу за скоростью, перед фишкой памяти; числа целиком — в подсказке (получено {cx['both']})")
check(cx["over"]["over"] is True and cx["over"]["state"] == "over" and cx["over"]["title"].endswith(cw["over"])
      and cx["over"]["text"] == "⟦context-window⟧ 262k / ⟦trained⟧ 131k",
      "окно больше обучения — цветом предупреждения и словами «больше, чем при обучении»; растянутым его подсказка не называет: караван сам окно не растягивает (#651)")
check(cx["setOnly"]["text"] == "⟦context-window⟧ 32.8k" and cx["setOnly"]["state"] == "set" and cx["maxOnly"]["text"] == "⟦trained⟧ 41k"
      and cx["maxOnly"]["state"] == "max",
      "известно одно — только оно: незнакомое число не выдумывается и не рисуется нулём")
check(cx["none"] is None and cx["junk"] is None, "negative: ничего не известно (или мусор) — части нет вовсе")
check(cx["served"]["title"] == f"{en_count(cw['served'], '1,792')} · {cw['max'].replace('{n}', '131,072')}"
      and cx["served"]["text"] == "⟦context-window⟧ 1.8k / ⟦trained⟧ 131k",
      "issue #134: окно, которое сказал работающий сервер, подсказка называет окном одного запроса со слов сервера — знак тот же")
check(cx["servedNotTrue"]["title"].startswith(en_count(cw["set"], "5,000"))
      and cx["servedNoWindow"]["text"] == "⟦trained⟧ 131k" and cw["served"].split(":")[0] not in cx["servedNoWindow"]["title"],
      "issue #134 negative: «сервер сказал» — только true и только при числе; иначе окно заданное или его нет вовсе")
FACT = {"id": "context", "word": cw["fact"], "state": "known", "tone": ""}
check([{k: v for k, v in fact.items() if k != "title"} for fact in c["ctxFacts"]]
      == [{**FACT, "said": fact["title"], **more} for fact, more in zip(c["ctxFacts"], (
          {"text": "1.8k of 131k"}, {"text": "5k of 131k"}, {"text": "5k"}, {"text": "262k of 131k", "tone": "warn"}, {"text": cw["unknown"], "state": "unknown"}))]
      and [fact["said"] != "" for fact in c["ctxFacts"]] == [True] * 5,
      "issues #134, #676: факт строки — то же правило: числа в строке, чьё первое — в подсказке и для чтеца; negative: без прочерка — окна никто не назвал, "
      "и это сказано словами; окно больше обучения — предупреждение")

ru, ar, zh = got["ctxRu"], got["ctxAr"], got["ctxZh"]
check(ru["one"] == "Задан контекст: 1 токен" and ru["few"] == "Задан контекст: 2 токена"
      and ru["many"] == "Задан контекст: 5 токенов" and ru["one21"] == "Задан контекст: 21 токен"
      and ru["fewBig"] == "Задан контекст: 131\u00a0072 токена" and ru["manyBig"] == "Задан контекст: 131\u00a0075 токенов",
      "issue #267: русский — существительное в форме числа: «1 токен», «2 токена», «5 токенов», «21 токен», «131 072 токена» (окончание 72 — few); цифры по языку, пробел неразрывный")
check(ru["servedOne"] == "Контекст на запрос: 1 токен — так говорит сервер",
      "issue #267: окно со слов сервера — та же форма числа")
check(ar["two"] == "السياق المضبوط: رمزان" and ar["one"] == "السياق المضبوط: رمز واحد",
      "issue #267: арабский — двойственное «رمزان» при 2 и «رمز واحد» при 1, как пишет launchTrained")
check(zh["other"] == "设定的上下文：1 个 token",
      "issue #267: китайский — одна форма other, цифра на месте")

print("строка агента:")
check(a["hook"] == ["agent-row", "agent:c1:hotel"], "у строки агента свой хук agent-row с ключом агента")
check(a["routes"] == 2 and a["anchors"] == 2, "две ветки — две строки маршрута и ровно две ручки каната")
check(a["primaryRole"] and a["fallbackMark"], "основной назван ролью «primary», адрес входа — в подсказке; запасной — «⟦failover⟧ fallback»; "
      "номера у маршрута нет (2026-11-07): старое поле port ничего не рисует")
check(a["model"], "заданная модель с закрытым замком — «hemi-proxy ⟦locked⟧»")
check(a["wait"] and a["limit"], "таймаут и лимит — теми же словами, что чипы карточки (routeWaitLabel, routeCtxLimit)")
check(a["faces"] == [True, True], "значки подтверждённого и неизвестного маршрута — те же лица, что у карточки, с подсказками из en.js")
check(a["noStateHook"], "хука route-state у строки нет — он один, у карточки")
check(not a["muted"], "negative: «приглушённого» маршрута больше нет — это было слово агента через скаута; "
      "старое поле muted на входе ничего не рисует")
check(a["kind"], "вид агента («manual») виден и в свёрнутом")
check(a["bareRoutes"] == 1, "несуществующий маршрут и запись без роли не рисуются вовсе; номер без роли маршрута не делает")
check(a["bareEmpty"] == [False, False, False],
      "незаданного нет: ни пустой модели, ни прочерков — отсутствие не рисуется нормой")
check("<b>x" not in a["escaped"] and "&lt;i&gt;" in a["escaped"], "имя и вид агента экранируются")
check(a["noFace"], "маршрут без переданного лица — подтверждён по умолчанию, как у карточки")
dt = a["dot"]
check(dt["unseen"] and dt["line"][0],
      "точка без запросов через порты агента — пустое кольцо с подсказкой «запросов ещё не было» (раньше горела у всех: новый клиент выглядел живым)")
check(dt["today"] and dt["earlier"] and dt["line"][1],
      "был запрос — точка горит, подсказка с временем сегодняшнего или днём прежнего; тот же рисунок у полной карточки (класс topology-port-dot)")
check(dt["junk"], "negative: нет времени или мусор — пустое кольцо, а не горящая точка")
check(dt["heard"] == ["time", "day"], f"«сегодня» считается по часам Каравана, а не страницы (#787): тот же запрос — время, а через три дня — день, хотя у браузера другой месяц; пришло {dt['heard']}")

print("обёртка (FoldSlot):")
check(s["line"].startswith('<div class="fold-slot cells-fold" data-fold-key="controller:22002" data-fold-lane="cells" data-fold-mode="line">'),
      "свёрнутая — место с ключом, лентой и режимом line: лента нужна FoldPeek, чтобы знать, как открывать")
check('<div class="fold-row cell-row parked">line</div><article class="node-server">card</article>' in s["line"],
      "в свёрнутом месте — строка, за ней карточка (у ячейки — в окне CellWindow)")
check('data-t="fold-pin"' not in s["line"] and "⟦pin⟧" not in s["line"],
      "negative: у ячейки 📌 нет — её карточка открывается окном, закреплять на месте нечего")
check(' peek"' in s["peek"] and ' peek"' not in s["line"], "всплывшая — класс peek, только если попросили")
check(s["open"].startswith('<div class="fold-slot cells-fold open"') and ' open"' not in s["line"],
      "открытое окно — класс open, только если попросили")
check(s["pinned"].startswith('<div class="fold-slot cells-fold" data-fold-key="controller:22002" data-fold-lane="cells" data-fold-mode="pinned">'),
      "закреплённая — режим pinned, и ни peek, ни open ей не ставятся даже по просьбе")
check("line</div>" not in s["pinned"] and "card</article>" in s["pinned"] and "⟦up⟧" not in s["pinned"],
      "у закреплённой строки нет — только карточка; у ячейки и ▴ нет")
check('data-t="fold-pin"' in s["clients"] and "⟦pin⟧" in s["clients"] and f'title="{s["pinWords"][0]}"' in s["clients"],
      "у свёрнутого агента — 📌 «оставить открытой» (foldPinTitle)")
check('data-t="fold-unpin"' in s["clientsPinned"] and "⟦up⟧" in s["clientsPinned"] and f'title="{s["pinWords"][1]}"' in s["clientsPinned"],
      "у закреплённого агента — ▴ «свернуть обратно» (foldUnpinTitle)")
check('class="fold-slot clients-fold" data-fold-key="agent:c:a" data-fold-lane="clients"' in s["clients"],
      "лента клиентов — свой класс места и своя лента")
check('class="fold-slot cells-fold"' in s["oddLane"] and 'data-fold-mode="line"' in s["oddMode"],
      "неизвестная лента — ячейки, неизвестный режим — line: без пустых классов")
check('"><b>' not in s["escaped"] and "&quot;&gt;&lt;b&gt;" in s["escaped"], "ключ экранируется")

print("чипы машины (CellFilter):")
fl = got["filters"]
check(fl["full"].startswith(f'<div class="node-cell-filter" role="group" aria-label="{fl["label"]}">'),
      "группа чипов подписана словами из en.js")
check('<button type="button" class="ncf-chip" data-cell-filter="h1" data-cell-filter-id="" data-t="node-cell-filter" '
      'data-t-id="h1:all" aria-pressed="false" title="every">All<span class="ncf-count">5</span></button>' in fl["full"],
      "«все» — пустой id, хук h1:all, счётчик; без точки и без цвета движка")
check('<button type="button" class="ncf-chip engine-ollama" data-cell-filter="h1" data-cell-filter-id="ollama" '
      'data-t="node-cell-filter" data-t-id="h1:ollama" aria-pressed="true" title="only ollama">'
      '<span class="ncf-dot up" aria-hidden="true"></span>Ollama<span class="ncf-count">1</span></button>' in fl["full"],
      "чип движка — в его цвет, нажат выбранный, точка «работает», счётчик")
check('class="ncf-chip" data-cell-filter="h1" data-cell-filter-id="caravan"' in fl["full"]
      and '<span class="ncf-dot" aria-hidden="true"></span>LM Studio' in fl["full"],
      "negative: у каравана нет цвета движка; у стоящего движка точка без «up»")
check(fl["full"].count('aria-pressed="true"') == 1, "нажат ровно один чип")
check(fl["none"] == "", "negative: выбирать не из чего — чипов нет вовсе, а не один «все»")
odd = fl["odd"]
check('<b>' not in odd and "&lt;i&gt;x" in odd and 'title="&quot;t"' in odd and 'data-t-id="&quot;&gt;&lt;b&gt;:a b"' in odd,
      "машина, подпись и подсказка экранированы")
check('class="ncf-chip" data-cell-filter' in odd and "engine-a b" not in odd and "ncf-dot" not in odd,
      "negative: слово, не годное в имя класса, цвета не даёт; «up» не булево — точки нет, а не догадка")
check('<span class="ncf-count">7</span>' in odd and '<span class="ncf-count">0</span>' in odd,
      "boundary: счётчик — целое неотрицательное (7.9 → 7, −2 → 0)")
check(odd.count('aria-pressed="true"') == 1 and 'data-t-id="&quot;&gt;&lt;b&gt;:all" aria-pressed="true"' in odd,
      "без выбора нажат «все»")

an = fl["anchored"]
check(an.startswith('<div class="node-cell-filter" role="group" aria-label="' + fl["label"] + '">'
                    '<span class="topology-handle engine-input" data-output-id="eng:1"></span><button'),
      "якоря выходов — первыми в строке чипов, у её края")
check("ncf-menu" not in fl["oldMenu"] and "data-engine-menu" not in fl["oldMenu"] and "ncf-group" not in fl["oldMenu"],
      "negative: ▾ у чипа движка больше нет (2026-09-26, вариант B) — даже если его попросить старыми опциями")

print("строка сервера движка (EngineStrip):")
st = got["strips"]
check(st["full"] == '<div class="engine-strip engine-ollama" data-t="node-engine" data-t-id="h1:ollama:11434" data-t-state="ok" '
      'title="loads &quot;on demand&quot;"><div class="es-main"><L><strong class="es-name">Ollama</strong>'
      '<span class="es-ver">0.34.4</span><span class="es-fill"></span><B><M></div><div class="es-sub"><W><N></div></div>',
      "строка сервера: в цвет движка; хук node-engine с id и состоянием (им же пользуется живая правка памяти); "
      "первая строка — тумблер, имя, версия, ↟, память; вторая — где слушает и что сказать; подсказка экранирована; "
      "defect-guard: места для ⤓ нет — скачивания в движок через караван нет (оператор, 2026-09-27), "
      "и переданное по-старому не рисуется")
check('<span class="es-ver">' not in st["bare"] and '<strong class="es-name">&lt;i&gt;x</strong>' in st["bare"]
      and st["bare"].startswith('<div class="engine-strip" data-t="node-engine"'),
      "negative: версии нет — её места нет; имя экранировано; без движка — без класса цвета")
check('class="engine-strip" ' in st["odd"] and 'data-t-id="&quot;&gt;&lt;b&gt;"' in st["odd"] and 'data-t-state="&quot;s"' in st["odd"],
      "negative: слово, не годное в имя класса, цвета не даёт; ключ и состояние экранированы")
check(st["caravan"] == '<div class="engine-strip engine-caravan" data-t="node-caravan" data-t-id="h1:caravan" data-t-state="ok" '
      'title=""><div class="es-main"><strong class="es-name">Caravan</strong><span class="es-ver">b9947</span>'
      '<span class="es-fill"></span></div></div>',
      "строка каравана — та же строка: свой хук (node-caravan), без тумблера; negative: сказать нечего — второй строки нет")
check('<div class="es-sub"><N></div>' in st["notesOnly"] and '<div class="es-sub">' not in st["bare"],
      "вторая строка — когда есть где слушает или что сказать; у пустой строки её нет")
check(st["build"] == '<div class="engine-strip engine-caravan" data-t="node-caravan" data-t-id="h1:caravan" data-t-state="ok" '
      'title=""><div class="es-main"><strong class="es-name">Caravan</strong><span class="es-ver">llama.cpp</span><C>'
      '<span class="es-fill"></span></div></div>',
      "строка каравана (2026-09-27): значок сборки — сразу за «llama.cpp», со своими кнопками; второй строки нет: "
      "ссылки на страницы моделей ушли в шапку каждой страницы (2026-10-24)")
check(st["buildAndLinks"] == st["build"],
      "negative: строка больше не берёт ссылок — переданные «links» не рисуются (их дом — шапка)")

print("модель без ячейки (ShelfLine):")
sl = got["shelf"]
check(sl["full"] == '<div class="shelf-line engine-ollama loaded" data-t="engine-model" data-t-id="h1:ollama:qwen2.5:0.5b">'
      '<button type="button" class="sl-plus" data-t="engine-model-reserve" data-t-id="h1:ollama:qwen2.5:0.5b" data-engine-reserve="h1" '
      'title="A cell with &quot;q&quot;" aria-label="A cell with &quot;q&quot;">⟦add⟧</button>'
      '<span class="sl-name" title="qwen2.5:0.5b">qwen2.5:0.5b</span><R><J><span class="sl-params">494.03M</span><A><M><E></div>',
      "пунктирная строка: «+» с атрибутами резерва и словами, что он сделает; имя; облако и работа; параметры; "
      "действия; память; отказ — в этом порядке; держит память — класс loaded")
check('<button type="button" class="sl-plus" data-t="engine-model-reserve" data-t-id="k" disabled title="busy" aria-label="busy">⟦add⟧</button>' in sl["noReserve"]
      and "loaded" not in sl["noReserve"] and "sl-params" not in sl["noReserve"] and 'class="shelf-line engine-lmstudio"' in sl["noReserve"],
      "negative: резерва сейчас нет — «+» выключен и говорит почему, а хук остаётся (живая проверка 2026-09-26: без "
      "него тест не находит кнопку именно тогда, когда её стоит проверить); не держит память — без loaded; параметров "
      "нет — их места нет")
esc = sl["escaped"]
check("<i>" not in esc and "<u>" not in esc and "&lt;i&gt;x" in esc and 'data-t-id="&quot;&gt;&lt;b&gt;"' in esc
      and 'class="shelf-line" ' in esc and 'title="&quot;w"' in esc,
      "имя, параметры, ключ и подсказка экранированы; слово, не годное в класс, цвета не даёт")

print("глаз машины (CellEye):")
off_words, on_words = e["words"]
check(e["off"].startswith(f'<button type="button" class="node-eye" data-cell-eye="controller" data-t="node-hide-idle" '
                          f'data-t-id="controller" aria-pressed="false" title="{off_words}" aria-label="{off_words}">'),
      "выключен — не нажат, хук node-hide-idle с id машины, слова cellsHideIdleOff из en.js")
check("node-eye-count" not in e["off"] and 'data-icon="vision"' in e["off"], "выключен — без счётчика, глаз открыт (без черты)")
check(f'aria-pressed="true" title="{on_words.replace("{count}", "16")}"' in e["on"]
      and '<span class="node-eye-count">16</span></button>' in e["on"] and 'data-icon="hidden"' in e["on"],
      "включён — нажат, говорит и показывает, сколько скрыто (16), глаз перечёркнут: скрытое названо вслух")
check('<span class="node-eye-count">0</span>' in e["badCount"] and '<span class="node-eye-count">0</span>' in e["negative"],
      "negative: мусор и минус в счётчике — 0, а не NaN и не минус")
check('"><b>' not in e["escaped"] and "&quot;&gt;&lt;b&gt;" in e["escaped"], "id машины экранируется")

print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m_ in _fail:
        print("  - " + m_)
    sys.exit(1)
print("js card-rows OK: строка ячейки, строка агента, место свёрнутой карточки — значениями")
