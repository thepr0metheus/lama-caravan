#!/usr/bin/env python3
"""Value snapshot: a cell's log in the Power step of its machine's page (static/js/cell-log.js, 1.3.623).

The step's Log tab draws what the cell reported going wrong and, under it, the server's own log, read from its machine
through the controller (GET /api/cell-log?cell=<cellId> → the scout's GET /api/llama-node/log). What was read is kept by
cell id, outside the page, so a repaint of the lane keeps it; it is read when it comes onto the page and again while it
stands there and grows (issue #676): the tab that is not open costs its machine nothing.

Pinned by value with a fake call, a fake clock and a small page (scripts/_js_dom.mjs): the section in each state (never
read, reading, read, refused, an administrator's alone — issue #772) and what it escapes, the words of a run, what a read asks and keeps (a refusal's own words,
a throw, a second read while one is under way, another run picked meanwhile), that no read names a machine or a port, the
section written over itself where it stands — the reader kept at the end or at their line, the keyboard and the picked
run kept —, when the page's log is read and when it is not, and the clicks and the choice of a run. The words come from
static/js/i18n/en.js.

Run: python3 scripts/test_js_cell_log.py
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def esc(text):
    """A word as the page writes it: escapeHtml of static/js/utils.js."""
    return (str(text).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
            .replace('"', "&quot;").replace("'", "&#39;"))


PROBE = r"""
import "./_js_globals.mjs";
import { Page } from "./_js_dom.mjs";
import { pathToFileURL } from "node:url";
const root = process.env.JS_ROOT;
const { CellLog } = await import(pathToFileURL(root + "/cell-log.js").href);
const en = (await import(pathToFileURL(root + "/i18n/en.js").href)).default;
const { setLang } = await import(pathToFileURL(root + "/i18n.js").href);
const { ApiRefusal } = await import(pathToFileURL(root + "/utils.js").href);
const out = { en: Object.fromEntries(Object.entries(en).filter(([k]) => k.startsWith("cwLogTail") || k === "onlyAdminSees")) };

const RUNS = [{ name: "llama-server.c22001.log", bytes: 40, modifiedAt: 300 },
              { name: "llama-server.c22001.20261024-204735.log", bytes: 90, modifiedAt: 200 }];
const OK = { ok: true, hostId: "box", cellId: "c22001", run: "llama-server.c22001.log", lines: ["load <model>", "srv listening"], runs: RUNS };
let clock = 1000;
const asked = [];
const answers = [];
// Every address asked, kept whole: none may name a machine or a port (a cell holds a port only while it runs).
const everAsked = [];
const call = async (url) => { asked.push(url); everAsked.push(url); const a = answers.shift(); if (a instanceof Error) throw a; return a; };
const mk = () => new CellLog({ call, now: () => clock, when: (e) => `T${e}` });
const tags = (h, re) => [...h.matchAll(re)].map((m) => m[1]);

// The section in each state.
let log = mk();
out.idle = log.html("c22001");
out.idleLive = log.html("c22001", { live: true });
log.cells.set("c22001", { state: "loading" });
out.loading = log.html("c22001");
log.cells.set("c22001", { state: "loading", error: "box: offline", reading: { run: "", quiet: false } });
out.again = log.html("c22001");
log.cells.set("c22001", { state: "error", error: "box: no log of cell c22001 <here>" });
out.error = log.html("c22001");
log.cells.set("c22001", { state: "ok", run: OK.run, runs: RUNS, lines: OK.lines, at: 1 });
out.ok = log.html("c22001", { live: true });
out.okStill = log.html("c22001", { live: false });
log.cells.set("c22001", { state: "ok", run: RUNS[1].name, runs: RUNS, lines: ["old"], at: 1 });
out.okEarlier = log.html("c22001", { live: true });
log.cells.set("c22001", { state: "ok", run: OK.run, runs: [RUNS[0]], lines: [], at: 1 });
out.okOneEmpty = log.html("c22001", { live: true });
log.cells.set("c22001", { state: "ok", run: OK.run, runs: RUNS, lines: OK.lines, at: 1, reading: { run: RUNS[1].name, quiet: false } });
out.okAsked = log.html("c22001");
log.cells.set("c22001", { state: "ok", run: OK.run, runs: RUNS, lines: OK.lines, at: 1, reading: { run: OK.run, quiet: true } });
out.okQuiet = log.html("c22001") === out.okStill;
out.present = ["llama-server.c22001.log", "llama-server.c22001.20261024-204735.log", "command-cell.c3f9a02b1.20261024-204735-1.log", ""]
  .map((n) => CellLog.present(n));

// A read: what it asks, what it keeps.
log = mk();
answers.push(OK);
out.loaded = await log.load("c22001");
out.askedFirst = asked.splice(0);
answers.push({ ...OK, run: RUNS[1].name, lines: ["the crash"] });
await log.load("c22001", { run: RUNS[1].name });
out.askedRun = asked.splice(0);
answers.push({ ok: false, error: "box: its scout 2.35.4 is older than 2.36.0" });
out.refused = await log.load("c22001");
answers.push({ ok: false });
out.refusedBare = await log.load("c22001");
// The machine's address is another one's by now (issue #771): the answer comes with a key, and the page has the words.
out.refusedKeyed = [];
for (const lang of ["ru", "en"]) {
  await setLang(lang);
  answers.push({ ok: false, error: "Studio: another machine answers at its address: Lab", key: "driverOtherMachine", params: { host: "Studio", other: "Lab" } });
  out.refusedKeyed.push((await log.load("c22001")).error);
}
answers.push(new Error("Network down"));
out.thrown = await log.load("c22001");
// A viewer's page (issue #772): the controller says who reads a log, and another refusal of the same status is still a refusal.
answers.push(new ApiRefusal({ status: 403, statusText: "Forbidden" }, { error: "read-only account", key: "onlyAdminSees", params: { path: "/api/cell-log" } }));
out.closed = [(await log.load("c22001")).state, log.html("c22001", { live: true })];
{ // Asked again as the assembly starts or falls: the words stay where they are while the answer is on its way.
  let answer;
  const again = new CellLog({ call: () => new Promise((_, no) => { answer = no; }), now: () => clock, when: String });
  const refusal = new ApiRefusal({ status: 403, statusText: "Forbidden" }, { error: "read-only account", key: "onlyAdminSees" });
  let read = again.load("c22001"); answer(refusal); await read;
  read = again.load("c22001", { quiet: true }); out.closedAgain = again.html("c22001"); answer(refusal); await read;
}
answers.push(new ApiRefusal({ status: 403, statusText: "Forbidden" }, { error: "read-only account" }));
out.forbidden = [(await log.load("c22001")).state, log.html("c22001")];
answers.push(OK);
out.opensLater = (await log.load("c22001")).state;
asked.splice(0);
let release;
const slow = new CellLog({ call: (url) => { asked.push(url); return new Promise((r) => { release = r; }); }, now: () => clock, when: (e) => `T${e}` });
const first = slow.load("c22001");
out.during = slow.of("c22001");
out.second = await slow.load("c22001");
out.askedOnce = asked.splice(0).length;
release(OK);
await first;
out.afterSlow = slow.of("c22001").state;

// Another run picked while one is read: it is read at once, and the answer of the one before is let go, whichever comes first.
const turns = new Map();
const racing = new CellLog({ call: (url) => { asked.push(url); return new Promise((r) => turns.set(url, r)); }, now: () => clock, when: (e) => `T${e}` });
const [now, then] = [racing.load("c22001", { run: OK.run }), racing.load("c22001", { run: RUNS[1].name })];
const [nowUrl, thenUrl] = asked.splice(0);
turns.get(thenUrl)({ ...OK, run: RUNS[1].name, lines: ["the crash"] });
await then;
turns.get(nowUrl)(OK);
await now;
out.raced = [racing.of("c22001").run, racing.of("c22001").lines, racing.of("c22001").reading];

// The page: the block of an assembly with its Log tab open, or another tab. `draws` — the page's own drawing, which writes the block anew.
const page = (log, cellId = "c22001") => {
  const doc = new Page("<main></main><input data-elsewhere>");
  const p = { doc, log, live: true, fell: undefined, cellId, open: true };
  p.view = () => doc.querySelector("[data-cell-log-view]");
  p.lines = () => doc.querySelector(".cw-tail-lines");
  p.draws = () => {
    const panel = p.open ? `<div data-cell-window-panel="log">${log.html(p.cellId, { live: p.live, fell: p.fell })}</div>` : '<div data-cell-window-panel="talk"></div>';
    doc.querySelector("main").innerHTML = `<section data-cell-details-live data-cell-id="${p.cellId}">${panel}</section>`;
    return log.follow(doc);
  };
  // A person's own scroll: the place, and the event the browser gives after it.
  p.scroll = (top) => { p.lines().scrollTop = top; doc.fire("scroll", { target: p.lines() }); };
  return p;
};
const settle = async (times = 8) => { for (let i = 0; i < times; i += 1) await new Promise((done) => setImmediate(done)); };
const held = (p) => p.doc.activeElement.getAttribute?.("data-t") ?? null;

// Written over itself where it stands: nothing of it is another element, so nothing is taken from the hand on it.
{
  const log = mk(), p = page(log);
  log.bind(p.doc);
  answers.push(OK);
  p.draws();
  await settle();
  const lines = p.lines(), pick = p.doc.querySelector("[data-cell-log-run]"), refresh = p.doc.querySelector("[data-cell-log-refresh]");
  out.opened = [lines.textContent, lines.scrollTop, p.view().getAttribute("data-t-state"), asked.splice(0).length];
  refresh.focus();
  answers.push({ ...OK, lines: [...OK.lines, "slot 1 is idle"] });
  p.doc.press("[data-cell-log-refresh]");
  const during = [p.view().getAttribute("aria-busy"), held(p)];
  p.doc.press("[data-cell-log-refresh]");
  await settle();
  out.pressed = { during, after: [p.view().getAttribute("aria-busy"), held(p)], same: [p.lines() === lines, p.doc.querySelector("[data-cell-log-refresh]") === refresh], words: lines.textContent, end: lines.scrollTop, asked: asked.splice(0).length };
  // The page's own read of a log that grows: not a word of it over the log, the list of runs stays in the hand.
  pick.focus();
  clock += 5000;
  answers.push(OK);
  p.log.follow(p.doc);
  const quiet = [p.view().getAttribute("aria-busy"), held(p)];
  await settle();
  out.quiet = [...quiet, p.doc.querySelector("[data-cell-log-run]") === pick, held(p), asked.splice(0).length];
  // A run picked while the page reads: the choice stands, and its lines come.
  clock += 5000;
  answers.push(OK, { ...OK, run: RUNS[1].name, lines: ["the crash"] });
  p.log.follow(p.doc);
  pick.value = RUNS[1].name;
  p.doc.fire("change", { target: pick });
  const picked = pick.value;
  await settle();
  out.picked = [picked, pick.value, p.lines().textContent, asked.splice(0).length];
  // The run picked is on the machine no more, and the newest was read instead of it: the choice says which lines these are.
  answers.push(OK);
  p.doc.fire("change", { target: pick });
  await settle();
  out.gone = [pick.value, asked.splice(0).length];
  // Refused, and asked again: the press stays under the hand, and is «Refresh» when the log has come.
  answers.push({ ok: false, error: "box: offline" });
  p.doc.press("[data-cell-log-refresh]");
  await settle();
  p.doc.querySelector("[data-cell-log-show]").focus();
  answers.push(OK);
  p.doc.press("[data-cell-log-show]");
  const again = [p.view().getAttribute("data-t-state"), held(p)];
  await settle();
  out.retried = [...again, held(p)];
  asked.splice(0);
}

// Where the lines are read: at their end, or where the person scrolled them to, whoever writes them anew.
{
  const log = mk(), p = page(log), at = {};
  log.bind(p.doc);
  answers.push(OK);
  p.draws();
  await settle();
  p.draws();
  at.drawn = p.lines().scrollTop;
  p.scroll(120);
  p.draws();
  at.up = p.lines().scrollTop;
  answers.push(OK);
  await log.load("c22001", { run: OK.run, doc: p.doc });
  at.read = p.lines().scrollTop;
  p.open = false; p.draws(); p.open = true;
  answers.push(OK);
  p.draws();
  at.back = p.lines().scrollTop;
  await settle();
  p.scroll(340); p.draws();
  at.end = p.lines().scrollTop;
  out.place = at;
  asked.splice(0);
}
out.paintNone = (() => { const doc = new Page("<main></main>"); mk().paint(doc, "c22001"); return "quiet"; })();

// What is read, and when: only what the page shows.
{
  const log = mk(), p = page(log), seen = [];
  const said = async (what) => { await settle(); seen.push([what, asked.splice(0).map((url) => url.split("run=")[1] || "newest")]); };
  const beat = async (seconds) => { for (let i = 0; i < seconds; i += 1) { clock += 1000; log.follow(p.doc); await settle(2); } };
  log.bind(p.doc);
  answers.push(...Array.from({ length: 40 }, () => OK));
  p.open = false; p.draws(); await beat(30); await said("the talk is open");
  p.open = true; p.draws(); await said("the log is opened");
  await beat(4); await said("4 s"); await beat(1); await said("the fifth"); await beat(30); await said("30 s more");
  p.draws(); p.draws(); await said("the page drawn anew");
  p.open = false; p.draws(); await beat(30); await said("the talk again");
  p.open = true; p.draws(); await said("back to the log");
  p.live = false; p.draws(); await said("it stopped"); await beat(30); await said("it stands");
  // A start that dies never ran: the page draws the assembly standing before it and after it, and only its fall has another moment.
  p.fell = "2026-12-24T13:09:02+0400"; p.draws(); await said("a start fell"); await beat(30); p.draws(); await said("it stays fallen");
  p.fell = "2026-12-24T13:09:32+0400"; p.draws(); await said("the next start fell too"); await beat(30); await said("and stays fallen");
  p.fell = undefined; p.live = true; p.draws(); await said("it runs again");
  p.cellId = "c22002"; p.draws(); await said("another assembly");
  p.cellId = "c22001"; p.draws(); await said("back to it");
  answers.length = 0;
  answers.push({ ...OK, run: RUNS[1].name }, { ...OK, run: RUNS[1].name });
  await log.load("c22001", { run: RUNS[1].name, doc: p.doc }); asked.splice(0);
  await beat(30); await said("an earlier run");
  answers.unshift({ ...OK, run: RUNS[1].name });
  p.live = false; p.fell = "2026-12-24T13:20:00+0400"; p.draws(); await said("it fell under an earlier run");
  answers.unshift(OK); p.live = true; p.fell = undefined; p.draws(); await settle(); asked.splice(0);
  answers.length = 0; answers.push({ ok: false, error: "box: offline" });
  await log.load("c22001", { doc: p.doc }); asked.splice(0);
  await beat(30); await said("refused");
  out.reads = seen;
}
// A read under way when the log comes onto the page is not doubled, and the log is still read after it.
{
  let give; const log = new CellLog({ call: (url) => { asked.push(url); return new Promise((done) => { give = done; }); }, now: () => clock, when: String }), p = page(log);
  p.draws(); p.live = false; p.draws(); const once = asked.length; give(OK); await settle(); p.draws(); out.owed = [once, asked.splice(0).length]; give(OK); await settle();
}

// Clicks and the choice of a run.
log = mk();
const el = (data, closest = {}) => ({ dataset: data, value: data.value || "", closest: (s) => closest[s] ?? null });
const quiet = { querySelector: () => null };
answers.push(OK);
const show = el({ cellLogShow: "c22001" });
await log.onClick({ target: el({}, { "[data-cell-log-show], [data-cell-log-refresh]": show }) }, quiet);
out.clickShow = asked.splice(0);
answers.push(OK);
const refresh = el({ cellLogRefresh: "c22001" });
log.cells.set("c22001", { ...log.of("c22001"), run: RUNS[1].name });
await log.onClick({ target: el({}, { "[data-cell-log-show], [data-cell-log-refresh]": refresh }) }, quiet);
out.clickRefresh = asked.splice(0);
// The path's Power node opens the step with whichever tab was open: the press itself reads nothing.
out.clickNode = [log.onClick({ target: el({}, { '[data-build-step="power"]': el({}, { "[data-cell-details-live]": { dataset: { cellId: "c3f9a02b1" }, hasAttribute: () => true } }) }) }, quiet), asked.splice(0)];
out.clickElse = log.onClick({ target: el({}) }, quiet);
answers.push(OK);
const pick = el({ cellLogRun: "c22001", value: RUNS[1].name });
await log.onChange({ target: el({}, { "[data-cell-log-run]": pick }) }, quiet);
out.changeRun = asked.splice(0);
out.changeElse = log.onChange({ target: el({}) }, quiet);
out.everAsked = everAsked;
""" + emit("out")


def main():
    node = find_node()
    if node is None:
        print("js cell-log: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_cell_log.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {"JS_ROOT": str(ROOT / "static" / "js"), "PATH": "/usr/bin:/bin", "JS_STUBS": "command-preview,favorites,llama-edit,form,remote-cells,cloud,topology-render,polling"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True,
                              text=True, cwd=ROOT, env=env, timeout=60)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js cell-log: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:1500])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    en = got["en"]

    print("секция в каждом состоянии:")
    idle = got["idle"]
    check('data-cell-log-view="c22001" data-cell-log-live=""' in idle and 'data-t="cell-log" data-t-id="c22001" data-t-state="idle"' in idle
          and f'aria-label="{esc(en["cwLogTailTitle"])}"' in idle and "<h4" not in idle and esc(en["cwLogTailLead"]) in idle
          and f'data-cell-log-show="c22001" data-t="cell-log-show" data-t-id="c22001">{en["cwLogTailShow"]}</button>' in idle,
          "не прочитан — строка о чём это и кнопка «Show the log»; секция помнит ключ ячейки; имя журнала — у секции, для чтеца экрана: заголовка над ней нет, его говорит вкладка (#676)")
    check('data-cell-log-live="1"' in got["idleLive"] and 'data-cell-log-live=""' not in got["idleLive"],
          "работающая ячейка — секция помечена живой (по метке тик перечитывает)")
    check('data-t-state="loading"' in got["loading"] and en["cwLogTailLoading"] in got["loading"] and "cell-log-show" not in got["loading"],
          "читается впервые — крутится и так и пишет; negative: кнопки нет, второго чтения не нажать")
    again = got["again"]
    check('data-t-state="loading"' in again and en["cwLogTailLoading"] in again and f'>{en["cwLogTailRetry"]}</button>' in again and "box: offline" not in again and " disabled" not in again,
          "читается снова после отказа — слов отказа уже нет, а «Try again» остаётся под рукой: клавиатура стоит на ней")
    err = got["error"]
    check('data-t-state="error"' in err and "box: no log of cell c22001 &lt;here&gt;" in err and 'role="alert"' in err
          and f'>{en["cwLogTailRetry"]}</button>' in err,
          "отказ — его собственные слова, экранированы, и «Try again»")
    ok = got["ok"]
    check('data-t-state="ok"' in ok and '<pre class="cw-tail-lines" data-t="cell-log-lines" data-t-id="c22001">load &lt;model&gt;\nsrv listening</pre>' in ok,
          "прочитан — строки как есть, экранированы, одна под другой")
    check('<option value="llama-server.c22001.log" selected>' + en["cwLogTailNow"].replace("{time}", "T300") + "</option>" in ok
          and '<option value="llama-server.c22001.20261024-204735.log">' + en["cwLogTailBefore"].replace("{time}", "T200") + "</option>" in ok
          and 'data-cell-log-run="c22001" data-t="cell-log-run"' in ok,
          "выбор запуска — этот запуск и прежний, со временем последней строки; выбран читаемый")
    check(en["cwLogTailCount"].replace("{n}", "2") in ok and 'data-cell-log-refresh="c22001" data-t="cell-log-refresh"' in ok,
          "сколько строк и «Refresh»")
    check(en["cwLogTailLive"] in ok and en["cwLogTailLive"] not in got["okStill"] and en["cwLogTailLive"] not in got["okEarlier"],
          "«перечитывается» — только у работающей и только на этом запуске; negative: у стоящей и у прежнего запуска — нет")
    one = got["okOneEmpty"]
    check("<select" not in one and '<span class="cw-tail-run-one">' + en["cwLogTailNow"].replace("{time}", "T300") + "</span>" in one
          and en["cwLogTailEmpty"] in one and "cw-tail-lines" not in one,
          "один запуск — без выбора, просто подпись; пустой журнал — словами, а не пустая рамка")
    asked = got["okAsked"]
    check('aria-busy="true"' in asked and " disabled" not in asked and '<option value="llama-server.c22001.20261024-204735.log" selected>' in asked and asked.count(" selected") == 1
          and got["okQuiet"] is True,
          "человек попросил другой запуск — выбран он, секция говорит, что занята, и ничего не закрыто: закрытый элемент отдал бы клавиатуру; negative: страница перечитывает сама — в секции ни слова об этом")
    check(got["present"] == [True, False, False, False], "этот запуск — журнал без отметки времени; прежние — с отметкой rotate")

    print("чтение:")
    check(got["askedFirst"] == ["/api/cell-log?cell=c22001"] and got["loaded"]["state"] == "ok"
          and got["loaded"]["lines"] == ["load <model>", "srv listening"] and got["loaded"]["run"] == "llama-server.c22001.log"
          and got["loaded"]["at"] == 1000,
          "читает через контроллер по имени ячейки (cell=); держит строки, запуск, список и когда прочитано")
    check(got["askedRun"] == ["/api/cell-log?cell=c22001&run=llama-server.c22001.20261024-204735.log"],
          "прежний запуск — его имя уходит в запросе")
    ever = got["everAsked"]
    check(len(ever) >= 8 and all(u.startswith("/api/cell-log?cell=") and "hostId" not in u and "port" not in u for u in ever),
          "negative: ни один запрос журнала не называет ни машину, ни порт — только имя ячейки: порт у неё лишь пока она работает, "
          "и журналы идут за её именем, на каком бы порту она ни работала")
    check(got["refused"]["state"] == "error" and got["refused"]["error"] == "box: its scout 2.35.4 is older than 2.36.0"
          and got["refused"]["lines"] == ["the crash"],
          "отказ — его слова; negative: прочитанное раньше не стирается молча, состояние говорит «ошибка»")
    check(got["refusedBare"]["error"] == en["cwLogTailNone"], "отказ без слов — «The log could not be read», а не пусто")
    check(got["refusedKeyed"] == ["По адресу машины «Studio» отвечает другая машина «Lab».",
                                  "Another machine, Lab, answers at the address of Studio."],
          "отказ с ключом внутри ответа (#771) — словами страницы, на языке читателя")
    check(got["thrown"]["state"] == "error" and got["thrown"]["error"] == "Network down", "исключение — его текст, тоже ошибкой")
    state, closed = got["closed"]
    check(state == "closed" and 'data-t-state="closed"' in closed and f'<p class="cw-empty">{esc(en["onlyAdminSees"])}</p></section>' in closed
          and "<button" not in closed and 'role="alert"' not in closed and "403" not in closed,
          "журнал только для администратора (#772) — секция на месте и говорит это словами; negative: ни кнопки, ни тревоги, ни номера ответа")
    check(got["closedAgain"] == closed.replace('data-cell-log-live="1"', 'data-cell-log-live=""'), "negative: новое чтение закрытого журнала не меняет слов на колесо ожидания")
    state, forbidden = got["forbidden"]
    check(state == "error" and "read-only account" in forbidden and f'>{en["cwLogTailRetry"]}</button>' in forbidden and got["opensLater"] == "ok",
          "negative: другой отказ с тем же номером — по-прежнему отказ с «Try again»; ответ пришёл — журнал виден")
    check(got["during"]["state"] == "loading" and got["during"]["reading"] == {"run": "", "quiet": False} and got["second"]["reading"] == {"run": "", "quiet": False}
          and got["askedOnce"] == 1 and got["afterSlow"] == "ok",
          "negative: второе чтение того же, пока идёт первое, не уходит — один запрос; после ответа — прочитано")
    check(got["raced"] == ["llama-server.c22001.20261024-204735.log", ["the crash"], None],
          "выбрали другой запуск, пока читался этот — читается сразу; negative: опоздавший ответ прежнего чтения выбранного не заменяет")

    print("на странице:")
    tail = "load <model>\nsrv listening"
    check(got["opened"] == [tail, 640, "ok", 1], "вкладку открыли — журнал прочитан и стоит у своего конца")
    pressed = got["pressed"]
    check(pressed["during"] == ["true", "cell-log-refresh"] and pressed["after"] == [None, "cell-log-refresh"] and pressed["same"] == [True, True]
          and pressed["words"] == tail + "\nslot 1 is idle" and pressed["end"] == 640 and pressed["asked"] == 1,
          "«Refresh» с клавиатуры: новые строки пришли в тот же элемент, читатель у конца, клавиатура осталась на «Refresh»; negative: второе нажатие, пока читается, второго запроса не шлёт")
    check(got["quiet"] == [None, "cell-log-run", True, "cell-log-run", 1],
          "страница перечитала сама: список запусков — тот же элемент, клавиатура на нём, секция занятой не названа")
    check(got["picked"] == ["llama-server.c22001.20261024-204735.log", "llama-server.c22001.20261024-204735.log", "the crash", 2],
          "запуск выбрали, пока страница читала сама — выбор остался, пришли его строки")
    check(got["gone"] == ["llama-server.c22001.log", 1], "вместо выбранного запуска машина прочитала новейший — в выборе стоит тот, чьи это строки")
    check(got["retried"] == ["loading", "cell-log-show", "cell-log-refresh"], "отказ, «Try again» с клавиатуры: пока читается, она под рукой, потом клавиатура на «Refresh», а не на странице")
    check(got["place"] == {"drawn": 640, "up": 120, "read": 120, "back": 120, "end": 640},
          "место в журнале своё: страница написала блок заново, журнал перечитан, сходили на «Разговор» — читатель у конца или на строке, до которой прокрутил")
    check(got["paintNone"] == "quiet", "negative: секции на странице нет — ничего, без ошибки")

    print("что читается и когда:")
    own, earlier = "llama-server.c22001.log", "llama-server.c22001.20261024-204735.log"
    reads = dict(got["reads"])
    check(reads["the talk is open"] == [] and reads["the talk again"] == [], "открыт «Разговор» — за 30 с к машине о журнале не ушло ни одного запроса (#676, урок #735)")
    check(reads["the log is opened"] == ["newest"] and reads["back to the log"] == [own] and reads["another assembly"] == ["newest"] and reads["back to it"] == [own],
          "журнал появился на странице — открыли вкладку, вернулись к ней, открыли другую сборку, вернулись к этой — читается сразу")
    check(reads["4 s"] == [] and reads["the fifth"] == [own] and reads["30 s more"] == [own] * 6 and reads["the page drawn anew"] == [],
          "пока он на странице и растёт — раз в 5 с, не чаще; negative: перепись страницы сама по себе не читает")
    check(reads["it stopped"] == [own] and reads["it stands"] == [] and reads["it runs again"] == [own],
          "сборка встала под открытым журналом — он дочитан один раз, её последние строки видны; дальше у стоящей не читается; заработала — читается")
    check(reads["a start fell"] == [own] and reads["the next start fell too"] == [own] and reads["it stays fallen"] == [] and reads["and stays fallen"] == [],
          "старт упал, и следующий упал тоже: сборка всё это время стоит, а строки под словами о сбое — каждый раз последнего запуска (#764); negative: тот же сбой ни тиком, ни переписью страницы снова не читается")
    check(reads["it fell under an earlier run"] == [earlier], "человек читал прежний запуск — при новом сбое остаётся он, а не новейший")
    check(reads["an earlier run"] == [] and reads["refused"] == [], "negative: прежний запуск не меняется, отказ сам не повторяется — тик их не читает")
    check(got["owed"] == [1, 2], "сборка встала, пока журнал читался: второго запроса рядом нет, но после ответа журнал дочитан")

    print("клики и выбор запуска:")
    check(got["clickShow"] == ["/api/cell-log?cell=c22001"], "«Show the log» — читает новейший запуск")
    check(got["clickRefresh"] == ["/api/cell-log?cell=c22001&run=llama-server.c22001.20261024-204735.log"],
          "«Refresh» — перечитывает тот запуск, что выбран")
    check(got["clickNode"] == [None, []] and got["clickElse"] is None,
          "negative: нажатие на узел «Питание» само журнала не читает — открытой может быть вкладка «Разговор»; клик мимо — ничего")
    check(got["changeRun"] == ["/api/cell-log?cell=c22001&run=llama-server.c22001.20261024-204735.log"]
          and got["changeElse"] is None,
          "выбор запуска — читает выбранный; negative: изменение другого поля — ничего")

    print()
    if _fail:
        print(f"js cell-log FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print("js cell-log OK: секция, чтение, запись на месте, что читается и когда, клики журнала ячейки — значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
