#!/usr/bin/env python3
"""Actual llama-build.js and llama-build-panel.js: llama.cpp's build on a machine, as /engines shows it, and what its buttons ask (issue #306).

What is pinned, and why each matters:
- The version line. llama.cpp's servers from 0.8.0-dev on say «version: 0.8.0-dev (build 2744, commit 8642541b2)»; the old pattern read only
  «version: 9947 (abc1234)», so every machine with a new build lost its chip and its ⇪ on the board and on /engines. Both lines read alike
  now, and a line in neither form is still no build (never a number made up).
- The panel's states: no build, a build, a build running, a build that failed; the newest release read, being read, not known; the earlier
  builds unread, read, empty, refused. Each says its own words — «not known» is never drawn as «no release», a refusal never as an empty list.
- «Update…» sends the tag the operator saw (the newest release filled in) or what they typed; an empty box is the newest release when the
  build starts and the words say so; cancel and «no» send nothing; a refusal is said as it came. «Restore» sends the build's id.
- No tag has words of its own: the question, the toast, the running and the failed job of the newest release say it in their own words,
  never «{tag}» filled with «the newest release» (Russian declines those words: «новейший выпуск готова» on the live panel, 29.11.2026).
  A job that ended well names no tag at all: the «Now» row says what runs.
- The archived build the machine runs says «Now» instead of «Restore» (the update script archives every build it makes, the running one too).
- The newest release is asked of GitHub once per page; the earlier builds of a machine once per opening.
- The words exist in every language and keep the placeholders the code fills.
- Wiring: the tab draws the panel and binds it; the scout's update script refuses a tag that is not there instead of building master.

The modules are loaded FOR REAL; i18n, utils and dialogs are stubbed (a key stands for its words with its values, `escapeHtml` escapes).

Run: python3 scripts/test_js_llama_build_panel.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
LANGS = sorted(p.stem for p in (ROOT / "static" / "js" / "i18n").glob("*.js"))

PROBE = r'''
import assert from "node:assert/strict";
const esc = (s) => String(s ?? "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
globalThis.__stubValues = { "i18n.lang": "en" };
globalThis.__stubReturns = {
  "i18n.t": (k, v) => v ? `«${k}» ${JSON.stringify(v)}` : `«${k}»`,
  "utils.escapeHtml": esc,
};
const { LlamaBuild } = await import("../static/js/llama-build.js");
const { LlamaArchives, LlamaBuildPanel, LlamaRelease } = await import("../static/js/llama-build-panel.js");
const pass = [];
const pin = (cond, why) => { assert.ok(cond, why); pass.push(why); };

const NEW = "version: 0.8.0-dev (build 2744, commit 8642541b2)";
const OLD = "version: 9947 (abc1234)";

// ── the version line ──
{
  assert.deepEqual(LlamaBuild.of(NEW), { build: 2744, commit: "8642541b2", release: "0.8.0-dev" });
  assert.deepEqual(LlamaBuild.of(OLD), { build: 9947, commit: "abc1234", release: "" });
  pin(NEW.match(LlamaBuild.OLD) === null, "negative: the old pattern alone reads nothing of the new line — what hid the chip and its ⇪");
  pin(LlamaBuild.of("version: unknown") === null && LlamaBuild.of("") === null && LlamaBuild.of(null) === null,
    "a line in neither form, and none, is no build");
  pin(LlamaBuild.number(NEW) === "2744" && LlamaBuild.number(OLD) === "9947" && LlamaBuild.number(" b9950 ") === "b9950",
    "the number reads from both lines; a line with none is said as it is");
}

const node = (over = {}) => ({ id: "h1", name: "box", llamaBinaryVersion: NEW, llamaBinaryMtime: "2026-10-28T12:00:00", llamaUpdate: {}, ...over });
const readRelease = { state: "read", tag: "b12549", date: "2026-11-27", error: "" };

// ── the panel's states ──
{
  const none = LlamaBuildPanel.of(node({ llamaBinaryVersion: "" }), readRelease);
  pin(none.state === "none" && none.html().includes('data-t-state="none"') && none.html().includes("«enginesMachineNoBuild»")
      && !none.html().includes("data-llama-update"), "a machine with no build says so and offers no update");

  const ok = LlamaBuildPanel.of(node(), readRelease);
  const words = ok.nowWords();
  pin(ok.state === "ok" && words.includes("llamaPanelNowValue") && words.includes("0.8.0-dev") && words.includes("8642541b2") && words.includes("Oct 28, 2026"),
    "a new build says its release word, its commit and the day it was built");
  pin(ok.html().includes('data-llama-update="h1"') && !/data-llama-update="h1"[^>]*disabled/.test(ok.html()), "a built machine offers «Update…»");
  pin(ok.html().includes("b12549") && ok.html().includes("Nov 27, 2026") && ok.html().includes('data-t="llama-build-latest" data-t-state="read"'),
    "the newest release is said with its day");
  const oldWords = LlamaBuildPanel.of(node({ llamaBinaryVersion: OLD, llamaBinaryMtime: "" }), readRelease).nowWords();
  pin(oldWords.includes("llamaPanelNowValueNoDate") && oldWords.includes("b9947"), "an old line names its build as b<number>, and no day it does not know");
  const odd = LlamaBuildPanel.of(node({ llamaBinaryVersion: "version: weird" }), readRelease);
  pin(odd.nowWords() === "version: weird", "a line in neither form is said in the scout's words, never a number made up");

  const running = LlamaBuildPanel.of(node({ llamaUpdate: { running: true, tag: "b12549", lastLine: "[ 42%] Building CUDA object" } }), readRelease);
  pin(running.state === "building" && /data-llama-update="h1"[^>]*disabled/.test(running.html())
      && running.jobWords().includes("llamaPanelBuilding") && running.jobWords().includes("42%"),
    "a running build says its tag and its last line, and «Update…» waits");
  const failed = LlamaBuildPanel.of(node({ llamaUpdate: { done: true, rc: 1, tag: "b99999", lastLine: "llama.cpp has no tag or commit 'b99999'" } }), readRelease);
  pin(failed.state === "failed" && failed.jobWords().includes("llamaPanelFailed") && failed.jobWords().includes("no tag or commit")
      && failed.html().includes('data-t="llama-build-job" data-t-state="failed"'), "a failed build says the line it ended on");
  const coloured = LlamaBuildPanel.of(node({ llamaUpdate: { done: true, rc: 1, tag: "b1", lastLine: "\u001b[0;31m[error]\u001b[0m  nothing was built." } }), readRelease);
  pin(coloured.jobWords().includes("[error]  nothing was built.") && !coloured.jobWords().includes("\u001b"),
    "a line the script coloured for a terminal is said without its codes");
  const built = LlamaBuildPanel.of(node({ llamaUpdate: { done: true, rc: 0, tag: "b12549" } }), readRelease);
  pin(built.state === "ok" && built.jobWords() === "«llamaPanelBuilt»",
    "a build that ended well says that assemblies take it at their next start — what runs now is the «Now» row's, read from the binary");
  // A job with no tag built the newest release of its start: its words are words of their own, never «{tag}» filled with a filler —
  // «новейший выпуск готова» and «до новейший выпуск» on the live panel, 29.11.2026.
  const newestRunning = LlamaBuildPanel.of(node({ llamaUpdate: { running: true, tag: "", lastLine: "[ 7%] Building" } }), readRelease).jobWords();
  pin(newestRunning.startsWith("«llamaPanelBuildingNewest»") && newestRunning.includes("7%") && !newestRunning.includes('"tag"'),
    "a build of the newest release (empty tag) says so in its own words, with its last line and no empty tag");
  const newestFailed = LlamaBuildPanel.of(node({ llamaUpdate: { done: true, rc: 1, tag: " ", lastLine: "" } }), readRelease).jobWords();
  pin(newestFailed.startsWith("«llamaPanelFailedNewest»") && newestFailed.includes("llamaPanelNoLine") && !newestFailed.includes('"tag"'),
    "a failed build of the newest release says so in its own words, and a blank tag is no tag");
  pin(!running.jobWords().includes("Newest") && !failed.jobWords().includes("Newest"), "negative: a named tag keeps the words that name it");
  pin(LlamaBuildPanel.of(node(), readRelease).jobWords() === "", "no job: no words");

  const reading = LlamaBuildPanel.of(node(), { state: "reading" }).latestHtml();
  const unknown = LlamaBuildPanel.of(node(), { state: "failed", error: "GitHub 403" }).latestHtml();
  pin(reading.includes("llamaPanelLatestReading") && reading.includes('data-t-state="reading"'), "the newest release being read says so");
  pin(unknown.includes("llamaPanelLatestFailed") && unknown.includes("GitHub 403") && unknown.includes('data-t-state="failed"'),
    "a release that could not be read is «not known» with the reason — never drawn as no release");

  const unread = LlamaBuildPanel.of(node(), readRelease, { state: "unread", rows: [], error: "" }).archiveHtml();
  pin(unread.includes('data-t-state="unread"') && !unread.includes(" open") && !unread.includes("llama-build-restore"),
    "the earlier builds are not read until their list is opened");
  const rows = [{ id: "20261027T100000Z-1a2b3c4d", version: OLD, commit: "1a2b3c4d5e6f7a8b", builtAt: "2026-10-27T10:00:00Z", sizeMb: 512.4 }];
  const read = LlamaBuildPanel.of(node(), readRelease, { state: "read", rows, error: "" }).archiveHtml();
  pin(read.includes('data-llama-build="20261027T100000Z-1a2b3c4d"') && read.includes("9947 · 1a2b3c4d5e6f · Oct 27, 2026 · 512 MB") && read.includes(" open"),
    "each earlier build says its number, commit, day and size, with «Restore» naming its id");
  const epoch = LlamaBuildPanel.of(node(), readRelease, { state: "read", rows: [{ id: "e", version: NEW, commit: "8642541b2", builtAt: 1795976014, sizeMb: 399 }], error: "" }).archiveHtml();
  pin(epoch.includes("Nov 29, 2026") && !epoch.includes("1795976014"),
    "an archived build's day as the script writes it — epoch seconds — is said as a date, never the raw number (found live 29.11.2026)");
  pin(LlamaBuildPanel.day("not a day") === "" && LlamaBuildPanel.day(null) === "" && LlamaBuildPanel.day("") === "",
    "what is no moment is no day, never the words shown as one");
  pin(LlamaBuildPanel.of(node(), readRelease, { state: "read", rows: [], error: "" }).archiveHtml().includes("llamaPanelArchiveNone"),
    "an empty archive says so");
  pin(LlamaBuildPanel.of(node(), readRelease, { state: "failed", rows: [], error: "scout silent" }).archiveHtml().includes("scout silent"),
    "an archive the scout did not give is said with the reason, not drawn as empty");
  const busyRestore = LlamaBuildPanel.of(node({ llamaUpdate: { running: true } }), readRelease, { state: "read", rows, error: "" }).archiveHtml();
  pin(/data-t="llama-build-restore"[^>]*disabled/.test(busyRestore), "«Restore» waits while a build runs");

  // The update script keeps every build it makes, the running one among them (found live 29.11.2026: «3558 · 171527522 … Restore» for
  // the build the machine ran). That row says «Now»; bringing it back would copy it over itself.
  const both = [{ id: "now", version: NEW, commit: "8642541b2", builtAt: 1795976014, sizeMb: 545 },
                { id: "before", version: OLD, commit: "1a2b3c4d5e6f7a8b", builtAt: 1795970000, sizeMb: 399 }];
  const listed = LlamaBuildPanel.of(node(), readRelease, { state: "read", rows: both, error: "" }).archiveHtml();
  const rowOf = (id) => listed.match(new RegExp(`<li[^>]*data-t-id="${id}"[^]*?</li>`))?.[0] ?? "";
  pin(rowOf("now").includes('data-t-state="now"') && rowOf("now").includes("«llamaPanelNow»") && !rowOf("now").includes("llama-build-restore"),
    "the archived build the machine runs says «Now» and offers no «Restore»");
  pin(rowOf("before").includes('data-t-state="earlier"') && rowOf("before").includes('data-llama-build="before"'),
    "negative: an earlier build keeps its «Restore»");
  const panel = LlamaBuildPanel.of(node(), readRelease);
  pin(panel.runs({ commit: "8642541b2f0e" }) && panel.runs({ commit: "8642541" }),
    "a commit named longer or shorter than the binary's, down to git's seven characters, is the running build");
  pin(!panel.runs({ commit: "864254" }) && !panel.runs({ commit: "" }) && !panel.runs({}) && !panel.runs({ commit: "1a2b3c4d" }),
    "negative: a stub of a commit, none and another commit are not the running build");
  pin(!LlamaBuildPanel.of(node({ llamaBinaryVersion: "version: weird" }), readRelease).runs({ commit: "8642541b2" }),
    "negative: a machine whose line names no commit runs no archived build — not known is not now");
}

// ── the build of before and the package (#229) ──
{
  const { PackageStanding } = await import("../static/js/package-standing.js");
  const viewer = LlamaBuildPanel.of(node(), readRelease).html();
  const admin = LlamaBuildPanel.of(node(), readRelease, undefined, { admin: true }).html();
  pin(viewer.includes('data-t="llama-build-move"') && viewer.includes("«llamaPanelMove»") && !viewer.includes("data-engines-act"),
    "the panel of the build of before says the way to the package to every reader, and a viewer gets no button for it");
  pin(admin.includes('data-engines-act="install" data-engines-act-id="llama-server"') && admin.includes("«enginesInstallOn»"),
    "an admin's button opens the card's «Install on a machine…» for llama.cpp");
  const L = "llama-server";
  pin(PackageStanding.of(node(), L) === null && PackageStanding.of(node({ enginePackages: { [L]: { versions: [] } } }), L) === null
      && PackageStanding.of(null, L) === null, "a machine that holds no version of the package whole is none: the page draws its build of before");
  pin(PackageStanding.of(node({ enginePackages: { prism: { versions: ["prism-b1"], use: { state: "pin", version: "prism-b1" } } } }), L) === null,
    "negative: another engine's versions are not llama.cpp's");
  const pkg = (use, extra = {}) => PackageStanding.of(node({ enginePackages: { [L]: { versions: ["v1.1.0", "b12854"], use, pin: "v1.1.0", ...extra } } }), L);
  const t = (k, v) => v ? `«${k}» ${JSON.stringify(v)}` : `«${k}»`;
  const pinned = pkg({ state: "pin", version: "v1.1.0", chosen: null });
  pin(pinned.inUse && pinned.words(t).startsWith("«enginePackageInUse»") && pinned.words(t).includes("v1.1.0") && pinned.words(t).includes("enginesVerInUsePin"),
    "the package's version in use says its version and how it came to be in use");
  pin(pkg({ state: "chosen", version: "b12854", chosen: "b12854" }).words(t).includes("enginesVerInUseChosen"), "a version chosen for the machine says so");
  const lost = pkg({ state: "missing", version: null, chosen: "b12900" });
  pin(!lost.inUse && lost.words(t).startsWith("«enginesVerMissing»") && lost.words(t).includes("b12900"), "a chosen version the machine lost says so, in the table's words");
  const idle = pkg({ state: "none", version: null, chosen: null });
  pin(!idle.inUse && idle.words(t).startsWith("«enginesVerNone»") && idle.words(t).includes("v1.1.0"), "versions none of which is in use: said so, with the package's version, in the table's words");
  const odd = pkg({ state: "sideways" });
  pin(odd.state === "unreadable" && !odd.inUse && odd.words(t).startsWith("«enginePackageUnreadable»"),
    "negative: a state the page does not know is not drawn as one it knows");
}

// ── the newest release ──
{
  let asked = 0;
  const r = new LlamaRelease(async (url) => { asked++; assert.equal(url, LlamaRelease.URL); return { ok: true, status: 200, json: async () => ({ tag_name: "b12549", published_at: "2026-11-27T10:00:00Z" }) }; });
  await Promise.all([r.read(), r.read()]);
  await r.read();
  pin(r.state === "read" && r.tag === "b12549" && r.date === "2026-11-27T10:00:00Z" && asked === 1, "the newest release is asked of GitHub once per page");
  const refused = new LlamaRelease(async () => ({ ok: false, status: 403, json: async () => ({}) }));
  await refused.read();
  pin(refused.state === "failed" && refused.error === "GitHub 403", "a refusal is kept in its words");
  const noTag = new LlamaRelease(async () => ({ ok: true, status: 200, json: async () => ({ tag_name: "" }) }));
  await noTag.read();
  pin(noTag.state === "failed" && noTag.error.includes("llamaPanelLatestNoTag"), "an answer with no tag is not a release");
  const thrown = new LlamaRelease(async () => { throw new Error("offline"); });
  await thrown.read();
  pin(thrown.state === "failed" && thrown.error === "offline", "a fetch that fails is said as it failed");
}

// ── the earlier builds ──
{
  const asked = [];
  const a = new LlamaArchives(async (path) => { asked.push(path); return { ok: true, builds: [{ id: "x" }] }; });
  pin(a.of("h 1").state === "unread", "a machine's list is unread until asked");
  const got = await a.read("h 1");
  pin(got.state === "read" && got.rows.length === 1 && asked[0] === "/api/fleet/llama-builds?hostId=h%201", "the list is read by the machine's id, escaped");
  const refusing = new LlamaArchives(async () => ({ ok: false, error: "scout too old" }));
  pin((await refusing.read("h1")).error === "scout too old", "a refused list keeps the scout's words");
  const broken = new LlamaArchives(async () => { throw new Error("502"); });
  pin((await broken.read("h1")).state === "failed", "a list that did not come is failed, not empty");
}

// ── «Update…» and «Restore» ──
{
  const sent = [], said = [], asks = [], confirms = [];
  let typed = undefined, yes = true, answer = { ok: true }, redrawn = 0;
  const get = async (path, opts) => { sent.push({ path, ...JSON.parse(opts.body) }); return answer; };
  const ask = async (message, opts) => { asks.push({ message, value: opts.value }); return typed === undefined ? opts.value : typed; };
  const confirm = async (message) => { confirms.push(message); return yes; };
  const nodeOf = (id) => (id === "h1" ? node() : null);
  const deps = (release = readRelease) => ({ nodeOf, release, get, ask, confirm, say: (m) => said.push(m), redraw: () => { redrawn++; } });
  const reset = () => { sent.length = 0; said.length = 0; asks.length = 0; confirms.length = 0; typed = undefined; yes = true; answer = { ok: true }; redrawn = 0; };

  await LlamaBuildPanel.update("h1", deps());
  pin(asks[0].value === "b12549" && sent.length === 1 && sent[0].path === "/api/fleet/llama-update" && sent[0].hostId === "h1" && sent[0].tag === "b12549"
      && redrawn === 1, "«Update…» fills in the newest release and sends exactly that tag");
  reset(); typed = "  b12000  ";
  await LlamaBuildPanel.update("h1", deps());
  pin(sent[0].tag === "b12000", "a tag the operator types is sent trimmed");
  reset(); typed = "";
  await LlamaBuildPanel.update("h1", deps());
  pin(sent[0].tag === "" && confirms[0].startsWith("«llamaPanelUpdateConfirmNewest»") && !confirms[0].includes('"tag"')
      && said[0].startsWith("«llamaPanelUpdateStartedNewest»"), "an empty box asks for the newest release, and the question and the toast say so in their own words");
  reset();
  await LlamaBuildPanel.update("h1", deps());
  pin(confirms[0].startsWith("«llamaPanelUpdateConfirm»") && confirms[0].includes("b12549") && said[0].startsWith("«llamaPanelUpdateStarted»"),
    "negative: a tag filled in keeps the words that name it");
  reset();
  await LlamaBuildPanel.update("h1", deps({ state: "failed", error: "GitHub 403" }));
  pin(asks[0].value === "", "a release not known fills in nothing");
  reset(); typed = null;
  await LlamaBuildPanel.update("h1", deps());
  pin(sent.length === 0 && confirms.length === 0, "negative: cancel sends nothing");
  reset(); yes = false;
  await LlamaBuildPanel.update("h1", deps());
  pin(sent.length === 0 && redrawn === 0, "negative: «no» sends nothing");
  reset(); answer = { ok: false, error: "a llama.cpp update is already running" };
  const refused = await LlamaBuildPanel.update("h1", deps());
  pin(refused === false && said[0] === "a llama.cpp update is already running" && redrawn === 0, "a refusal is said in its words");

  reset();
  await LlamaBuildPanel.restore("h1", "20261027T100000Z-1a2b3c4d", "9947 · 1a2b3c4d", deps());
  pin(sent.length === 1 && sent[0].path === "/api/fleet/llama-restore" && sent[0].id === "20261027T100000Z-1a2b3c4d" && confirms[0].includes("9947 · 1a2b3c4d"),
    "«Restore» names the build in its question and sends its id");
  reset(); yes = false;
  await LlamaBuildPanel.restore("h1", "x", "x", deps());
  pin(sent.length === 0, "negative: a restore not confirmed sends nothing");
}

// ── the wiring of the clicks ──
{
  const el = (attrs) => ({ attrs, open: false, getAttribute(n) { return this.attrs[n] ?? null; } });
  const up = el({ "data-llama-update": "h1" }), back = el({ "data-llama-restore": "h1", "data-llama-build": "b", "data-llama-label": "B" }), box = el({ "data-llama-archive": "h1" });
  const root = { querySelectorAll(sel) { return sel === "[data-llama-update]" ? [up] : sel === "[data-llama-restore]" ? [back] : sel === "[data-llama-archive]" ? [box] : []; } };
  let reads = 0, redraws = 0;
  const archives = { of: () => ({ state: reads ? "read" : "unread" }), read: async () => { reads++; } };
  LlamaBuildPanel.bind(root, { nodeOf: () => node(), release: readRelease, archives, redraw: () => { redraws++; }, get: async () => ({ ok: true }),
    ask: async () => null, confirm: async () => false, say: () => {} });
  pin(typeof up.onclick === "function" && typeof back.onclick === "function" && typeof box.ontoggle === "function", "the buttons and the list are wired");
  box.ontoggle(); await new Promise((r) => setTimeout(r, 0));
  pin(reads === 0, "a list toggled shut reads nothing");
  box.open = true; box.ontoggle(); await new Promise((r) => setTimeout(r, 0));
  box.ontoggle(); await new Promise((r) => setTimeout(r, 0));
  pin(reads === 1 && redraws === 1, "the earlier builds are read once, when their list is first opened");
  pin(LlamaBuildPanel.bind(null, {}) === undefined, "negative: no container, nothing bound, nothing thrown");
}

// ── the words ──
{
  const en = (await import("../static/js/i18n/en.js")).default;
  const keys = Object.keys(en).filter((k) => k.startsWith("llamaPanel"));
  const holes = (s) => [...String(s).matchAll(/\{([A-Za-z]+)\}/g)].map((m) => m[1]).sort().join(",");
  const missing = [], wrong = [];
  for (const lang of JSON.parse(process.env.LANGS)) {
    const m = (await import(`../static/js/i18n/${lang}.js`)).default;
    for (const k of keys) {
      if (!m[k]) missing.push(`${lang}.${k}`);
      else if (holes(m[k]) !== holes(en[k])) wrong.push(`${lang}.${k}`);
    }
  }
  assert.deepEqual(missing, []);
  assert.deepEqual(wrong, []);
  pin(keys.length >= 28, `the panel's ${keys.length} strings exist in every language and keep the placeholders the code fills`);
}

for (const why of pass) console.log("  ok  " + why);
console.log(`js llama-build-panel OK: ${pass.length} pins — the version line, the panel's states, the release, the archive, the clicks, the words`);
'''


def wiring():
    """The tab draws and binds the panel; the board's chip reads the line through the one reader; the scout's update script refuses
    instead of building master (the controller's own install-llama.sh left with #428)."""
    tab = (ROOT / "static" / "js" / "machine-engines.js").read_text(encoding="utf-8")
    nodes = (ROOT / "static" / "js" / "topology-nodes.js").read_text(encoding="utf-8")
    panel = (ROOT / "static" / "js" / "llama-build-panel.js").read_text(encoding="utf-8")
    problems = []
    if "LlamaBuildPanel.of(n, this.release, this.archives.of(n.id), { admin: this.admin() }).html()" not in tab:
        problems.append("machine-engines.js must draw the build panel in llama.cpp's part of a machine")
    drawn = tab.find("LlamaBuildPanel.of(n, this.release")
    if "if (pkg) return strip + this.packageHtml(n, pkg);" not in tab[:drawn if drawn >= 0 else len(tab)]:
        problems.append("machine-engines.js must draw no panel of the build of before on a machine llama.cpp's package holds (#229)")
    if "LlamaBuildPanel.bind(root" not in tab:
        problems.append("machine-engines.js must bind the build panel's buttons at each drawing")
    if "return LlamaBuild.of(vstr);" not in nodes:
        problems.append("topology-nodes.js parseLlamaBuildVersion must read the line through LlamaBuild (one reader of the line)")
    routes = set(re.findall(r'["`](/api/[a-z/-]+)', panel))
    if routes != {"/api/fleet/llama-builds", "/api/fleet/llama-update", "/api/fleet/llama-restore"}:
        problems.append(f"the panel asks only the scout's three llama.cpp routes, found {sorted(routes)}")
    script = "rust/crates/scout/scripts/update-llama.sh"
    text = (ROOT / script).read_text(encoding="utf-8")
    if re.search(r"checkout -f master", text) or re.search(r'LLAMA_TAG="master"', text):
        problems.append(f"{script} falls back to master again: a tag that is not there, or a release not read, must be refused")
    if "nothing was built" not in text:
        problems.append(f"{script} must refuse in words when the tag is not there or the newest release is not known")
    return problems


def main():
    problems = wiring()
    if problems:
        print("js llama-build-panel FAILED (wiring):")
        for line in problems:
            print("  - " + line)
        raise SystemExit(1)
    print("  ok  the tab draws and binds the panel, the chip reads the line through LlamaBuild, the scout's script refuses instead of "
          "building master")
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_llama_build_panel.tmp.mjs"
    probe.write_text(PROBE)
    try:
        harness = ROOT / "scripts" / "_js_harness.mjs"
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,utils,dialogs", "LANGS": json.dumps(LANGS),
                                     "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=60)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
