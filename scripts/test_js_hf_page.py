#!/usr/bin/env python3
"""Snapshot of static/js/hf-page.js — the /hf page: what reaches the server and
the screen when the operator clicks.

The page is built on a document of its own (a small fake: elements with
listeners, parents, `closest` over the selectors the page uses) and a fetch
that records every request and answers from a table, can fail or can wait.
The tour module is a stub that records what the page asks of it.

Pinned by value. The dialog: its markup, Cancel, a click outside and Escape
answer no, OK answers yes, focus on OK, the key listener leaves with it.
Start: the words in the page language, one request each for the token, the
favorites, the jobs, the disk, the frontier, the version and the user; the
page marked ready (with how many start-up loads got nothing), the loader
hidden, the search box focused, the tour buttons. An address with ?q= searches
and an exact "author/repo" opens its repository with one request per kind. An
address with ?repo=&pick= (the quant step's «download», issue #268) opens the
repository and ticks the named quant's files — no download starts; `file` names
the one of them that was asked for, where a repository has two models of one
quant, and a folded group that holds a ticked row is open (issue #772).

The search: nothing for blank words, "Searching…" with the button off, the
results sorted, the server's refusal or a network error shown in the list.
The bar: files counted first, then benchmarks, then gone; a newer search takes
the counting over. The filters by clicks: size and capability chips (pressed
state, a click beside a chip does nothing), the name mask, the order and its
direction, the tabs. The list row: active, favorite, name, format, capability
icons, downloads, likes, size, age, files on disk, the score. The star saves
the favorites and does not select; a save that failed or was refused is a toast and puts the star back. The pointer held
over the list holds its redraw until release. A container is rewritten only
when its markup changed, and the focused control gets its focus back.

The repository: files, on-disk check, tree and benchmarks on selection; a
failure shown, a failed tree asked again; Enter and Space select a row, not a
control in it. Its controls: benchmarks panel and refresh, low groups, tree
and other cards, star, frontier, checkpoint only with one, another repository.
A checkbox picks the files it names, a weight of a format the caravan does not
read among them (issue #483). Verify polls progress by bytes and ends
with the result or a toast. Delete reads the disk again, asks one question for
every copy of the files it was pressed for, and sends one request to the door
/models deletes by (issue #762, model-deletion.js, pinned in
test_js_model_deletion.py): what is pinned here is what the page gives it, its
copies and its window. "Fetch new" asks the staged question
(size from the repository's facts), posts the staged download under the watcher
report's key (issue #266) and puts the job into the dock by the ID of the answer; the page
holds the button busy meanwhile, whatever draws it (issue #787). The token: popover, change after a
question, save trimmed, Escape and Enter in the field, closing from outside
but not from inside or the dialog, clear after a question. The disk badge by
free space, hidden when unknown. The header: version, user chip and menu,
logout, the language menu of twenty with the current one chosen. The frontier
panel: opens, stays for clicks inside, closes outside, on Escape and by its
button, refreshes forced. The dock: every control reaches the downloads. The
tour: seven steps, the first centred with the languages; a language chosen
there is stored and relabels the tour button.

The owner's comment on a model (hf-comments.js, pinned in test_js_hf_comments.py): one
reading of /api/model-notes feeds the marks and the comments; the box in the repository's
head and in a download's row, for the model the repository downloads into; a box typed in
and let go in either place saves the one comment, and both places show it; no box after a
reading that failed, which says why, and a repository opened then asks again; the notes
are read again when the page comes back into view, and a later reading that fails keeps
what was read. A box being typed in is not rewritten: paint() hands its container to
hf-paint.js (pinned over a real tree in test_js_hf_paint.py; here a stand-in records the
call), and waits when it answers that the box has no place in the new markup.

The engine IDs a model is marked for (issue #720, model-fits.js, pinned in test_js_model_fits.py):
read with the notes (/api/engine-ids, /api/model-fits), drawn with the registry rows the notes
carry, and with the engines' catalogue (/api/engine-catalog) for an engine the registry has no row of
(#760), which the page neither waits for nor speaks of when it does not come; a repository's row
shows its model's chips; the head shows them with their × and
«+ Engine ID», whose picker sets a mark (POST /api/model-fits), the answer is written into what
was read, a refusal is said in the page's own toast and changes nothing; a viewer sees the
chips and has nothing to press. The marks of #23 by engine name are no longer drawn.

Run: python3 scripts/test_js_hf_page.py
"""
import json
import re
import sys
from pathlib import Path
from urllib.parse import quote

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
// The bar's page icons as static/hf.html holds them (scripts/gen_header.py): each its id, the keys of its hover and of its label, and the
// label's words before the page words it (issue #106).
const BAR = __HF_BAR__;
// Every other word of the bar with a key of its own: the way back, the caravan's name, the way out of the account.
const BAR_WORDS = __HF_BAR_WORDS__;
import { pathToFileURL } from "node:url";
const NOW = Date.parse("2026-09-16T12:00:00Z"); Date.now = () => NOW;
// hf-paint.js draws a container around a comment box being typed in, over a real tree (test_js_hf_paint.py). This document has no
// tree, so what is pinned here is the page's call of it: a stand-in that records the call and answers as the pin tells it.
let paintCalls = [], paintAnswer = true;
globalThis.__stubValues = { ...(globalThis.__stubValues || {}), "hf-paint.HfPaint": { KEEP: "data-hf-keep", kept: (n) => !!(n && n.hfKeep),
  around: (...a) => { paintCalls.push(a); return paintAnswer; } } };
const P = await import(pathToFileURL(process.env.JS_ROOT + "/hf-page.js").href);
const { HfDialog } = await import(pathToFileURL(process.env.JS_ROOT + "/hf-dialog.js").href);
const GB = 2 ** 30;
const G = "bartowski/gemma-4-12B-it-GGUF", Q = "unsloth/Qwen3.6-35B-A3B-GGUF", M = "mlx-community/Llama-4-Scout-17B-16E-4bit";
const enc = encodeURIComponent;
const SEARCH = (q, limit = "20") => `/api/hf/search?q=${enc(q)}&limit=${enc(limit)}`;
const FILES_URL = (id) => `/api/hf/files?repo=${enc(id)}`, LOCAL_URL = (id) => `/api/hf/local-check?repo=${enc(id)}`;
const TREE_URL = (id) => `/api/hf/model-tree?repo=${enc(id)}`, BENCH_URL = (id) => `/api/hf/benchmarks?repo=${enc(id)}`;
const FRONTIER = () => [{ org: "Anthropic", name: "Claude Fable 5", aa: 64.9 }, { org: "OpenAI", name: "GPT-5.4", aa: 56.8 }, { org: "Google", name: "Gemini 2.5 Flash", aa: 20.6 }, { org: "Meta", name: "Llama 4 Scout", aa: 13.5 }];
const REPOS = () => [
  { id: G, downloads: 61351, likes: 17, createdAt: "2026-08-10T00:00:00.000Z", pipelineTag: "image-text-to-text", tags: ["gguf"] },
  { id: Q, downloads: 250000, likes: 420, createdAt: "2026-05-01T00:00:00.000Z", tags: ["gguf"] },
  { id: M, downloads: 900, likes: 3, createdAt: "2025-01-10T00:00:00.000Z", tags: ["mlx"] },
];
const NOTES = (comments = {}, ratings = {}) => ({ ok: true, notes: {}, params: {}, comments, ratings, limits: { note: 1000, params: 4000, comment: 1000 }, limit: 1000, root: "(root)" });
// The engine IDs and the marks of issue #720 the pins of the marks read: the model G downloads into is marked for E1 (seen working) and E2
// (said), listed in the other order, and for E6, an ID of no engine, which no page shows; E3 has no mark. The registry rows the engines are
// named by come with the notes.
const GM = "gemma-4-12B-it-GGUF";
const FIT_READS = () => ({ "/api/engine-ids": { ok: true, engineIds: [{ number: "E1", engine: "llama-server", name: "" }, { number: "E2", engine: "vllm", name: "" },
    { number: "E3", engine: "llama-server", name: "probe" }, { number: "E6", engine: "", name: "" }] },
  "/api/model-fits": { ok: true, fits: { [GM]: { E2: { source: "manual", at: null }, E1: { source: "auto", at: 1766102400 }, E6: { source: "manual", at: null } } } } });
const RUNNERS = () => [{ id: "llama-server", icon: "🦙", labelKey: "runnerLlama" }, { id: "vllm", icon: "⚡", labelKey: "runnerVllm" }];
// The marks a list row draws ("number source"), and the box of the repository's head up to its first </div>: its chips, their ×, «+ Engine
// ID» and the picker's rows when it is open ([number, pressed, hidden]; rows hold no divs) — null with no box.
const rowFits = (html) => [...html.matchAll(/data-t="model-fit" data-t-id="[^"]*:([^":]+)" data-t-state="([a-z]+)"/g)].map((m) => `${m[1]} ${m[2]}`);
const headFits = (html) => { const at = html.indexOf(`data-t="hf-fits" data-t-id="${GM}"`); if (at < 0) return null; const f = html.slice(at, html.indexOf("</div>", at));
  const ids = (hook) => [...f.matchAll(new RegExp(`data-t="${hook}" data-t-id="[^"]*:([^"]+)"`, "g"))].map((m) => m[1]);
  return { chips: ids("model-fit"), off: ids("model-fit-off"), add: (f.match(/data-t="model-fit-add"/g) || []).length,
           picks: [...f.matchAll(/data-t="model-fit-pick" data-t-id="[^"]*:([^"]+)" aria-pressed="(true|false)" title="[^"]*"( hidden)?>/g)].map((x) => [x[1], x[2] === "true", !!x[3]]) }; };
// The comment box of a place, its state and its words, as the page drew them.
const boxState = (h, hook, id) => (h.match(new RegExp(`data-t="${hook}" data-t-id="${id}" data-t-state="(\\w+)"`)) || [])[1] ?? null;
const boxWords = (h, hook, id) => (h.match(new RegExp(`data-t="${hook}" data-t-id="${id}" rows="1"[^>]*>([^<]*)</textarea>`)) || [])[1] ?? null;
const FILE = (quant, size, name, kind = "model") => ({ kind, quant, size, name, path: name, date: "2026-08-10T00:00:00Z" });
const FILES = () => ({ ok: true, lastModified: "2026-08-10T00:00:00Z", safetensors: null, otherFiles: [],
  files: [FILE("Q4_K_M", 7 * GB, "g-Q4_K_M.gguf"), FILE("Q8_0", 12 * GB, "g-Q8_0.gguf"), FILE("IQ2_M", 4 * GB, "g-IQ2_M.gguf"), FILE("", 175115712, "mmproj-g-bf16.gguf", "mmproj")] });

// ── a document of the page's own ────────────────────────────────────────────
let doc, page, replies, throws, gates, asked, answers, timers, intervals, tourCalls, plHidden, reloads;
const camel = (s) => s.replace(/-([a-z])/g, (_, c) => c.toUpperCase());
const matches = (node, sel) => {
  const attr = sel.match(/^\[data-([\w-]+)(?:=['"]([^'"]*)['"])?\]$/);
  if (attr) { const key = camel(attr[1]); return Object.prototype.hasOwnProperty.call(node.dataset || {}, key) && (attr[2] === undefined || node.dataset[key] === attr[2]); }
  if (sel.startsWith("#")) return node.id === sel.slice(1);
  if (sel.startsWith(".")) return String(node.className || "").split(/\s+/).includes(sel.slice(1));
  if (sel === "dialog") return node.tagName === "DIALOG"; // question-keys.js asks which window a key went down in (#787)
  throw new Error(`selector the fake document does not know: ${sel}`);
};
const classes = () => { const s = new Set(); return { add: (...c) => c.forEach((x) => s.add(x)), remove: (...c) => c.forEach((x) => s.delete(x)), contains: (c) => s.has(c),
  toggle: (c, on) => { const want = on === undefined ? !s.has(c) : !!on; if (want) s.add(c); else s.delete(c); return want; } }; };
const mkEl = (id = "") => ({ id, className: "", dataset: {}, style: {}, attrs: {}, listeners: {}, kids: {}, appended: [], parent: null, writes: 0, focused: 0, removed: false,
  _html: "", textContent: "", hidden: false, disabled: false, checked: false, value: "", placeholder: "", title: "", classList: classes(),
  get innerHTML() { return this._html; }, set innerHTML(v) { this._html = String(v); this.writes += 1; },
  setAttribute(k, v) { this.attrs[k] = String(v); },
  addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); }, removeEventListener(t, fn) { this.listeners[t] = (this.listeners[t] || []).filter((f) => f !== fn); },
  focus() { this.focused += 1; doc.activeElement = this; },
  contains(n) { for (let x = n; x; x = x.parent) if (x === this) return true; return false; },
  // What the markup would hold: one element per selector, the same one each time.
  querySelector(sel) { const kid = (this.kids[sel] ||= mkEl()); kid.parent = this; return kid; },
  closest(sel) { for (let x = this; x; x = x.parent) if (matches(x, sel)) return x; return null; },
  appendChild(child) { child.parent = this; this.appended.push(child); if (child.id) doc.els[child.id] ||= child; return child; },
  // What goes away has the keyboard no more, as in a browser.
  remove() { this.removed = true; if (this.contains(doc.activeElement)) doc.activeElement = doc.body; } });
const node = (parent, data = {}) => { const n = mkEl(); n.parent = parent; n.dataset = { ...data }; return n; };
const IDS = ["hfSearchForm", "hfSearchInput", "hfLimitSelect", "hfSearchBtn", "hfFilters", "hfSizeChips", "hfCapChips", "hfMaskInput", "hfSortSelect", "hfSortDir", "hfLoad", "hfLoadText", "hfLoadFill",
  "hfToken", "hfTokenBtn", "hfTokenStatus", "hfTokenPop", "hfTokenText", "hfTokenInput", "hfTokenSaveBtn", "hfTokenEditBtn", "hfTokenClearBtn", "hfSiteLink", "hfTabs", "hfTabResults", "hfTabFavs",
  "hfListHead", "hfList", "hfRepo", "hfDock", "hfFrontier", "hfDiskCard", "headerPages", "headerModelsLink", "headerRoutingLink", "headerMachinesBtn", "projectGitBranch", "userChip", "userMenu", "userChipBtn", "userChipName", "userMenuLogout",
  "langSelect", "langTrigger", "langMenu", "langTriggerEmoji", "langTriggerCode", "obBtnLabel"];
// Parents and the hidden attribute as static/hf.html has them.
const PARENTS = { hfTokenBtn: "hfToken", hfTokenPop: "hfToken", hfTokenStatus: "hfTokenBtn", hfTokenText: "hfTokenPop", hfTokenInput: "hfTokenPop", hfTokenSaveBtn: "hfTokenPop",
  hfTokenEditBtn: "hfTokenPop", hfTokenClearBtn: "hfTokenPop", hfSearchInput: "hfSearchForm", hfLimitSelect: "hfSearchForm", hfSearchBtn: "hfSearchForm", hfTabResults: "hfTabs", hfTabFavs: "hfTabs",
  userChipBtn: "userChip", userMenu: "userChip", userChipName: "userChipBtn", userMenuLogout: "userMenu", langTrigger: "langSelect", langMenu: "langSelect", langTriggerEmoji: "langTrigger", langTriggerCode: "langTrigger" };
const HIDDEN = ["hfCapChips", "hfLoad", "hfTokenPop", "hfTokenInput", "hfTokenSaveBtn", "hfTokenClearBtn", "hfDock", "hfFrontier", "hfDiskCard", "userChip", "userMenu", "langMenu"];
const settle = async () => { for (let i = 0; i < 30; i++) await new Promise((r) => setImmediate(r)); };
// An event the way the browser runs it: the document's capture listeners, then
// the target and its parents (until one stops it), then the document.
const fire = async (target, type, extra = {}) => {
  const ev = { type, target, stopped: false, prevented: false, stopPropagation() { this.stopped = true; }, preventDefault() { this.prevented = true; }, ...extra };
  for (const fn of [...(doc.listeners[`${type}:capture`] || [])]) fn(ev);
  for (let x = target; x && !ev.stopped; x = x.parent) for (const fn of [...(x.listeners[type] || [])]) fn(ev);
  if (!ev.stopped) for (const fn of [...(doc.listeners[type] || [])]) fn(ev);
  await settle();
  return ev;
};
globalThis.fetch = async (path, opts = {}) => {
  const p = String(path);
  globalThis.__fetchCalls.push({ path: p, method: opts.method || "GET", body: opts.body === undefined ? null : opts.body });
  if (gates.has(p)) await gates.get(p);
  if (Object.prototype.hasOwnProperty.call(throws, p)) throw new TypeError(throws[p]);
  const stored = Object.prototype.hasOwnProperty.call(replies, p) ? replies[p] : { ok: true };
  const reply = typeof stored === "function" ? stored() : stored, status = reply.__status || 200;
  return { ok: status < 400, status, statusText: "", text: async () => JSON.stringify(reply), json: async () => JSON.parse(JSON.stringify(reply)) };
};
// A request that waits until the pin lets it through.
const gate = (path) => { let open; gates.set(path, new Promise((r) => { open = r; })); return () => { gates.delete(path); open(); }; };
const calls = () => globalThis.__fetchCalls.map((c) => [c.method, c.path, c.body === null ? null : JSON.parse(c.body)]);
const results = (html) => [...html.matchAll(/data-t="hf-result" data-t-id="([^"]+)"/g)].map((m) => m[1]);
const pressed = (html, id) => (html.match(new RegExp(`data-t-id="${id}" aria-pressed="(true|false)"`)) || [])[1];
// The bins of the repository's rows as the markup draws them, in their order: "busy" is off and with the mark of work, "free" neither.
const bins = (html) => [...html.matchAll(/<button type="button" class="([^"]*)" data-act="delete"[^>]*?(disabled)?>/g)].map(([, cls, off]) => (cls.includes("btn-busy") && off ? "busy" : cls.includes("btn-busy") || off ? "half" : "free"));
// The «fetch new» buttons of the repository's rows as the markup draws them: the first path of each → its word, with «(off)» for a shut one.
const fetchButtons = () => Object.fromEntries([...page.el.repo.innerHTML.matchAll(/<button[^>]*data-act="fetch-new"[^>]*data-t-id="([^"]*)"[^>]*?( disabled)?>([^<]*)<\/button>/g)].map((m) => [m[1], m[3] + (m[2] ? " (off)" : "")]));
const runTimers = async () => { const due = timers.splice(0); for (const t of due) await t.fn(); await settle(); };
globalThis.setInterval = (fn, ms) => { intervals.push([ms, fn]); return intervals.length; };
const DEFAULTS = () => ({ "/api/hf/token": { ok: true, set: false }, "/api/hf/favorites": { ok: true, favorites: [] }, "/api/hf/download/jobs": { ok: true, jobs: [] },
  "/api/model-stores": { stores: [{ id: "local", builtin: true, path: "/models", state: "ok", free: 120 * 1073741824, total: 1800 * 1073741824 }] }, "/api/hf/reference-models": { ok: true, source: "default", models: FRONTIER() },
  "/health": { ok: true }, "/api/auth/me": { enabled: false },
  "/api/model-notes": NOTES() });
// A question that found no answer is asked again on the clock (who-looks.js), long after its pin is over: a timer of a pin before does nothing.
let pinNow = 0; const realTimeout = globalThis.setTimeout;
globalThis.setTimeout = (fn, ms, ...given) => { const pin = pinNow; return realTimeout(() => { if (pin === pinNow) fn(...given); }, ms); };
const boot = async (over = {}, search = "") => { Object.assign(replies, DEFAULTS(), over); page.location = { search }; page.start(); await settle();
  const made = calls(); globalThis.__fetchCalls.length = 0; return made; };
const reset = () => { pinNow += 1; localStorage.clear(); globalThis.__fetchCalls.length = 0; replies = {}; paintCalls = []; paintAnswer = true; throws = {}; gates = new Map(); asked = []; answers = []; timers = []; intervals = []; tourCalls = []; plHidden = 0; reloads = 0;
  globalThis.__plHide = () => { plHidden += 1; };
  globalThis.location = { pathname: "/hf", search: "", reload: () => { reloads += 1; } };
  globalThis.document.body = { dataset: {}, attrs: {}, setAttribute(k, v) { this.attrs[k] = String(v); } };
  globalThis.__stubReturns = { "onboarding.initTourButtons": (opts) => { tourCalls.push(["init", opts]); }, "onboarding.autoStartOnce": (key, ready, fn) => { tourCalls.push(["auto", key, ready, fn]); },
    "onboarding.createTour": (config) => { tourCalls.push(["create", config]); return { start: () => tourCalls.push(["start"]) }; } };
  doc = { els: {}, listeners: {}, activeElement: null, body: null, documentElement: { lang: "", dir: "", dataset: {} }, getElementById(id) { return this.els[id] || null; },
    addEventListener(t, fn, capture) { (this.listeners[capture ? `${t}:capture` : t] ||= []).push(fn); },
    removeEventListener(t, fn, capture) { const k = capture ? `${t}:capture` : t; this.listeners[k] = (this.listeners[k] || []).filter((f) => f !== fn); },
    createElement(tag) { const e = mkEl(); e.tag = tag; return e; } };
  doc.body = mkEl("body");
  for (const id of IDS) doc.els[id] = mkEl(id);
  for (const [id, parent] of Object.entries(PARENTS)) doc.els[id].parent = doc.els[parent];
  for (const id of HIDDEN) doc.els[id].hidden = true;
  const icons = BAR.map(({ id, hover, label, words }) => { const icon = (doc.els[id] ||= mkEl(id)); icon.className = "topbar-page"; icon.parent = doc.els.headerPages;
    if (hover !== null) icon.dataset.titleI18n = hover;
    const tag = icon.querySelector(".topbar-page-label"); if (label) tag.dataset.i18n = label; tag.textContent = words; return icon; });
  doc.els.headerPages.querySelectorAll = (sel) => (sel === ".topbar-page" ? icons : []);
  const words = BAR_WORDS.map(({ key, said }) => { const el = (doc.els[`word:${key}`] = mkEl()); el.dataset.i18n = key; el.textContent = said; return el; });
  const keyed = [...icons.map((icon) => icon.kids[".topbar-page-label"]).filter((tag) => tag.dataset.i18n), ...words];
  doc.querySelectorAll = (sel) => { if (sel === ".hf-confirm-overlay") return doc.body.appended.filter((el) => el.className === "hf-confirm-overlay" && !el.removed);
    if (sel !== ".topbar [data-i18n]:not(#obBtnLabel)") throw new Error(`selector the fake document does not know: ${sel}`); return keyed; };
  page = new P.HfPage(doc, { storage: localStorage, later: (fn, ms) => timers.push({ fn, ms }), now: () => 1000, location: { search: "" } });
  page.bench.wait = async () => {};
  page.dialog = { confirm: async (...a) => { asked.push(a); return answers.length ? answers.shift() : false; } }; };
"""

G = "bartowski/gemma-4-12B-it-GGUF"
Q = "unsloth/Qwen3.6-35B-A3B-GGUF"
M = "mlx-community/Llama-4-Scout-17B-16E-4bit"


def enc(s):
    return quote(s, safe="")


def J(value):
    return json.dumps(value, ensure_ascii=False)


FILES_G, LOCAL_G, TREE_G, BENCH_G = (f"/api/hf/files?repo={enc(G)}", f"/api/hf/local-check?repo={enc(G)}",
                                     f"/api/hf/model-tree?repo={enc(G)}", f"/api/hf/benchmarks?repo={enc(G)}")
DIALOG = ('<div class="hf-confirm-box" role="dialog" aria-modal="true"><div class="hf-confirm-title" dir="auto">Delete &lt;b&gt;?</div>'
          '<div class="hf-confirm-body">a\nb</div><div class="hf-confirm-actions"><button type="button" class="hf-confirm-cancel" data-t="hf-confirm-cancel">Cancel</button>'
          '<button type="button" class="hf-confirm-ok danger" data-t="hf-confirm-ok">Delete</button></div></div>')
NOTICE = ('<div class="hf-confirm-box" role="dialog" aria-modal="true"><div class="hf-confirm-title" dir="auto">Read</div>'
          '<div class="hf-confirm-lines"><p>one &lt;i&gt;</p><p>two</p></div><div class="hf-confirm-actions">'
          '<button type="button" class="hf-confirm-ok primary" data-t="hf-confirm-ok">OK</button></div></div>')
# What the question of a deletion says (issue #762, model-deletion.js), and the copies the pin's disk holds of the two names.
ASKED, NAMED = "Delete 3 model files from the disk? This cannot be undone. (25.0\u00a0GB)", "Assemblies that need these files will be deleted too:"
CHANGED = "The list has changed since this page read it, and nothing was deleted."
# What the page reads right before the question of a deletion: what of the repository lies on the disk, and which downloads run.
READ = [["GET", LOCAL_G, None], ["GET", "/api/hf/download/jobs", None]]
LANDING = "A download is writing into this folder: wait for it to end or cancel it"
UNANSWERED = ("The caravan takes longer to delete a large folder than the connection waits. The deletion may have ended or may still be going: this page cannot see which. "
              "Wait a minute and close this window: the page then reads the list again.")
COPIES = ["g/x/Q8_0/g-Q8_0.gguf", "g/y/Q8_0/g-Q8_0.gguf", "g/x/Q8_0/mmproj-g-bf16.gguf"]
CHECKED = [*READ, ["POST", "/api/pools/replacements", {"cellIds": ["c1"], "files": COPIES}]]
HEAD = ('<span class="hfp-listhead-count"><span>0 of 0</span></span><span class="hfp-legend" title="Claude Fable 5 64.9\nGPT-5.4 56.8\nGemini 2.5 Flash 20.6\nLlama 4 Scout 13.5">'
        'AA ticks: Claude Fable 5 · GPT-5.4 · Gemini 2.5 Flash · Llama 4 Scout</span><button type="button" class="hfp-link" data-act="frontier" data-t="hf-frontier-open">all 4 ⟦forward⟧</button>')
SORT = ('<option value="downloads">Downloads</option><option value="likes">Likes</option><option value="params">Size</option>'
        '<option value="date">Date</option><option value="aa">AA Score</option><option value="olb">Open LLM</option>')
TOKEN_OFF = ["⟦missing⟧ not set", "not set — gated models unavailable"]
# The disk card as /models draws it (issue #25): one rule, StoreCard, pinned by value.
CARD_OK = '<div class="mdl-card" data-t="models-place-card" data-t-id="local"><div class="mdl-card-h"><span aria-hidden="true">⟦home⟧</span><span class="nm">This controller&#39;s disk</span></div><div class="mdl-free"><b>120\u00a0GB</b><span>free of 1.8\u00a0TB</span></div><span class="mdl-store-bar" aria-hidden="true"><i style="width:93%"></i></span><div class="mdl-full">93% full</div></div>'
CARD_LOW = '<div class="mdl-card" data-t="models-place-card" data-t-id="local"><div class="mdl-card-h"><span aria-hidden="true">⟦home⟧</span><span class="nm">This controller&#39;s disk</span><span class="mdl-store-state warn">low on space</span></div><div class="mdl-free"><b>49.0\u00a0GB</b><span>free of 1.8\u00a0TB</span></div><span class="mdl-store-bar low" aria-hidden="true"><i style="width:97%"></i></span><div class="mdl-full">97% full</div></div>'
CARD_MISSING = '<div class="mdl-card" data-t="models-place-card" data-t-id="local"><div class="mdl-card-h"><span aria-hidden="true">⟦home⟧</span><span class="nm">This controller&#39;s disk</span><span class="mdl-store-state bad">folder not found</span></div></div>'

PINS = [
    ("dialog_answers_no_unless_ok", "",
     r"""await (async () => { const D = new HfDialog(doc); const last = () => doc.body.appended[doc.body.appended.length - 1];
        const answer = (p) => Promise.race([p, new Promise((r) => setImmediate(() => r("pending")))]);
        const heard = () => doc.listeners["keydown:capture"] || [], always = heard().length, keyCount = () => heard().length - always;
        const hands = (o) => [o.kids[".hf-confirm-cancel"].focused, o.kids[".hf-confirm-ok"].focused];
        const p1 = D.confirm("Delete <b>?", "a\nb", "Delete", true); const o1 = last();
        const first = [o1.className, o1.attrs["data-t"], o1.innerHTML, hands(o1), keyCount()];
        o1.kids[".hf-confirm-cancel"].listeners.click[0](); const cancel = [await answer(p1), o1.removed, keyCount()];
        const p2 = D.confirm("Go?", "", "Go", false); const o2 = last();
        const plain = [o2.innerHTML.includes("hf-confirm-body"), o2.innerHTML.includes('<button type="button" class="hf-confirm-ok primary" data-t="hf-confirm-ok">Go</button>'), hands(o2)];
        o2.kids[".hf-confirm-ok"].listeners.click[0](); const ok = await answer(p2);
        const p3 = D.confirm("Sure?"); const o3 = last(); const defaults = o3.innerHTML.includes('<button type="button" class="hf-confirm-ok danger" data-t="hf-confirm-ok">Delete</button>');
        o3.listeners.click[0]({ target: o3.kids[".hf-confirm-ok"] }); const insideStays = o3.removed; o3.listeners.click[0]({ target: o3 }); const outside = [await answer(p3), o3.removed];
        const p4 = D.confirm("Esc?"); const o4 = last(); const onKey = heard().at(-1);
        const enter = { key: "Enter", stopped: false, stopPropagation() { this.stopped = true; } }; onKey(enter); const enterStays = [o4.removed, enter.stopped];
        const esc = { key: "Escape", stopped: false, stopPropagation() { this.stopped = true; } }; onKey(esc);
        return [first, cancel, plain, ok, defaults, insideStays, outside, enterStays, [await answer(p4), esc.stopped, o4.removed, keyCount()]]; })()""",
     J([["hf-confirm-overlay", "hf-confirm", DIALOG, [1, 0], 1], [False, True, 0], [False, True, [0, 1]], True, True, False, [False, True], [False, False], [False, True, True, 0]]),
     "окно вопроса: разметка с экранированием; «Отмена», клик мимо окна и Esc — «нет», OK — «да», клик внутри и другие клавиши не закрывают; слушатель клавиш уходит с окном; "
     "по умолчанию — «Удалить», опасное; клавиатура в опасном окне стоит на «Отмене» (#762), в обычном — на OK"),

    ("dialog_says_sentences_and_a_notice_has_nothing_to_cancel", "",
     r"""(() => { const D = new HfDialog(doc), made = [], create = doc.createElement.bind(doc);
        // A real overlay holds no «Cancel» its markup does not name.
        doc.createElement = (tag) => { const el = create(tag), find = el.querySelector.bind(el); el.querySelector = (sel) => (el.innerHTML.includes(sel.slice(1)) ? find(sel) : null); made.push(el); return el; };
        D.confirm("Read", "", "OK", false, { lines: ["one <i>", "two"], notice: true }); return [made[0].innerHTML, made[0].kids[".hf-confirm-ok"].focused]; })()""",
     J([NOTICE, 1]),
     "окно с предложениями: каждое — свой абзац, с экранированием; сообщение — без «Отмены», клавиатура на OK"),

    ("start_says_the_page_language", "",
     r"""await (async () => { localStorage.setItem("llamacppAdminLang", "ar"); localStorage.setItem("llamacppAdminTheme", "llm"); await boot(); const ar = [doc.documentElement.lang, doc.documentElement.dir, doc.documentElement.dataset.theme];
        reset(); localStorage.setItem("llamacppAdminLang", "de"); await boot(); const de = [doc.documentElement.lang, doc.documentElement.dir];
        reset(); await boot(); return [...ar, ...de, doc.documentElement.lang, doc.documentElement.dir]; })()""",
     J(["ar", "", "llm", "de", "", "en", ""]),
     "/hf говорит свой язык (lang): арабский, немецкий, английский по умолчанию; negative: направления не пишет ни один — язык только перевод, "
     "раскладка слева направо у всех (владелец, 2026-11-07: зеркальный арабский читался сломанным интерфейсом)"),

    ("start_wires_the_page", "",
     r"""await (async () => { const made = await boot({ "/api/hf/token": { ok: true, set: true, masked: "hf_…Zx9q" }, "/api/hf/favorites": { ok: true, favorites: [{ id: G, downloads: 61351, likes: 17 }] } });
        const e = page.el; const b = globalThis.document.body;
        return { paths: made.map(([m, p]) => `${m} ${p}`).sort(),
          text: [e.searchInput.placeholder, e.searchInput.attrs["aria-label"], e.limit.title, e.limit.attrs["aria-label"], e.searchBtn.textContent, e.sizeChips.attrs["aria-label"], e.capChips.attrs["aria-label"],
                 e.mask.placeholder, e.mask.attrs["aria-label"], e.sort.attrs["aria-label"], e.tokenInput.attrs["aria-label"], e.tokenSave.textContent, e.tokenEdit.textContent, e.tokenClear.textContent,
                 e.pages.attrs["aria-label"]],
          bar: e.pages.querySelectorAll(".topbar-page").map((icon) => [icon.id, icon.title, icon.attrs["aria-label"] === icon.title, icon.kids[".topbar-page-label"].textContent]),
          sort: e.sort.innerHTML,
          ready: [b.dataset.tState, "tStateDetail" in b.dataset, b.attrs["aria-busy"], plHidden, e.searchInput.focused, intervals.map((i) => i[0])],
          tour: [tourCalls.map((c) => c[0]), tourCalls[0][1].title(), tourCalls[1][1], tourCalls[1][2](), doc.els.obBtnLabel.textContent],
          token: [(e.tokenStatus.innerHTML || e.tokenStatus.textContent), e.tokenStatus.classList.contains("is-set"), e.tokenText.textContent, e.tokenPop.hidden, e.tokenEdit.hidden, e.tokenClear.hidden, e.tokenInput.hidden, e.tokenSave.hidden],
          tabs: [e.tabResults.innerHTML, e.tabResults.classList.contains("is-on"), e.tabResults.attrs["aria-selected"], e.tabFavs.innerHTML, e.tabFavs.classList.contains("is-on"), e.tabFavs.attrs["aria-selected"]],
          list: e.list.innerHTML, head: e.listHead.innerHTML,
          chips: [(e.sizeChips.innerHTML.match(/data-t="hf-size-filter"/g) || []).length, e.sizeChips.innerHTML.split("</button>")[0], e.capChips.hidden],
          disk: [e.diskCard.hidden, e.diskCard.innerHTML],
          dock: [e.dock.hidden, e.dock.innerHTML], frontier: [e.frontier.hidden, e.frontier.innerHTML] }; })()""",
     J({"paths": sorted(["GET /api/auth/me", f"GET {BENCH_G}", "GET /api/hf/download/jobs", "GET /api/hf/favorites", f"GET {FILES_G}", f"GET {LOCAL_G}",
                         "GET /api/hf/reference-models", "GET /api/hf/token", "GET /api/model-notes", "GET /api/model-stores", "GET /health",
                         "GET /api/engine-ids", "GET /api/model-fits", "GET /api/engine-catalog"]),
        "text": ["author or model", "Search Hugging Face", "Number of results", "Number of results", "Search", "Model size", "Capabilities", "name contains…",
                 "Filter by file name", "Sort order", "Hugging Face access token", "Save", "Change", "Clear", "Pages"],
        "bar": [["headerMachinesBtn", "Machines — The machines connected to the caravan", True, "Machines"],
                ["headerHardwareLink", "Hardware map — What this machine is made of and how fast its parts are linked", True, "Hardware map"],
                ["headerHardwareBtn", "Hardware map — Pick a machine: what it is made of and how fast its parts are linked", True, "Hardware map"],
                ["headerModelsLink", "Models — Everything the controller can serve — sizes, which assemblies use what, and cleanup of the rest.", True, "Models"],
                ["headerHfLink", "HuggingFace model browser", True, "Hugging Face"],
                ["headerQuantsLink", "Quants & formats — What quant names mean, and the formats around a model", True, "Quants & formats"],
                ["headerEnginesLink", "Engines — Engine IDs, versions on the machines and notes", True, "Engines"],
                ["headerParamsLink", "Engine launch parameters", True, "Engine launch parameters"],
                ["headerRoutingLink", "Routing — Where requests go: clients, pools and models", True, "Routing"],
                ["headerBenchmarksLink", "Benchmarks — Benchmarks of the caravan's models", True, "Benchmarks"],
                ["headerTokensLink", "Token counters — What the caravan generated, by period and over all time", True, "Token counters"]],
        "sort": SORT,
        "ready": ["ready", False, "false", 1, 1, [60000]],
        "tour": [["init", "auto"], "How to use this page", "hf", True, "Tour"],
        "token": ["⟦active⟧ set", True, "Set: hf_…Zx9q", True, False, False, True, True],
        "tabs": ["Results <em>0</em>", True, "true", "⟦favorite⟧ Favorites <em>1</em>", False, "false"],
        "list": '<div class="hfp-empty">Search to browse repositories</div>', "head": HEAD,
        "chips": [7, '<button type="button" class="hfp-chip is-on is-zero" data-size="all" data-t="hf-size-filter" data-t-id="all" aria-pressed="true">All <em>0</em>', True],
        "disk": [False, CARD_OK],
        "dock": [True, ""], "frontier": [True, ""]}),
     "старт: слова страницы; у каждого из одиннадцати значков шапки — подсказка: подпись, потом зачем страница, как на доске (issue #106: у пяти её не было; "
     "issue #117: карта железа — ссылкой на странице машины и списком машин на остальных, у обоих — своя подсказка), "
     "и то же имя для чтеца; по одному запросу — токен, избранное (и фоновая догрузка его файлов и бенчмарков), задания, диск, фронтир, версия, пользователь; ready, лоадер скрыт, фокус в поиске, диск раз в минуту; тур; токен задан; вкладки; пустой список зовёт искать; засечки фронтира; карта диска как на /models; док и фронтир скрыты"),

    ("hf_site_link_opens_huggingface", "",
     r"""await (async () => { const fs = await import("node:fs");
        const html = fs.readFileSync(process.env.JS_ROOT + "/../hf.html", "utf8");
        const a = (html.match(/<a id="hfSiteLink"[^>]*>/) || [""])[0];
        const markup = [a.includes('href="https://huggingface.co/"'), a.includes('data-t="hf-site-link"'), !a.includes('target='), a !== ""];
        await boot(); const en = [page.el.siteLink.title, page.el.siteLink.attrs["aria-label"]];
        reset(); localStorage.setItem("llamacppAdminLang", "ru"); await boot();
        const ru = [page.el.siteLink.title, page.el.siteLink.attrs["aria-label"]];
        return [markup, en, ru]; })()""",
     J([[True, True, True, True], ["Open huggingface.co", "Open huggingface.co"], ["Открыть huggingface.co", "Открыть huggingface.co"]]),
     "issue #265: на странице есть иконка-ссылка на сам huggingface.co — href и хук; открывает в этой же вкладке, без target (правило владельца "
     "2026-10-17, check_same_tab_links); подсказка и имя для чтеца — на языке страницы (en, ru); стоит рядом с HF-токеном, где /hf держит своё"),

    ("start_counts_loads_that_got_nothing", "",
     r"""await (async () => { for (const p of ["/api/hf/token", "/api/hf/favorites", "/api/hf/download/jobs", "/api/model-stores", "/api/hf/reference-models", "/health", "/api/auth/me"]) throws[p] = "offline";
        await boot(); const e = page.el; const b = globalThis.document.body;
        const failed = [b.dataset.tState, b.dataset.tStateDetail, plHidden, (e.tokenStatus.innerHTML || e.tokenStatus.textContent), e.tokenText.textContent, e.diskCard.hidden, e.listHead.innerHTML, page.downloads.fit(1).known, e.dock.hidden];
        reset(); await boot({ "/api/hf/favorites": { ok: false, error: "unreadable" } });
        return [failed, [globalThis.document.body.dataset.tState, globalThis.document.body.dataset.tStateDetail]]; })()""",
     J([["ready", "2 of 3 initial loads failed", 1, "checking…", "not set — gated models unavailable", True, '<span class="hfp-listhead-count"><span>0 of 0</span></span>', False, True],
        ["ready", "1 of 3 initial loads failed"]]),
     "сбои старта: страница всё равно готова, в состоянии — сколько загрузок ничего не получили (токен, избранное); токен «проверяю…», карта скрыта, без фронтира нет засечек, место неизвестно; отказ сервера — тоже сбой"),

    ("address_query_opens_exact_repository", "",
     r"""await (async () => { const made = await boot({ [SEARCH(G)]: { ok: true, repos: [REPOS()[0]] }, [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q8_0.gguf"], localFiles: {} } }, `?q=${enc(G)}`);
        const e = page.el; const count = (p) => made.filter(([, path]) => path === p).length;
        return [e.searchInput.value, e.searchInput.focused, page.activeId, [count(SEARCH(G)), count(FILES_URL(G)), count(LOCAL_URL(G)), count(TREE_URL(G)), count(BENCH_URL(G))],
                results(e.list.innerHTML), e.list.innerHTML.includes('class="hfp-row is-active"'), e.repo.innerHTML.includes('data-t="hf-quant" data-t-id="Q4_K_M"'), e.repo.innerHTML.includes('data-act="verify"')]; })()""",
     J([G, 0, G, [1, 1, 1, 1, 1], [G], True, True, True]),
     "?q= в адресе: ищет (без фокуса в поле); точный author/repo открывает репозиторий — файлы, проверка диска, дерево и бенчмарки по одному разу, хотя их просят и выбор, и фоновая догрузка"),

    ("address_repo_pick_ticks_quant_without_download", "",
     r"""await (async () => { const made = await boot({ [SEARCH(G)]: { ok: true, repos: [REPOS()[0]] }, [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q8_0.gguf"], localFiles: {} } }, `?repo=${enc(G)}&pick=Q4_K_M`);
        const e = page.el; const d = page.downloads;
        const noDownload = !made.some(([m, p]) => m === "POST" && p === "/api/hf/download");
        return [e.searchInput.value, e.searchInput.focused, page.activeId, d.picks(G), noDownload, e.repo.innerHTML.includes('data-t-id="g-Q4_K_M.gguf" checked')]; })()""",
     J([G, 0, G, ["g-Q4_K_M.gguf"], True, True]),
     "issue #268: «скачать» шага кванта ведёт на /hf?repo=&pick= — репозиторий открыт, файлы названного кванта отмечены (is-picked/checked), но скачивание НЕ начинается: ни одного POST /api/hf/download; качает кнопка самого /hf"),

    ("address_repo_pick_leaves_disk_files_unticked", "",
     r"""await (async () => { await boot({ [SEARCH(G)]: { ok: true, repos: [REPOS()[0]] }, [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q8_0.gguf"], localFiles: {} } }, `?repo=${enc(G)}&pick=Q8_0`);
        const e = page.el; const d = page.downloads;
        return [d.picks(G), e.repo.innerHTML.includes('data-t-id="g-Q8_0.gguf" checked')]; })()""",
     J([[], False]),
     "issue #268: квант, чей файл уже на диске, не отмечается — pruneSelection снимает его, как при ручной выборе; negative: отмеченного файла нет, скачивание не нужно"),

    ("address_repo_pick_opens_the_group_its_quant_is_folded_in", "",
     r"""await (async () => { const group = (html) => (html.match(/data-t="hf-low-toggle" data-t-id="2" aria-expanded="(true|false)"/) || [])[1];
        const at = async (search, local = { localNames: [], localFiles: {} }) => { reset(); await boot({ [SEARCH(G)]: { ok: true, repos: [REPOS()[0]] }, [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, ...local } }, search);
          const html = page.el.repo.innerHTML; return [group(html), html.includes('data-t-id="g-IQ2_M.gguf" checked'), html.includes('data-t="hf-quant" data-t-id="IQ2_M"')]; };
        const here = { localNames: ["g-IQ2_M.gguf"], localFiles: { "g-IQ2_M.gguf": { size: 4 * GB, mtime: 1788790379 } } };
        const out = [await at(`?repo=${enc(G)}&pick=IQ2_M`), await at(`?repo=${enc(G)}&pick=iq2_m`, here), await at(`?repo=${enc(G)}&pick=Q4_K_M`), await at(`?repo=${enc(G)}`)];
        await fire(node(page.el.repo, { act: "low", bits: "2" }), "click"); const opened = group(page.el.repo.innerHTML); await fire(node(page.el.repo, { act: "low", bits: "2" }), "click");
        return [...out, opened, group(page.el.repo.innerHTML)]; })()""",
     J([["true", True, True], ["true", False, True], ["false", False, False], ["false", False, False], "true", "false"]),
     "«скачать» у мелкого кванта: группа «2 бит · низкие», в которой лежит его строка, открыта, и строка отмечена (issue #772: виднелось только «Выбрано 1» внизу); файл уже на диске — группа "
     "тоже открыта, строка без галочки; negative: другой квант и адрес без кванта группу не открывают, а нажатие её по-прежнему открывает и закрывает"),

    ("address_repo_pick_takes_the_one_file_it_names", "",
     r"""await (async () => { const small = "g-26B-Q4_K_M.gguf", big = "g-31B-Q4_K_M", parts = [1, 2].map((n) => FILE("Q4_K_M", 9 * GB, `${big}-0000${n}-of-00002.gguf`));
        const files = { ...FILES(), files: [FILE("Q4_K_M", 7 * GB, small), ...parts, FILE("Q8_0", 12 * GB, "g-31B-Q8_0.gguf")] };
        const at = async (rest) => { reset(); await boot({ [SEARCH(G)]: { ok: true, repos: [REPOS()[0]] }, [FILES_URL(G)]: files, [LOCAL_URL(G)]: { ok: true, localNames: [], localFiles: {} } }, `?repo=${enc(G)}${rest}&pick=Q4_K_M`); return page.downloads.picks(G).sort(); };
        return { small: await at(`&file=${small}`), parts: await at(`&file=${enc(big)}-00002-of-00002.gguf`), none: await at(""), stranger: await at("&file=renamed.gguf"), other: await at("&file=g-31B-Q8_0.gguf") }; })()""",
     J({"small": ["g-26B-Q4_K_M.gguf"], "parts": ["g-31B-Q4_K_M-00001-of-00002.gguf", "g-31B-Q4_K_M-00002-of-00002.gguf"],
        "none": ["g-26B-Q4_K_M.gguf", "g-31B-Q4_K_M-00001-of-00002.gguf", "g-31B-Q4_K_M-00002-of-00002.gguf"],
        "stranger": ["g-26B-Q4_K_M.gguf", "g-31B-Q4_K_M-00001-of-00002.gguf", "g-31B-Q4_K_M-00002-of-00002.gguf"],
        "other": ["g-26B-Q4_K_M.gguf", "g-31B-Q4_K_M-00001-of-00002.gguf", "g-31B-Q4_K_M-00002-of-00002.gguf"]}),
     "две модели одного кванта (issue #772): адрес называет файл (`file`) — отмечен только он, у файла из частей все его части, какую бы часть адрес ни назвал; адрес без файла, "
     "с именем, которого в репозитории нет, или с файлом другого кванта отмечает файлы кванта, как раньше"),

    ("exact_search_keeps_known_counts", "",
     r"""await (async () => { await boot({ "/api/hf/favorites": { ok: true, favorites: [{ id: G, downloads: 61351, likes: 17 }] },
          [SEARCH(G)]: { ok: true, repos: [{ id: G }] }, [SEARCH("x/unknown-GGUF")]: { ok: true, repos: [{ id: "x/unknown-GGUF" }] }, [FILES_URL(G)]: FILES() });
        const e = page.el; e.searchInput.value = G; await page.search(); await page.select(G); await settle();
        const meta = (h) => (h.match(/<span class="hfp-meta">(⟦downloads⟧ [^<]*)<span class="hfp-dot">·<\/span>(⟦like-count⟧ [^<]*)</) || []).slice(1);
        const row = meta(e.list.innerHTML), head = meta(e.repo.innerHTML);
        globalThis.__fetchCalls.length = 0; await fire(node(node(e.list, { repo: G }), { act: "star" }), "click"); await fire(node(node(e.list, { repo: G }), { act: "star" }), "click");
        const saved = calls().filter(([m, path]) => m === "POST" && path === "/api/hf/favorites").map(([, , b]) => b);
        e.searchInput.value = "x/unknown-GGUF"; await page.search(); await settle();
        return [row, head, saved, meta(e.list.innerHTML)]; })()""",
     J([["⟦downloads⟧ 61.4k", "⟦like-count⟧ 17"], ["⟦downloads⟧ 61.4k", "⟦like-count⟧ 17"], [{"favorites": []}, {"favorites": [{"id": G, "downloads": 61351, "likes": 17}]}], ["⟦downloads⟧ —", "⟦like-count⟧ —"]]),
     "точный author/repo без чисел в ответе: строка и шапка показывают известные числа избранного, звезда сохраняет их, а не нули; репозиторий, чьих чисел никто не знает, — «⟦downloads⟧ —», «♥ —»"),

    ("search_states", "",
     r"""await (async () => { await boot(); const e = page.el;
        e.searchInput.value = "   "; await page.search(); const blank = calls().length;
        page.catalog.tab = "favorites"; e.searchInput.value = " gemma 4 "; e.limit.value = "50"; replies[SEARCH("gemma 4", "50")] = { ok: true, repos: REPOS() };
        const release = gate(SEARCH("gemma 4", "50")); const running = page.search(); await settle();
        const during = [e.searchBtn.disabled, page.catalog.tab, e.list.innerHTML];
        release(); await running; await settle(); const found = [e.searchBtn.disabled, results(e.list.innerHTML), page.activeId];
        replies[SEARCH("x", "50")] = { ok: false, error: "rate limited" }; e.searchInput.value = "x"; await page.search(); await settle(); const refused = [e.list.innerHTML, page.catalog.resultIds.length];
        replies[SEARCH("y", "50")] = { ok: false }; e.searchInput.value = "y"; await page.search(); await settle(); const bare = e.list.innerHTML;
        throws[SEARCH("z", "50")] = "offline"; e.searchInput.value = "z"; await page.search(); await settle(); const thrown = [e.list.innerHTML, e.searchBtn.disabled];
        replies[SEARCH("a/b", "50")] = { ok: true, repos: REPOS().slice(0, 2) }; e.searchInput.value = "a/b"; await page.search(); await settle(); const slashTwo = [page.activeId, results(e.list.innerHTML).length];
        replies[SEARCH("none", "50")] = { ok: true, repos: [] }; e.searchInput.value = "none"; await page.search(); await settle();
        const submit = await fire(e.searchForm, "submit");
        return [blank, during, found, refused, bare, thrown, slashTwo, e.list.innerHTML, submit.prevented]; })()""",
     J([0, [True, "results", '<div class="hfp-empty">Searching…</div>'], [False, [Q, G, M], None], ['<div class="hfp-error">rate limited</div>', 0],
        '<div class="hfp-error">Error</div>', ['<div class="hfp-error">The caravan did not answer</div>', False], [None, 2], '<div class="hfp-empty">No results</div>', True]),
     "поиск: пустые слова — без запроса; во время — «Searching…», кнопка выключена, вкладка «результаты»; слова обрезаны, лимит из списка; результаты по загрузкам; отказ, пустой отказ и сеть — в списке; несколько по author/repo — не открывает; ничего — «No results»; отправка формы не перезагружает страницу"),

    ("wildcard_search_is_a_list_not_an_opened_repository", "",
     r"""await (async () => { await boot(); const e = page.el;
        replies[SEARCH("qwen/qwen%")] = { ok: true, repos: [{ id: "Qwen/Qwen2.5-7B-GGUF" }] };
        e.searchInput.value = "qwen/qwen%"; await page.search(); await settle();
        const wildcard = [page.activeId, results(e.list.innerHTML)];
        replies[SEARCH("qwen/qwen2.5")] = { ok: true, repos: [{ id: "Qwen/Qwen2.5-7B-GGUF" }] };
        replies[FILES_URL("Qwen/Qwen2.5-7B-GGUF")] = FILES();
        e.searchInput.value = "qwen/qwen2.5"; await page.search(); await settle();
        const exact = page.activeId;
        return [wildcard, exact]; })()""",
     J([[None, ["Qwen/Qwen2.5-7B-GGUF"]], "Qwen/Qwen2.5-7B-GGUF"]),
     "issue #63: запрос с wildcard — список совпадений, не открывает ни один, даже единственный результат; точный author/repo без wildcard по-прежнему открывает репозиторий"),

    # Issue #745: a supplier's models are of any format. A Basalt repository names no format the page has a badge for, and its row says none;
    # what opens from the list is what the exact name opens, its download too.
    ("a_suppliers_models_of_other_formats", "",
     r"""await (async () => {
        const B = "jesdga/Qwen3.8-Flash-Next-Basalt", N = "jesdga/Qwen3.8-27B-QUASAR-DFlash2-nvfp4-NInfer";
        const found = [{ id: B, downloads: 8031116, likes: 213, createdAt: "2026-08-10T00:00:00.000Z", tags: ["basalt", "moe"] }, { id: N, downloads: 202, likes: 8, createdAt: "2026-08-10T00:00:00.000Z", tags: ["ninfer", "nvfp4"] }];
        const weight = { name: "part-00001.basalt", path: "Q4_K_XL/part-00001.basalt", size: 7 * GB };
        const files = { ok: true, files: [], otherWeights: [weight], otherFiles: [] };
        await boot({ [SEARCH("jesdga")]: { ok: true, repos: found }, [FILES_URL(B)]: files, [FILES_URL(N)]: files }); const e = page.el;
        e.searchInput.value = "jesdga"; await page.search(); await settle();
        const rows = e.list.innerHTML.split(/(?=<div class="hfp-row" data-repo=)/);
        const list = [page.activeId, results(e.list.innerHTML), rows[0].includes("<b>Qwen3.8-Flash-Next-Basalt</b></span><span class=\"hfp-icons\">"), rows[1].includes("</b></span><span class=\"hfp-badge is-fmt\">NVFP4</span>"), /undefined|null/.test(e.list.innerHTML)];
        await fire(node(node(e.list, { repo: B }), {}), "click"); const fromList = e.repo.innerHTML;
        reset(); await boot({ [SEARCH(B)]: { ok: true, repos: [found[0]] }, [FILES_URL(B)]: files }, `?q=${encodeURIComponent(B)}`);
        return [...list, page.activeId === B, fromList === page.el.repo.innerHTML, fromList.includes(weight.name), /undefined|null/.test(fromList)]; })()""",
     J([None, ["jesdga/Qwen3.8-Flash-Next-Basalt", "jesdga/Qwen3.8-27B-QUASAR-DFlash2-nvfp4-NInfer"], True, True, False, True, True, True, False]),
     "issue #745: модели поставщика в других форматах — строка без значка формата, без пустого места и слова undefined; карточка из списка та же, что по точному имени, с теми же файлами для скачивания"),

    # Issue #745: a search asks Hugging Face two questions, and one refused leaves the other's rows. The page says the list is not whole and why.
    ("a_search_only_partly_answered", "",
     r"""await (async () => { await boot(); const e = page.el, line = () => (e.list.innerHTML.match(/^<div class="hfp-partial" data-t="hf-search-partial">([^<]*)<\/div>/) || [])[1] ?? null;
        const ask = async (words, reply) => { replies[SEARCH(words)] = reply; e.searchInput.value = words; await page.search(); await settle(); return [line(), results(e.list.innerHTML).length]; };
        const partly = await ask("jesdga", { ok: true, repos: REPOS(), partial: "HTTP 503 <busy>" });
        e.mask.value = "none of them"; await fire(e.mask, "input"); const hidden = [line(), e.list.innerHTML.includes("No matches for the filter")]; e.mask.value = ""; await fire(e.mask, "input");
        await fire(node(e.tabs, { tab: "favorites" }), "click"); const favorites = line(); await fire(node(e.tabs, { tab: "results" }), "click"); const back = line();
        const release = gate(SEARCH("gemma")); replies[SEARCH("gemma")] = { ok: true, repos: REPOS() }; e.searchInput.value = "gemma"; const running = page.search(); await settle(); const during = line();
        release(); await running; await settle(); const whole = [line(), results(e.list.innerHTML).length];
        const refused = await ask("x", { ok: false, error: "rate limited" });
        return [partly, hidden, favorites, back, during, whole, refused]; })()""",
     J([["The list is not whole: Hugging Face did not answer everything — HTTP 503 &lt;busy&gt;", 3], ["The list is not whole: Hugging Face did not answer everything — HTTP 503 &lt;busy&gt;", True], None,
        "The list is not whole: Hugging Face did not answer everything — HTTP 503 &lt;busy&gt;", None, [None, 3], [None, 0]]),
     "issue #745: на один из двух вопросов Hugging Face не ответил — над найденным строка «список неполный» с причиной; она остаётся, когда фильтр скрыл все строки, и не видна в избранном, во время нового поиска, после целого ответа и при отказе"),

    ("background_bar_counts_files_then_benchmarks", "",
     r"""await (async () => { await boot(); const e = page.el; const bar = () => [e.load.hidden, e.loadText.textContent, e.loadFill.style.width];
        replies[SEARCH("gemma")] = { ok: true, repos: REPOS() }; const filesM = gate(FILES_URL(M)); const benchQ = gate(BENCH_URL(Q));
        e.searchInput.value = "gemma"; await page.search(); await settle(); const files = bar();
        filesM(); await settle(); const bench = bar(); benchQ(); await settle(); const done = bar();
        const X1 = "a/x1-GGUF", X2 = "a/x2-GGUF", X3 = "b/x3-GGUF";
        replies[SEARCH("r1")] = { ok: true, repos: [{ id: X1 }, { id: X2 }] }; replies[SEARCH("r2")] = { ok: true, repos: [{ id: X3 }] };
        const filesX1 = gate(FILES_URL(X1)); e.searchInput.value = "r1"; await page.search(); await settle(); const first = bar();
        e.searchInput.value = "r2"; await page.search(); await settle(); const second = bar();
        filesX1(); await settle();
        return [files, bench, done, first, second, bar(), [page.filesDone, page.filesTotal]]; })()""",
     J([[False, "files 2/3", "67%"], [False, "benchmarks 1/3", "33%"], [True, "", "0%"], [False, "files 1/2", "50%"], [True, "", "0%"], [True, "", "0%"], [1, 1]]),
     "полоса: сначала файлы (2/3, 67%), потом бенчмарки (1/3), потом скрыта; новый поиск забирает счёт — запоздавший ответ старого круга не считается"),

    ("filters_by_clicks", "",
     r"""await (async () => { await boot({ [SEARCH("gemma")]: { ok: true, repos: REPOS() }, [FILES_URL(G)]: FILES() }); const e = page.el; e.searchInput.value = "gemma"; await page.search(); await settle();
        const ids = () => results(e.list.innerHTML);
        const initial = [ids(), [...e.capChips.innerHTML.matchAll(/data-cap="([^"]+)"/g)].map((m) => m[1]), e.capChips.hidden];
        await fire(node(e.sizeChips, { size: "10-19" }), "click"); const sized = [ids(), pressed(e.sizeChips.innerHTML, "10-19"), pressed(e.sizeChips.innerHTML, "all"), e.listHead.innerHTML.includes("<span>2 of 3</span>")];
        await fire(node(e.capChips, { cap: "mmproj" }), "click"); const capped = [ids(), pressed(e.capChips.innerHTML, "mmproj")];
        await fire(node(e.capChips, { cap: "mmproj" }), "click"); const uncapped = [ids(), pressed(e.capChips.innerHTML, "mmproj")];
        await fire(node(e.sizeChips, {}), "click"); const beside = page.catalog.size;
        e.mask.value = "LLAMA"; await fire(e.mask, "input"); const masked = ids();
        e.mask.value = "qwen"; await fire(e.mask, "input"); const none = e.list.innerHTML;
        e.mask.value = ""; await fire(e.mask, "input"); e.sort.value = "likes"; await fire(e.sort, "change"); const byLikes = ids();
        await fire(e.sortDir, "click"); const asc = [ids(), e.sortDir.innerHTML, e.sortDir.title, e.sortDir.attrs["aria-label"]];
        await fire(node(e.tabs, { tab: "favorites" }), "click");
        const favs = [page.catalog.tab, e.list.innerHTML, e.tabFavs.classList.contains("is-on"), e.tabFavs.attrs["aria-selected"], e.tabResults.classList.contains("is-on"), e.tabResults.attrs["aria-selected"]];
        return [initial, sized, capped, uncapped, beside, masked, none, [byLikes, ...asc], favs]; })()""",
     J([[[Q, G, M], ["it", "vision", "mmproj"], False], [[G, M], "true", "false", True], [[G], "true"], [[G, M], "false"], "10-19", [M],
        '<div class="hfp-empty">No matches for the filter</div>', [[G, M], [M, G], "⟦ascending⟧", "Ascending — press for descending", "Ascending — press for descending"],
        ["favorites", '<div class="hfp-empty">No favorites yet — ⟦favorite-add⟧ on a repository keeps it here</div>', True, "true", False, "false"]]),
     "фильтры кликами: чип размера нажат и сужает список (2 из 3); возможность — вкл/выкл; клик мимо чипа — ничего; маска по имени без регистра; ничего не подошло — своё сообщение; порядок и направление ↑ с подсказкой; вкладка избранного"),

    ("list_row_markup", "",
     r"""await (async () => { await boot({ "/api/hf/favorites": { ok: true, favorites: [{ id: G, downloads: 61351, likes: 17 }, { id: "tinymodel", downloads: 5, likes: 0 }] },
          [SEARCH("gemma")]: { ok: true, repos: REPOS() }, [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q8_0.gguf", "mmproj-g-bf16.gguf"], localFiles: {} },
          [BENCH_URL(G)]: { ok: true, scores: { aa_intelligence: 14.2 }, inline: ["aa_intelligence"] } });
        const e = page.el; e.searchInput.value = "gemma"; await page.search(); await settle(); await fire(node(node(e.list, { repo: G }), {}), "click");
        const row = (id) => e.list.innerHTML.split(/(?=<div class="hfp-row(?: is-active)?" data-repo=)/).find((r) => r.includes(`data-repo="${id}"`)) || "";
        const g = row(G), q = row(Q), m = row(M);
        const out = [g.startsWith(`<div class="hfp-row is-active" data-repo="${G}" data-t="hf-result" data-t-id="${G}" role="button" tabindex="0" aria-current="true">`),
          g.includes(`<span class="hfp-name" title="${G}"><span class="hfp-author">bartowski/</span><b>gemma-4-12B-it-GGUF</b></span><span class="hfp-badge is-fmt">GGUF</span>`),
          g.includes('<span class="hfp-icons"><span class="hfp-icon" title="it — Instruction-tuned">⟦instruct⟧</span><span class="hfp-icon" title="vision — Accepts images">⟦vision⟧</span><span class="hfp-icon" title="mmproj — Has a vision projector (mmproj)">⟦projector⟧</span></span>'),
          g.includes(`<button type="button" class="hfp-star is-on" data-act="star" data-t="hf-star" data-t-id="${G}" aria-pressed="true" title="Remove from favorites" aria-label="Remove from favorites">⟦favorite⟧</button>`),
          g.includes('<span class="hfp-meta">⟦downloads⟧ 61.4k<span class="hfp-dot">·</span>⟦like-count⟧ 17<span class="hfp-dot">·</span><b class="hfp-params">12B</b><span class="hfp-dot">·</span><span title="2026-08-10T00:00:00.000Z">1mo ago</span></span>'),
          g.includes('<span class="hfp-local" title="Files on disk: 2">⟦installed⟧ 2</span>'), g.includes('class="hfp-aa-fill"'),
          q.startsWith(`<div class="hfp-row" data-repo="${Q}"`) && q.includes('aria-current="false"'),
          q.includes('aria-pressed="false" title="Add to favorites" aria-label="Add to favorites">⟦favorite-add⟧</button>'),
          q.includes('⟦downloads⟧ 250.0k<span class="hfp-dot">·</span>⟦like-count⟧ 420<span class="hfp-dot">·</span><b class="hfp-params">35B</b><span class="hfp-dot">·</span><span title="2026-05-01T00:00:00.000Z">4mo ago</span>'),
          q.includes("hfp-local"), q.includes('<span class="hfp-aa is-none">no data</span>'),
          m.includes('<span class="hfp-badge is-fmt">MLX</span>') && m.includes('<b class="hfp-params">17B</b>') && m.includes(">1y ago</span>")];
        await fire(node(e.tabs, { tab: "favorites" }), "click"); const t = row("tinymodel");
        return [...out, results(e.list.innerHTML), t.includes('<span class="hfp-name" title="tinymodel"><b>tinymodel</b></span><span class="hfp-icons"></span>'), t.includes('<span class="hfp-meta">⟦downloads⟧ 5<span class="hfp-dot">·</span>⟦like-count⟧ 0</span>')]; })()""",
     J([True, True, True, True, True, True, True, True, True, True, False, True, True, [G, "tinymodel"], True, True]),
     "строка списка: выбранная и в избранном; автор/модель, формат, значки возможностей, загрузки, лайки, размер, возраст, ✓ файлов на диске, полоса AA; чужая — ☆, без ✓, «нет данных»; MLX и «1y ago»; имя без автора — без формата, размера и даты"),

    ("list_row_counts_library_copies", "",
     r"""await (async () => { await boot({ [SEARCH("gemma")]: { ok: true, repos: REPOS() },
          [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q8_0.gguf"], localFiles: {}, libraryFiles: { "g-Q4_K_M.gguf": [{ store: { id: "a", name: "lama-caravan-models" }, size: 1, mtime: 1 }],
            "g-Q6_K.gguf": [{ store: { id: "a", name: "lama-caravan-models" }, size: 1, mtime: 1 }, { store: { id: "b", name: "second-shelf" }, size: 1, mtime: 1 }] } },
          [LOCAL_URL(Q)]: { ok: true, localNames: [], localFiles: {}, libraryFiles: { "q.gguf": [{ store: { id: "a", name: "lama-caravan-models" }, size: 1, mtime: 1 }] } } });
        const e = page.el; e.searchInput.value = "gemma"; await page.search(); await settle();
        const row = (id) => e.list.innerHTML.split(/(?=<div class="hfp-row(?: is-active)?" data-repo=)/).find((r) => r.includes(`data-repo="${id}"`)) || "";
        const g = row(G), q = row(Q), m = row(M);
        return [g.includes('<span class="hfp-local" title="Files on disk: 1">⟦installed⟧ 1</span><span class="hfp-lib" data-t="hf-in-library" data-t-id="' + G + '" title="Files in a library: 2 · lama-caravan-models, second-shelf">⟦library⟧ 2</span>'),
                q.includes("hfp-local"), q.includes('title="Files in a library: 1 · lama-caravan-models">⟦library⟧ 1</span>'), m.includes("hfp-lib")]; })()""",
     J([True, False, True, False]),
     "строка списка: «✓ N» — на этом диске, рядом «📚 N» — в библиотеках, с их названиями в подсказке; только в библиотеке — одна «📚»; нигде — ничего"),

    ("list_row_names_reported_shelf_copies_beside_local_count", "",
     r"""await (async () => {
        const copy = { hostId: "sky", host: "Sky & Co", shelf: "work", dir: "/ssd", name: "G/a/Q8", bytes: 2 * GB,
          complete: true, inUse: false };
        const other = { ...copy, name: "G/a/Q4", bytes: GB };
        await boot({ [SEARCH("gemma")]: { ok: true, repos: REPOS() },
          [LOCAL_URL(G)]: { ok: true, localNames: ["part1.gguf", "part2.gguf", "other.gguf"], localFiles: {
            "part1.gguf": { alsoOn: [copy], alsoCut: true }, "part2.gguf": { alsoOn: [copy] }, "other.gguf": { alsoOn: [other] } } },
          [LOCAL_URL(Q)]: { ok: true, localNames: ["q.gguf"], localFiles: { "q.gguf": { alsoOn: [], alsoCut: true } } },
          [LOCAL_URL(M)]: { ok: true, localNames: [], localFiles: {} } });
        const e = page.el; e.searchInput.value = "gemma"; await page.search(); await settle();
        const marks = () => e.list.innerHTML.split(/(?=<div class="hfp-row(?: is-active)?" data-repo=)/)
          .filter((row) => row.includes("data-repo="))
          .map((row) => [row.match(/data-repo="([^"]+)"/)[1],
            (row.match(/<span class="hfp-local"[^>]*>[^<]*<\/span>(?:<span class="mdl-shelf"[^>]*>[^<]*<\/span>)?/) || [])[0] || ""]);
        const english = marks();
        localStorage.setItem("llamacppAdminLang", "ru"); page.renderList();
        const russian = marks().find(([id]) => id === G)[1];
        localStorage.setItem("llamacppAdminLang", "en");
        return [english, russian];
      })()""",
     J([[[Q, '<span class="hfp-local" title="Files on disk: 1">⟦installed⟧ 1</span>'],
         [G, '<span class="hfp-local" title="Files on disk: 3">⟦installed⟧ 3</span>'
             f'<span class="mdl-shelf" data-t="hf-shelf-copy" data-t-id="{G}" title="Sky &amp; Co — Engines&#39; SSD cache\n'
             '/ssd/G/a/Q8\n2.00\u00a0GB · all of its files\n\nSky &amp; Co — Engines&#39; SSD cache\n'
             '/ssd/G/a/Q4\n1.00\u00a0GB · all of its files\n\nA machine keeps more copies than it named.">⟦machines⟧ Sky &amp; Co</span>'],
         [M, ""]],
        '<span class="hfp-local" title="Файлов на диске: 3">⟦installed⟧ 3</span>'
        f'<span class="mdl-shelf" data-t="hf-shelf-copy" data-t-id="{G}" title="Sky &amp; Co — SSD-кэш движков\n'
        '/ssd/G/a/Q8\n2.00\u00a0ГБ · все его файлы\n\nSky &amp; Co — SSD-кэш движков\n'
        '/ssd/G/a/Q4\n1.00\u00a0ГБ · все его файлы\n\nМашина держит больше копий, чем назвала.">⟦machines⟧ Sky &amp; Co</span>']),
     "рядом с ✓ одно имя машины с двумя папками, папка двух частей кванта названа один раз; без названных копий знака нет"),

    ("star_saves_favorites_without_selecting", "",
     r"""await (async () => { await boot({ [SEARCH("gemma")]: { ok: true, repos: REPOS() } }); const e = page.el; e.searchInput.value = "gemma"; await page.search(); await settle(); globalThis.__fetchCalls.length = 0;
        const ev = await fire(node(node(e.list, { repo: Q }), { act: "star" }), "click");
        const first = [calls(), page.catalog.favoriteIds, page.activeId, ev.stopped, e.tabFavs.innerHTML, e.list.innerHTML.includes(`class="hfp-star is-on" data-act="star" data-t="hf-star" data-t-id="${Q}"`)];
        globalThis.__fetchCalls.length = 0; throws["/api/hf/favorites"] = "offline"; await fire(node(node(e.list, { repo: Q }), { act: "star" }), "click");
        await fire(node(e.list, {}), "click");
        return [first, calls(), page.catalog.favoriteIds, doc.els.hfToast.textContent, doc.els.hfToast.classList.contains("show"), page.activeId]; })()""",
     J([[[["POST", "/api/hf/favorites", {"favorites": [{"id": Q, "downloads": 250000, "likes": 420, "createdAt": "2026-05-01T00:00:00.000Z", "tags": ["gguf"]}]}]], [Q], None, True, "⟦favorite⟧ Favorites <em>1</em>", True],
        [["POST", "/api/hf/favorites", {"favorites": []}]], [Q], "The caravan did not answer", True, None]),
     "звезда в строке: избранное уходит на сервер целиком (новое первым), строку не выбирает; сбой сохранения — тост «Караван не ответил» (#787, раньше — «нет связи» о любом сбое), звезда горит, как было до нажатия; клик по списку мимо строки — ничего"),

    # The page has a message of its own, and the same rule of how long it stays as every other (`heldMs`, #769).
    ("a_refusal_is_held_until_it_is_read", "",
     r"""await (async () => { await boot(); const real = globalThis.setTimeout; const held = []; globalThis.setTimeout = (fn, ms) => { held.push(ms); return 0; };
        page.toast("Saved"); page.toast("a".repeat(230)); globalThis.setTimeout = real; return held; })()""",
     J([4000, 13800]),
     "короткие слова стоят 4 с, как раньше, а отказ на 230 букв — 13,8 с: столько его читают"),

    ("held_pointer_holds_the_list", "",
     r"""await (async () => { await boot(); const e = page.el; page.catalog.setResults(REPOS()); page.renderList(); const w0 = e.list.writes;
        await fire(node(e.list, { repo: G }), "pointerdown"); page.catalog.setResults(REPOS().slice(0, 1)); page.renderList(); const held = [e.list.writes - w0, page.listPending];
        await fire(node(null, {}), "pointerup"); const released = [e.list.writes - w0, page.listPending, results(e.list.innerHTML)];
        await fire(node(null, {}), "pointerup"); const idle = e.list.writes - w0;
        await fire(node(e.list, { repo: G }), "pointerdown"); await fire(node(null, {}), "pointercancel");
        return [held, released, idle, [page.holding, e.list.writes - w0]]; })()""",
     J([[0, True], [1, False, [G]], 1, [False, 1]]),
     "зажатая кнопка над списком: перерисовка ждёт отпускания и выполняется один раз; отпускание без ожидания — ничего; pointercancel тоже отпускает"),

    ("paint_only_changes_and_keeps_focus", "",
     r"""(() => { const el = mkEl("box"); const a = page.paint(el, "<b>1</b>"); const b = page.paint(el, "<b>1</b>"); const c = page.paint(null, "<b>1</b>");
        doc.activeElement = node(el, { t: "hf-star", tId: "a/b" }); page.paint(el, "<b>2</b>");
        const key = '[data-t="hf-star"][data-t-id="a/b"]'; const refocused = el.kids[key] ? el.kids[key].focused : 0;
        doc.activeElement = node(null, { repo: "z" }); page.paint(el, "<b>3</b>");
        return [a, b, c, el.writes, el.innerHTML, refocused, Object.keys(el.kids), page.focusKey({ dataset: { repo: "x/y" } }), page.focusKey({ dataset: { act: "download" } }),
                page.focusKey({ dataset: { t: "hf-tab" } }), page.focusKey({}), page.focusKey({ dataset: { t: "x", tId: 'q"\\' } }) === '[data-t="x"][data-t-id="q\\"\\\\"]']; })()""",
     J([True, False, False, 3, "<b>3</b>", 1, ['[data-t="hf-star"][data-t-id="a/b"]'], '[data-repo="x/y"]', '[data-act="download"]', "", "", True]),
     "перерисовка: та же разметка — не пишется; фокус внутри контейнера возвращается на тот же элемент (по data-t+id, репозиторию или действию, кавычки экранированы); фокус снаружи — не трогается"),

    ("select_loads_and_reports", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: [], localFiles: {} }, [TREE_URL(G)]: { ok: true, base: [], quantizations: [] } });
        const e = page.el; page.catalog.setResults(REPOS()); page.renderAll(); globalThis.__fetchCalls.length = 0;
        const openFiles = gate(FILES_URL(G)); await fire(node(node(e.list, { repo: G }), {}), "click");
        const loading = [calls().map(([, p]) => p), page.activeId, e.repo.innerHTML.includes('class="hfp-repo-head"') && e.repo.innerHTML.includes('<div class="hfp-empty">Loading…</div>'), e.list.innerHTML.includes(`class="hfp-row is-active" data-repo="${G}"`)];
        openFiles(); await settle(); const loaded = [e.repo.innerHTML.includes('data-t="hf-quant" data-t-id="Q4_K_M"'), page.stateFor(G).error];
        globalThis.__fetchCalls.length = 0; await page.select(G); await settle(); const again = calls().map(([, p]) => p);
        replies[FILES_URL(M)] = { ok: false, error: "gated" }; replies[TREE_URL(M)] = { ok: false }; await page.select(M); await settle();
        const gated = [e.repo.innerHTML.includes('<div class="hfp-error">gated</div>'), page.catalog.repo(M).tree === undefined];
        globalThis.__fetchCalls.length = 0; replies[FILES_URL(M)] = FILES(); await page.select(M); await settle();
        const retried = [calls().map(([, p]) => p).sort(), page.stateFor(M).error, e.repo.innerHTML.includes("hfp-error")];
        throws[FILES_URL(Q)] = "offline"; await page.select(Q); await settle(); const thrown = e.repo.innerHTML.includes('<div class="hfp-error">The caravan did not answer</div>');
        const keys = [];
        for (const [target, key] of [[node(e.list, { repo: G }), "Enter"], [node(node(e.list, { repo: M }), { act: "star" }), "Enter"], [node(e.list, { repo: Q }), "a"], [node(e.list, { repo: M }), " "]]) {
          const ev = await fire(target, "keydown", { key }); keys.push([page.activeId, ev.prevented]); }
        return [loading, loaded, again, gated, retried, thrown, keys]; })()""",
     J([[[TREE_G, BENCH_G, FILES_G, LOCAL_G], G, True, True], [True, ""], [LOCAL_G], [True, True],
        [sorted([f"/api/hf/files?repo={enc(M)}", f"/api/hf/local-check?repo={enc(M)}", f"/api/hf/model-tree?repo={enc(M)}"]), "", False], True,
        [[G, True], [G, False], [G, False], [M, True]]]),
     "выбор: дерево, бенчмарки, файлы и диск; пока грузится — шапка и «Loading…»; повторный выбор — только диск; отказ файлов — ошибка в панели, дерево без ответа спрашивается снова; сеть — ошибка; Enter и пробел на строке выбирают, на кнопке в строке — нет"),

    ("repository_controls", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q8_0.gguf"], localFiles: {} } });
        const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle(); globalThis.__fetchCalls.length = 0;
        const click = (data) => fire(node(e.repo, data), "click"); const st = () => page.stateFor(G);
        await click({ act: "bench" }); const benchOpen = [st().benchOpen, e.repo.innerHTML.includes('data-t="hf-bench-panel"')]; await click({ act: "bench" }); const benchClosed = st().benchOpen;
        await click({ act: "bench-refresh" }); const refreshed = calls().map(([, p]) => p);
        await click({ act: "low", bits: "2" }); const lowOpen = [...st().lowOpen]; await click({ act: "low", bits: "2" }); const lowClosed = [...st().lowOpen];
        await click({ act: "tree" }); await click({ act: "other" }); const cards = [st().treeOpen, st().otherOpen];
        await click({ act: "star" }); const starred = [page.catalog.favoriteIds, calls().slice(-1)[0][1]];
        await click({ act: "frontier" }); const frontier = [page.frontierOpen, page.frontierFor, e.frontier.hidden]; page.closeFrontier();
        await click({ act: "checkpoint", kind: "safetensors" }); const noCheckpoint = asked.length;
        page.catalog.repo(G).meta.safetensors = { format: "safetensors", totalSize: 24e9, files: [{ path: "model.safetensors", name: "model.safetensors", size: 24e9 }] };
        await click({ act: "checkpoint", kind: "safetensors" }); await click({ act: "checkpoint" }); const checkpoint = asked.map((a) => a[0]);
        const before = JSON.stringify([...page.repoStates.get(G).lowOpen, st().benchOpen, st().treeOpen, st().otherOpen]); await click({ act: "unknown" }); await click({});
        const untouched = before === JSON.stringify([...page.repoStates.get(G).lowOpen, st().benchOpen, st().treeOpen, st().otherOpen]);
        await click({ act: "open-repo", repo: Q }); const opened = page.activeId;
        page.activeId = null; const states = page.repoStates.size; await click({ act: "bench" });
        return [benchOpen, benchClosed, refreshed, lowOpen, lowClosed, cards, starred, frontier, noCheckpoint, checkpoint, untouched, opened, page.repoStates.size - states]; })()""",
     J([[True, True], False, [f"{BENCH_G}&force=1"], [2], [], [True, True], [[G], "/api/hf/favorites"], [True, G, False], 0, [" safetensors · 22.4\u00a0GB"], True, Q, 0]),
     "кнопки репозитория: панель бенчмарков и обновление с force=1; низкие группы по числу бит; дерево и прочие файлы; звезда; фронтир с меткой репозитория; чекпойнт — только если он есть (вопрос), и только по кнопке, что называет его вид: кнопка без вида не называет ничего (#441); чужое действие и клик мимо — ничего; переход в другой репозиторий; без выбранного — ничего"),

    ("whisper_download_confirms_the_complete_folder", "",
     r"""await (async () => {
        const repo = "mobiuslabsgmbh/faster-whisper-large-v3-turbo";
        const folder = "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default";
        const names = ["model.bin", "config.json", "tokenizer.json", "vocabulary.json"];
        const checkpoint = { format: "CTranslate2", folder, totalSize: 40,
          files: names.map((name) => ({ path: name, name, size: 10 })) };
        await boot({ [FILES_URL(repo)]: { ok: true, files: [], table: [{ runner: "whisper", word: "large-v3-turbo", ...checkpoint }], ctranslate2: checkpoint } });
        await page.select(repo); await settle();
        const button = node(page.el.repo, { act: "checkpoint", kind: "table", folder });
        const renders = page.el.repo.innerHTML.includes("CTranslate2 · files: 4");
        await fire(button, "click"); await settle();
        const refused = calls().filter(([, path]) => path === "/api/hf/download").length;
        const plan = asked[0][1];
        page.downloads.confirm = async () => true;
        replies["/api/hf/download"] = { ok: true, jobId: "whisper" };
        await fire(button, "click"); await settle();
        const sent = globalThis.__fetchCalls.find((call) => call.path === "/api/hf/download");
        const body = typeof sent?.body === "string" ? JSON.parse(sent.body) : sent?.body;
        return [renders, refused, plan, body?.repo, body?.files.map((file) => [file.name, file.destDir])];
     })()""",
     J([True, 0, "mobiuslabsgmbh/faster-whisper-large-v3-turbo → faster-whisper-large-v3-turbo/mobiuslabsgmbh/default/",
        "mobiuslabsgmbh/faster-whisper-large-v3-turbo",
        [[name, "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default"]
         for name in ("model.bin", "config.json", "tokenizer.json", "vocabulary.json")]]),
     "Whisper: строка ключа table (#441) — подтверждение одной полной папки с автором репозитория. Отказ не создаёт задание"),

    # Issue #228: an NLLB checkpoint is one folder too, <name>/<author>/default, the one its cell reads; a repository that is no whole
    # checkpoint says why and offers nothing.
    ("nllb_download_confirms_the_folder_its_cell_reads", "",
     r"""await (async () => {
        const repo = "facebook/nllb-200-3.3B";
        const folder = "nllb-200-3.3B/facebook/default";
        const names = ["config.json", "tokenizer_config.json", "tokenizer.json", "pytorch_model.bin.index.json",
          "pytorch_model-00001-of-00002.bin", "pytorch_model-00002-of-00002.bin"];
        const checkpoint = { format: "PyTorch", folder, totalSize: 60, files: names.map((name) => ({ path: name, name, size: 10 })) };
        const short = { error: "Not one whole NLLB checkpoint: missing tokenizer_config.json", folder: "nllb-200-1.3B/facebook/default" };
        await boot({ [FILES_URL(repo)]: { ok: true, files: [], table: [{ runner: "translate", word: repo, ...checkpoint }], translate: checkpoint },
                     [FILES_URL("facebook/nllb-200-1.3B")]: { ok: true, files: [],
                       table: [{ runner: "translate", word: "facebook/nllb-200-1.3B", ...short }], translate: short } });
        await page.select(repo); await settle();
        const button = node(page.el.repo, { act: "checkpoint", kind: "table", folder });
        const renders = page.el.repo.innerHTML.includes("PyTorch · files: 6");
        const empty = page.el.repo.innerHTML.includes("hfp-empty");
        answers.push(true);
        replies["/api/hf/download"] = { ok: true, jobId: "nllb" };
        await fire(button, "click"); await settle();
        const sent = globalThis.__fetchCalls.find((call) => call.path === "/api/hf/download");
        const body = typeof sent?.body === "string" ? JSON.parse(sent.body) : sent?.body;
        await page.select("facebook/nllb-200-1.3B"); await settle();
        const refused = page.el.repo.innerHTML;
        return [renders, empty, asked[0][1], body?.repo, body?.files.map((file) => [file.name, file.destDir]),
                refused.includes("missing tokenizer_config.json"), refused.includes('data-act="checkpoint"')];
     })()""",
     J([True, False, "facebook/nllb-200-3.3B → nllb-200-3.3B/facebook/default/", "facebook/nllb-200-3.3B",
        [[name, "nllb-200-3.3B/facebook/default"]
         for name in ("config.json", "tokenizer_config.json", "tokenizer.json", "pytorch_model.bin.index.json",
                      "pytorch_model-00001-of-00002.bin", "pytorch_model-00002-of-00002.bin")],
        True, False]),
     "NLLB: одна папка, которую читает ячейка, с автором репозитория; «нет GGUF» не пишется. Неполный репозиторий говорит почему, кнопки нет"),

    # Issue #441: a repository a package's table lists stands as the rows of /hf's key `table`, and a row's button downloads the folder
    # its runner reads, the one the button names: the two Qwen4 builds of Strata's table (#529) are two rows of one repository. A table
    # that lists files names no format, and the question before the download says the word of the runner's field, never "null"; a file
    # in a folder of the repository lands in the same folder under the build's. A folder no row names downloads nothing.
    ("a_table_row_downloads_the_folder_its_button_names", "",
     r"""await (async () => {
        const repo = "strata-engine/Qwen4-35B-A3B-Strata";
        const parts = ["Qwen4-35B-A3B-PLE-Q4.gguf", "Qwen4-35B-A3B-Loop.safetensors", "tokenizer/tokenizer.json", "tokenizer/tokenizer_config.json",
          "tokenizer/chat_template.jinja", "tokenizer/generation_config.json"];
        const build = (word, file, size) => ({ runner: "strata", word, folder: `Qwen4-35B-A3B-Strata/strata-engine/${word}`, format: null, totalSize: size,
          files: [file, ...parts].map((path) => ({ path, name: path.split("/").pop(), size: 10 })) });
        await boot({ [FILES_URL(repo)]: { ok: true, files: [], table: [build("compact", "Qwen4-35B-A3B-Compact.strata", 24600000000),
          build("balanced", "Qwen4-35B-A3B-Balanced.strata", 32400000000)] } });
        await page.select(repo); await settle();
        answers.push(true);
        replies["/api/hf/download"] = { ok: true, jobId: "qwen4" };
        await fire(node(page.el.repo, { act: "checkpoint", kind: "table", folder: "Qwen4-35B-A3B-Strata/strata-engine/balanced" }), "click"); await settle();
        await fire(node(page.el.repo, { act: "checkpoint", kind: "table", folder: "Qwen4-35B-A3B-Strata/strata-engine/none" }), "click"); await settle();
        const sent = globalThis.__fetchCalls.filter((call) => call.path === "/api/hf/download");
        const body = typeof sent[0]?.body === "string" ? JSON.parse(sent[0].body) : sent[0]?.body;
        return [asked.map((a) => a.slice(0, 2)), sent.length, body?.repo, body?.files.map((file) => [file.name, file.destDir])];
     })()""",
     J([[[" balanced · 30.2\u00a0GB", "strata-engine/Qwen4-35B-A3B-Strata → Qwen4-35B-A3B-Strata/strata-engine/balanced/"]], 1,
        "strata-engine/Qwen4-35B-A3B-Strata",
        [["Qwen4-35B-A3B-Balanced.strata", "Qwen4-35B-A3B-Strata/strata-engine/balanced"],
         ["Qwen4-35B-A3B-PLE-Q4.gguf", "Qwen4-35B-A3B-Strata/strata-engine/balanced"],
         ["Qwen4-35B-A3B-Loop.safetensors", "Qwen4-35B-A3B-Strata/strata-engine/balanced"],
         *[[name, "Qwen4-35B-A3B-Strata/strata-engine/balanced/tokenizer"]
           for name in ("tokenizer.json", "tokenizer_config.json", "chat_template.jinja", "generation_config.json")]]]),
     "строка таблицы (#441): кнопка сборки Qwen4 качает папку, которую называет, — вопрос со словом поля, не «null», файлы папки tokenizer — "
     "в такую же папку под сборкой; папка, которую не называет ни одна строка, не качает ничего"),

    ("checkbox_picks_named_files", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES() }); const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const box = (paths, checked) => { const n = node(e.repo, { act: "pick", paths: JSON.stringify(paths) }); n.checked = checked; return n; };
        await fire(box(["g-Q4_K_M.gguf", "mmproj-g-bf16.gguf", "not-there.gguf"], true), "change");
        const picked = [page.downloads.picks(G), e.dock.hidden, e.dock.innerHTML.includes('<span class="hfp-sel">Selected 2 · 7.2\u00a0GB</span>'), e.repo.innerHTML.includes('data-t="hf-file-check" data-t-id="g-Q4_K_M.gguf" checked')];
        await fire(box(["g-Q4_K_M.gguf"], false), "change"); const unpicked = page.downloads.picks(G);
        await fire(node(e.repo, { act: "bench" }), "change"); const notABox = page.downloads.picks(G);
        page.activeId = null; await fire(box(["g-Q8_0.gguf"], true), "change");
        return [picked, unpicked, notABox, page.downloads.count()]; })()""",
     J([[["g-Q4_K_M.gguf", "mmproj-g-bf16.gguf"], False, True, True], ["mmproj-g-bf16.gguf"], ["mmproj-g-bf16.gguf"], 1]),
     "галочка: выбирает файлы, которые называет (чужих имён нет в списке репозитория — не берёт), док появляется с размером, галочка отмечена; снятая — убирает; не галочка и без выбранного репозитория — ничего"),

    ("a_box_on_a_weight_of_another_format_downloads_it_as_it_is", "",
     r"""await (async () => { const weight = { name: "m-engram-BF16.gguf_file", path: "engram/m-engram-BF16.gguf_file", size: 2 * GB, oid: "a".repeat(64) };
        await boot({ [FILES_URL(G)]: { ...FILES(), otherWeights: [weight], otherFiles: [{ name: "LICENSE", path: "LICENSE", size: 3 }] } });
        const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const box = (paths, checked) => { const n = node(e.repo, { act: "pick", paths: JSON.stringify(paths) }); n.checked = checked; return n; };
        await fire(box(["engram/m-engram-BF16.gguf_file", "LICENSE"], true), "change");
        const picked = [page.downloads.picks(G), e.repo.innerHTML.includes('data-t="hf-file-check" data-t-id="engram/m-engram-BF16.gguf_file" checked')];
        globalThis.__fetchCalls.length = 0; replies["/api/hf/download"] = { ok: true, jobId: "j1" }; replies["/api/hf/download/status?job=j1"] = { ok: true, status: "running", total_bytes: 100, total_bytes_done: 10 };
        await fire(node(e.dock, { act: "download" }), "click");
        return [picked, calls().filter(([m, p]) => m === "POST" && p === "/api/hf/download").map(([, , body]) => body)]; })()""",
     J([[["engram/m-engram-BF16.gguf_file"], True],
        [{"repo": "bartowski/gemma-4-12B-it-GGUF", "files": [{"path": "engram/m-engram-BF16.gguf_file", "name": "m-engram-BF16.gguf_file",
                                                               "size": 2 * 2 ** 30, "destDir": "gemma-4-12B-it-GGUF/bartowski/default"}]}]]),
     "issue #483: галочка на весе другого формата кладёт его в выбор, а прочий файл (LICENSE) — нет; «скачать» шлёт его как есть, "
     "в папку файла без кванта default/ — ту, что раздел называет под таблицей"),

    ("box_takes_nothing_we_have", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q4_K_M.gguf", "g-Q8_0.gguf"],
          localFiles: { "g-Q4_K_M.gguf": { size: 7 * GB, mtime: 1788790379 }, "g-Q8_0.gguf": { size: 12 * GB - 7, mtime: 1788790379 } } } });
        const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const box = (paths, checked) => { const n = node(e.repo, { act: "pick", paths: JSON.stringify(paths) }); n.checked = checked; return n; };
        const html = e.repo.innerHTML, shut = (path) => new RegExp(`data-t-id="${path}"[^>]*disabled`).test(html);
        await fire(box(["g-Q4_K_M.gguf", "g-Q8_0.gguf", "mmproj-g-bf16.gguf"], true), "change"); const ticked = page.downloads.picks(G);
        await fire(box(["g-Q8_0.gguf"], false), "change");
        return [ticked, page.downloads.picks(G), shut("g-Q4_K_M.gguf"), shut("g-Q8_0.gguf"), shut("mmproj-g-bf16.gguf")]; })()""",
     J([["g-Q8_0.gguf", "mmproj-g-bf16.gguf"], ["mmproj-g-bf16.gguf"], True, False, False]),
     "щелчок по файлам: Q4_K_M уже на диске такой же — не берётся, даже если пришло изменение (ящик на нём закрыт); Q8_0 на диске другого размера (⇪) и mmproj, которого нет, берутся; "
     "снятие Q8_0 работает"),

    ("selection_forgets_what_landed", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: [], localFiles: {} } });
        const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const box = (paths, checked) => { const n = node(e.repo, { act: "pick", paths: JSON.stringify(paths) }); n.checked = checked; return n; };
        await fire(box(["g-Q4_K_M.gguf", "mmproj-g-bf16.gguf"], true), "change"); const before = [page.downloads.picks(G), e.dock.hidden];
        replies[LOCAL_URL(G)] = { ok: true, localNames: ["g-Q4_K_M.gguf"], localFiles: { "g-Q4_K_M.gguf": { size: 7 * GB, mtime: 1788790379 } } };
        await page.refreshLocal(G); await settle();
        return [before, page.downloads.picks(G), page.downloads.count(), e.dock.hidden, e.repo.innerHTML.includes('data-t-id="g-Q4_K_M.gguf" disabled')]; })()""",
     J([[["g-Q4_K_M.gguf", "mmproj-g-bf16.gguf"], False], ["mmproj-g-bf16.gguf"], 1, False, True]),
     "выбор сам забывает то, что у нас появилось: Q4_K_M был отмечен, потом пришли сведения, что он на диске такой же — он ушёл из выбора, в доке остался один файл, а ящик закрыт"),

    ("a_verify_that_says_same_closes_the_box", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q8_0.gguf"], localFiles: { "g-Q8_0.gguf": { size: 12 * GB - 7, mtime: 1788790379 } } } });
        const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const box = (paths, checked) => { const n = node(e.repo, { act: "pick", paths: JSON.stringify(paths) }); n.checked = checked; return n; };
        await fire(box(["g-Q8_0.gguf"], true), "change"); const ticked = page.downloads.picks(G);
        page.stateFor(G).verified = { "g-Q8_0.gguf": { state: "same" } }; page.renderRepo();
        return [ticked, page.downloads.picks(G), e.dock.hidden, e.repo.innerHTML.includes('data-t-id="g-Q8_0.gguf" disabled')]; })()""",
     J([["g-Q8_0.gguf"], [], True, True]),
     "Q8_0 на диске другого размера (⇪) отмечен для скачивания; проверка по хэшу сказала «совпадает» — файл у нас такой же: он ушёл из выбора, док пуст, ящик закрыт"),

    ("page_follows_the_servers_downloads", "",
     r"""await (async () => { await boot();
        const armed = timers.map((t) => t.ms);
        replies["/api/hf/download/jobs"] = { ok: true, jobs: [{ jobId: "x1", status: "running", repo: G, title: G, total_files: 2 }] };
        replies["/api/hf/download/status?job=x1"] = { ok: true, status: "running", total_bytes: 100, total_bytes_done: 10, current_idx: 0, total_files: 2, current_file: "a.gguf", file_bytes_total: 50, file_bytes_done: 10 };
        globalThis.__fetchCalls.length = 0; await runTimers();
        return [armed, calls().map(([, path]) => path), page.downloads.jobs.map((j) => [j.jobId, j.repoId, j.totalFiles]), timers.map((t) => t.ms).sort((a, b) => a - b)]; })()""",
     J([[10000], ["/api/hf/download/jobs", "/api/hf/download/status?job=x1"], [["x1", G, 2]], [600, 10000]]),
     "страница сама следит за заданиями сервера: после старта в очереди таймер на 10000 мс; когда он сработал, страница спросила список заданий, "
     "подхватила чужое задание x1 (запущено не с этой страницы) и стала опрашивать его (600 мс); сверка осталась и сама ставит следующую"),

    ("a_refusal_any_change_may_meet_is_said_in_the_page_s_words", "",
     r"""await (async () => { const { sayRefusals } = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href);
        const own = sayRefusals((said) => (said.key === "settingsUnread" ? `words of ${said.params.file}` : ""));
        await boot({}); const said = [];
        for (const reply of [{ __status: 409, ok: false, error: "the caravan did not read", key: "settingsUnread", params: { file: "admin.json" } }, { __status: 409, ok: false, error: "busy" }]) {
          replies["/api/hf/verify"] = reply; await page.verify(G); await settle(); said.push(doc.els.hfToast.textContent); }
        sayRefusals(own); return said; })()""",
     J(["words of admin.json", "busy"]),
     "Н103: страница /hf спрашивает сама, мимо api(), и отказ непрочитанных настроек говорит теми же словами языка; negative: прочий отказ — фразой контроллера"),

    ("silence_and_a_broken_answer_are_said_in_the_page_s_language", "",
     r"""await (async () => { const real = globalThis.fetch, out = {}; await boot(); const e = page.el;
        const answer = (body) => ({ ok: true, status: 200, statusText: "", text: async () => { if (body instanceof Error) throw body; return body; } });
        const ways = [async () => { throw new TypeError("Failed to fetch"); }, async () => ({ ...answer("<html>Bad Gateway</html>"), ok: false, status: 502 }), async () => answer(new TypeError("network error")), async () => answer('{"ok": true, "repos": [')];
        const word = (html) => (html.match(/<div class="hfp-error">([^<]*)<\/div>/) || [])[1] ?? null, toast = async (act) => { if (doc.els.hfToast) doc.els.hfToast.textContent = ""; await act(); await settle(); return doc.els.hfToast?.textContent || ""; };
        try {
          for (const lang of ["ru", "en", "de", "es", "zh", "ar"]) { localStorage.setItem("llamacppAdminLang", lang); const said = [];
            for (const way of ways) { globalThis.fetch = way; e.searchInput.value = "z"; await page.search(); await settle(); const list = word(e.list.innerHTML);
              page.catalog.setResults(REPOS()); page.stateFor(Q).error = ""; await page.select(Q); await settle(); const repo = word(e.repo.innerHTML);
              said.push(list === repo ? list : [list, repo]); }
            e.tokenInput.value = "typed"; said.push(await toast(() => page.saveToken())); out[lang] = said; }
          return out;
        } finally { globalThis.fetch = real; } })()""",
     J({lang: [silent, f"{silent} (502)", cut, cut, cut] for lang, silent, cut in (
         ("ru", "Караван не ответил", "Ответ оборвался"), ("en", "The caravan did not answer", "The answer broke off"),
         ("de", "Die Karawane hat nicht geantwortet", "Die Antwort ist abgebrochen"), ("es", "La caravana no respondió", "La respuesta se cortó"),
         ("zh", "Caravan 没有响应", "响应中断了"), ("ar", "لم تُجب القافلة", "انقطع الرد"))}),
     "#787: Караван не ответил, вместо него ответил шлюз или ответ оборвался — поиск, список файлов и токен говорят это на языке страницы, хотя общего словаря у /hf сначала нет; раньше там стояли «Failed to fetch», "
     "«network error» и «Unexpected token '<'» браузера"),

    ("a_star_the_controller_did_not_keep_goes_back", "",
     r"""await (async () => { const { sayRefusals } = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href);
        const own = sayRefusals((said) => (said.key === "settingsUnread" ? `words of ${said.params.file}` : ""));
        const unread = { __status: 409, error: "the caravan did not read", key: "settingsUnread", params: { file: "admin.json" } };
        const stars = [{ id: "a/first" }, { id: G }, { id: "z/last" }], out = [];
        const star = (id) => fire(node(node(page.el.list, { repo: id }), { act: "star" }), "click");
        const lit = (id) => page.el.list.innerHTML.includes(`class="hfp-star is-on" data-act="star" data-t="hf-star" data-t-id="${id}"`);
        const said = () => { const words = doc.els.hfToast?.textContent || ""; if (doc.els.hfToast) doc.els.hfToast.textContent = ""; return words; };
        await boot({ "/api/hf/favorites": { ok: true, favorites: stars }, [SEARCH("m")]: { ok: true, repos: REPOS() } });
        page.el.searchInput.value = "m"; await page.search(); await settle();
        for (const reply of [unread, { __status: 403, error: "read-only account" }]) for (const id of [Q, G]) {
          replies["/api/hf/favorites"] = reply; await star(id); await settle(); out.push([page.catalog.favoriteIds, lit(id), said()]); }
        // A later press sends the whole list, this one's star with it: its own answer decides for both.
        for (const [id, reply] of [[G, { ok: true }], ["a/first", unread]]) {
          const open = gate("/api/hf/favorites"); await star(id); gates.delete("/api/hf/favorites"); replies["/api/hf/favorites"] = reply; await star(Q); await settle();
          replies["/api/hf/favorites"] = unread; open(); await settle(); out.push([page.catalog.favoriteIds, lit(Q), said()]); }
        sayRefusals(own); return out; })()""",
     J([[["a/first", G, "z/last"], False, "words of admin.json"], [["a/first", G, "z/last"], True, "words of admin.json"],
        [["a/first", G, "z/last"], False, "read-only account"], [["a/first", G, "z/last"], True, "read-only account"],
        [[Q, "a/first", "z/last"], True, "words of admin.json"], [[Q, "a/first", "z/last"], True, "words of admin.json"]]),
     "Н103: Караван не взял избранное — звезда, которую зажгли, гаснет, а которую сняли, горит на прежнем месте списка; страница говорит слова отказа. "
     "Две звезды подряд: вторую Караван взял — список её, с обоими нажатиями; не взял ни одной — список прежний"),

    ("a_token_the_controller_refused_stays_where_it_was", "",
     r"""await (async () => { const { sayRefusals } = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href);
        const own = sayRefusals((said) => (said.key === "settingsUnread" ? `words of ${said.params.file}` : ""));
        const unread = { __status: 409, error: "the caravan did not read", key: "settingsUnread", params: { file: "admin.json" } };
        await boot({ "/api/hf/token": { ok: true, set: true, masked: "the old one" } }); const e = page.el;
        const look = () => [(e.tokenStatus.innerHTML || e.tokenStatus.textContent), e.tokenText.textContent, page.tokenEditing, e.tokenInput.value, doc.els.hfToast?.textContent || ""];
        await fire(e.tokenBtn, "click"); answers = [true]; await fire(e.tokenEdit, "click"); e.tokenInput.value = " typed "; replies["/api/hf/token"] = unread;
        await fire(e.tokenSave, "click"); await settle(); const refusedSave = look();
        replies["/api/hf/token"] = { ok: true, set: true, masked: "the new one" }; await fire(e.tokenSave, "click"); await settle(); const saved = look();
        // The list of the settings in memory is empty meanwhile: read again, it would say that there is no token.
        replies["/api/hf/token"] = () => (globalThis.__fetchCalls.at(-1).method === "POST" ? unread : { ok: true, set: false });
        doc.els.hfToast.textContent = ""; answers = [true]; await fire(e.tokenClear, "click"); await settle(); const refusedClear = look();
        sayRefusals(own); return { refusedSave, saved, refusedClear }; })()""",
     J({"refusedSave": ["⟦active⟧ set", "Set: the old one", True, " typed ", "words of admin.json"], "saved": ["⟦active⟧ set", "Set: the new one", False, "", "words of admin.json"],
        "refusedClear": ["⟦active⟧ set", "Set: the new one", False, "", "words of admin.json"]}),
     "Н103: Караван не взял токен — введённое остаётся в поле, правка открыта, сказаны слова отказа; принял — поле чистое. Не убрал токен — слова отказа, "
     "и страница по-прежнему говорит, что токен есть"),

    ("verify_polls_by_bytes", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q8_0.gguf"], localFiles: {} } }); const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle(); globalThis.__fetchCalls.length = 0;
        replies["/api/hf/verify"] = { ok: true, jobId: "v1" }; replies["/api/hf/verify?job=v1"] = { ok: true, job: { done: false, bytesDone: 50, totalBytes: 200, files: { "g-Q8_0.gguf": { state: "running" } } } };
        await fire(node(e.repo, { act: "verify" }), "click");
        const running = [calls(), page.stateFor(G).verify, page.stateFor(G).verified, timers.map((t) => t.ms), e.repo.innerHTML.includes(" disabled>Verifying… 25%</button>")];
        replies["/api/hf/verify?job=v1"] = { ok: true, job: { done: true, bytesDone: 200, totalBytes: 200, files: { "g-Q8_0.gguf": { state: "ok" } } } }; await runTimers();
        const done = [page.stateFor(G).verify, page.stateFor(G).verified, timers.length, doc.els.hfToast ? doc.els.hfToast.textContent : ""];
        replies["/api/hf/verify?job=v1"] = { ok: true, job: { done: true, error: "hash mismatch", files: {} } }; await page.verify(G); await settle(); const failedJob = doc.els.hfToast.textContent;
        replies["/api/hf/verify?job=v1"] = { ok: false }; await page.verify(G); await settle(); const gone = page.stateFor(G).verify;
        const toasts = [];
        for (const reply of [{ ok: false, error: "busy" }, { ok: false }]) { replies["/api/hf/verify"] = reply; await page.verify(G); await settle(); toasts.push([doc.els.hfToast.textContent, page.stateFor(G).verify]); }
        throws["/api/hf/verify"] = "offline"; await page.verify(G); await settle(); toasts.push([doc.els.hfToast.textContent, page.stateFor(G).verify]);
        return [running, done, failedJob, gone, toasts]; })()""",
     J([[[["POST", "/api/hf/verify", {"repo": G}], ["GET", "/api/hf/verify?job=v1", None]], {"running": True, "pct": 25}, {"g-Q8_0.gguf": {"state": "running"}}, [10000, 700], True],
        [None, {"g-Q8_0.gguf": {"state": "ok"}}, 1, ""], "hash mismatch", None,
        [["busy", None], ["Verification could not start", None], ["The caravan did not answer", None]]]),
     "проверка sha256: запуск, опрос раз в 700 мс с долей по байтам (рядом с ним — вечный таймер сверки списка заданий с сервером, 10000 мс: он остаётся и после прохода), кнопка выключена; итог — по файлам без тоста; ошибка задания — тост; задание пропало — проверка снята; отказ запуска — тост с причиной, без причины и при сбое сети — свой"),

    ("verify_keeps_the_checkpoint_section", "",
     r"""await (async () => { const ST = { format: "BF16", totalSize: 100, files: [{ name: "m.safetensors", path: "m.safetensors", size: 100 }] };
        await boot({ [FILES_URL(G)]: { ...FILES(), files: [], safetensors: ST }, [LOCAL_URL(G)]: { ok: true, localNames: [], localFiles: {}, checkpointFolders: ["BF16"] } });
        const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle(); globalThis.__fetchCalls.length = 0;
        const sum = (over) => ({ files: 2, pending: 0, same: 0, differs: 0, "wrong-size": 0, missing: 0, "size-only": 0, unreadable: 0, ...over });
        const copy = (summary) => ({ folder: "g/x/BF16", files: {}, summary });
        const before = [page.stateFor(G).verifiedCheckpoints, e.repo.innerHTML.includes('data-t="hf-verify"')];
        replies["/api/hf/verify"] = { ok: true, jobId: "v2" };
        replies["/api/hf/verify?job=v2"] = { ok: true, job: { done: false, bytesDone: 1, totalBytes: 4, files: {}, checkpoints: [copy(sum({ same: 1, pending: 1 }))] } };
        await fire(node(e.repo, { act: "verify" }), "click");
        const running = [page.stateFor(G).verifiedCheckpoints.map((c) => c.summary.pending), e.repo.innerHTML.includes("hf-checkpoint-verified")];
        replies["/api/hf/verify?job=v2"] = { ok: true, job: { done: true, bytesDone: 4, totalBytes: 4, files: {}, checkpoints: [copy(sum({ same: 1, missing: 1 }))] } }; await runTimers();
        const done = [page.stateFor(G).verifiedCheckpoints.length, e.repo.innerHTML.includes('data-t="hf-checkpoint-verified"'), e.repo.innerHTML.includes("1 missing")];
        replies["/api/hf/verify?job=v2"] = { ok: true, job: { done: true, bytesDone: 4, totalBytes: 4, files: {} } }; await page.verify(G); await settle();
        return [before, running, done, [page.stateFor(G).verifiedCheckpoints, e.repo.innerHTML.includes("hf-checkpoint-verified")]]; })()""",
     J([[[], True], [[1], False], [1, True, True], [[], False]]),
     "проверка чекпойнта: кнопка проверки есть у репозитория, где на диске только папка чекпойнта; пока копия читается — её счёт хранится, а строки на странице нет; итог — строка со счётом; ответ без секции (старый сервер) — секция пуста и строки нет"),

    ("delete_asks_once_and_takes_every_copy_it_named", "",
     r"""await (async () => { const names = ["g-Q8_0.gguf", "mmproj-g-bf16.gguf"], GC = "/api/models/gc";
        const copy = (path, gb, by = [], reads = []) => ({ path, sizeBytes: gb * GB, referencedBy: by, readBy: reads });
        const disk = (...by) => ({ ok: true, localNames: names, localFiles: { "g-Q8_0.gguf": { size: 12 * GB, copies: [copy("g/x/Q8_0/g-Q8_0.gguf", 12, by), copy("g/y/Q8_0/g-Q8_0.gguf", 12)] },
          "mmproj-g-bf16.gguf": { size: GB, copies: [copy("g/x/Q8_0/mmproj-g-bf16.gguf", 1, ["box:c1"], ["box:c1"])] } } });
        await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: disk() }); const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const press = async (list, pressed, ...said) => { asked = []; answers = pressed; globalThis.__fetchCalls.length = 0; let at = 0; replies[GC] = () => said[at++];
          const held = [], html = page.view.html; page.view.html = (...given) => { const drawn = html.apply(page.view, given), now = bins(drawn); if (now.join() !== (held.at(-1) || []).join()) held.push(now); return drawn; };
          await fire(node(e.repo, { act: "delete", names: JSON.stringify(list) }), "click"); page.view.html = html; return { asked, calls: calls(), held, toast: (doc.els.hfToast || {}).textContent ?? "" }; };
        const gone = { ok: true, deleted: ["a", "b", "c"], freedGb: 25, kept: [], cells: [{ hostId: "box", cellId: "c1" }], stopped: [], strata: [] };
        const nothing = await press([], []), declined = await press(names, [false]), all = await press(names, [true], gone);
        replies[LOCAL_URL(G)] = () => disk(...(calls().some((c) => c[1] === GC) ? ["box:c7"] : []));
        const since = await press(names, [true, false], { __status: 409, error: "the assemblies changed", stale: true }); replies[LOCAL_URL(G)] = disk();
        const some = await press(names, [true, true], { ...gone, ok: false, kept: [{ path: "g/x/Q8_0/g-Q8_0.gguf", error: "Permission denied" }] });
        const refused = await press(names, [true], { __status: 400, error: "not a gguf" }); doc.els.hfToast.textContent = "";
        throws[GC] = "offline"; const offline = await press(names, [true]); delete throws[GC];
        replies[LOCAL_URL(G)] = { ok: true, localNames: [], localFiles: {} }; const none = await press(names, []);
        return [[nothing.asked, nothing.calls], [declined.asked, declined.calls, declined.held], [all.calls, all.held, all.toast], since.asked.map((q) => [q[0], q[4].lines[0], q[4].lines[1]]), some.asked[1], refused.toast,
          [offline.toast, offline.asked.slice(1), offline.calls.map((c) => c[0])], [none.asked, none.calls]]; })()""",
     J([[[], []],
        [[[ASKED, f"{COPIES[0]}\n{COPIES[1]}\n{COPIES[2]}", "Delete", True, {"lines": [f"{NAMED} box:c1. Running ones are stopped first."], "notice": False}]],
         CHECKED, [["busy", "busy"], ["free", "free"]]],
        [[*CHECKED, ["POST", "/api/models/gc", {"files": COPIES, "withCells": ["box:c1"]}], ["GET", LOCAL_G, None]], [["busy", "busy"], ["free", "free"], ["busy", "busy"], ["free", "free"]], "25\u00a0GB freed · Assemblies deleted with the files: 1"],
        [[ASKED, f"{NAMED} box:c1. Running ones are stopped first.", None], [CHANGED, ASKED, f"{NAMED} box:c7 and box:c1. Running ones are stopped first."]],
        ["Not everything was deleted", "", "OK", False,
         {"lines": ["25\u00a0GB freed\nAssemblies deleted with the files: 1", f"{COPIES[0]}\nPermission denied"], "notice": True}],
        "Failed to delete: not a gguf",
        ["", [["The caravan did not answer the deletion", "", "OK", False, {"lines": [UNANSWERED], "notice": True}]], ["GET", "GET", "POST", "POST", "GET", "GET"]],
        [[[CHANGED, "", "OK", False, {"lines": [], "notice": True}]], READ]]),
     "удаление (#762): пустой список — ничего; сначала заново читают диск и список загрузок, корзины этих файлов на это время заняты; один вопрос — опасное окно с путями всех копий и сборками, которые их указывают; "
     "«нет» — ни одного запроса на удаление; «да» — один запрос в дверь страницы «Модели» на все файлы, с названными сборками, потом диск перечитан, итог — тост; "
     "файл назвали после чтения — вопрос снова, с этой сборкой; удалено не всё — сообщение с причиной; отказ — тост; ответа не было — не тост, а окно: удаление могло закончиться, и диск читают ещё раз, когда окно закрыли (#768); "
     "файлов уже нет — сообщение без запроса"),
    ("the_bin_of_a_folder_deletes_the_folder", "",
     r"""await (async () => { const ID = "acme/tiny-build", FOLDER = "tiny-build/acme/compact", GC = "/api/models/gc";
        const table = [{ runner: "strata", word: "compact", folder: FOLDER, format: null, files: [{ path: "compact.strata", name: "compact.strata", size: 3 * GB }], totalSize: 3 * GB }];
        const there = { path: FOLDER, kind: "table", sizeBytes: 3 * GB, files: 14, referencedBy: ["box:c1"], readBy: [] }; let folders = [there];
        const disk = () => ({ ok: true, localNames: [], localFiles: {}, checkpointFolders: [], folders, assemblies: { "box:c1": "day (Studio)" } });
        await boot({ [FILES_URL(ID)]: { ok: true, files: [], table }, [LOCAL_URL(ID)]: disk }); const e = page.el;
        page.catalog.setResults([{ id: ID }]); await page.select(ID); await settle();
        const drawn = () => [...e.repo.innerHTML.matchAll(/data-act="delete" data-names="([^"]*)"/g)].map((m) => JSON.parse(m[1].replaceAll("&quot;", '"')));
        const press = async (pressed, said) => { asked = []; answers = pressed; replies[GC] = said; globalThis.__fetchCalls.length = 0; await fire(node(e.repo, { act: "delete", names: JSON.stringify([FOLDER]) }), "click"); await settle();
          return [asked.map((q) => [q[0], q[1], q[4].lines]), calls().filter((c) => c[1] === GC)]; };
        const before = drawn(), [again] = await press([true, false], () => { folders = [{ ...there, files: 15 }]; return { __status: 409, error: "the assemblies changed", stale: true }; });
        const went = await press([true], () => { folders = []; return { ok: true, deleted: [FOLDER], freedGb: 3, kept: [], cells: [{ hostId: "box", cellId: "c1" }], stopped: [], strata: [] }; });
        return [before, again, went, drawn()]; })()""",
     J([[["tiny-build/acme/compact"]],
        [["Delete the folder “tiny-build/acme/compact” from the disk? It holds 14 files. This cannot be undone. (3.00\u00a0GB)", "", [f"{NAMED} day (Studio)."]],
         [CHANGED, "", ["Delete the folder “tiny-build/acme/compact” from the disk? It holds 15 files. This cannot be undone. (3.00\u00a0GB)", f"{NAMED} day (Studio)."]]],
        [[["Delete the folder “tiny-build/acme/compact” from the disk? It holds 15 files. This cannot be undone. (3.00\u00a0GB)", "", [f"{NAMED} day (Studio)."]]],
         [["POST", "/api/models/gc", {"files": ["tiny-build/acme/compact"], "withCells": ["box:c1"]}]]], []]),
     "корзина папки (issue #772): один вопрос с папкой и сборкой, которая её читает, по имени, а не по отметке «машина:номер»; «да» — один запрос на удаление этой папки той же дверью, что и файлы; папки нет — корзины нет; "
     "вопрос называет папку папкой и говорит, сколько в ней файлов (#787: «Удалить 1 файл модели»), её путь в окне стоит один раз — и тогда, когда список изменился и о папке спросили снова"),
    ("the_bin_of_a_folder_names_the_files_that_lie_in_it", "",
     r"""await (async () => { const ID = "acme/birch", FOLDER = "birch/acme/BF16", GGUF = "birch-BF16.gguf";
        const listing = { ok: true, files: [{ path: GGUF, name: GGUF, kind: "model", quant: "BF16", size: 2 * GB, oid: "" }],
          safetensors: { format: "BF16", files: [{ path: "model.safetensors", name: "model.safetensors", size: 3 * GB }], totalSize: 3 * GB } };
        const copy = { path: `${FOLDER}/${GGUF}`, sizeBytes: 2 * GB, size: 2 * GB, mtime: 1, sha256: null, referencedBy: [], readBy: [] };
        const disk = { ok: true, localNames: [GGUF], localFiles: { [GGUF]: { size: 2 * GB, mtime: 1, path: `/m/${FOLDER}/${GGUF}`, copies: [copy] } }, checkpointFolders: ["BF16"],
          folders: [{ path: FOLDER, kind: "safetensors", sizeBytes: 5 * GB, files: 3, referencedBy: [], readBy: [] }], assemblies: {} };
        await boot({ [FILES_URL(ID)]: listing, [LOCAL_URL(ID)]: disk }); const e = page.el; page.catalog.setResults([{ id: ID }]); await page.select(ID); await settle();
        const press = async (names) => { asked = []; answers = [false]; await fire(node(e.repo, { act: "delete", names: JSON.stringify(names) }), "click"); await settle(); return asked.map((q) => [q[0], q[1], q[4].lines]); };
        const said = [await press([FOLDER]), await press([GGUF])]; copy.referencedBy = ["legacy"]; return [...said, await press([GGUF])]; })()""",
     J([[["Delete the folder “birch/acme/BF16” from the disk? It holds 3 files. This cannot be undone. (5.00\u00a0GB)", "",
          ["Model files that lie in the folder will be deleted with it (1): birch/acme/BF16/birch-BF16.gguf."]]],
        [["Delete 1 model file from the disk? This cannot be undone. (2.00\u00a0GB)", "birch/acme/BF16/birch-BF16.gguf", []]],
        [["The controller's own launch config names some of these files; those cannot be deleted here.", "birch/acme/BF16/birch-BF16.gguf", []]]]),
     "корзина папки, в которой лежит и файл со своей строкой (issue #772): вопрос называет этот файл и вес всей папки; negative: корзина самого файла спрашивает только о нём; "
     "файл собственной настройки контроллера — сообщение с его путём"),
    ("the_bin_of_a_folder_names_a_file_hugging_face_does_not_show", "",
     r"""await (async () => { const ID = "acme/cedar", FOLDER = "cedar/acme/BF16", OWN = "cedar-own-BF16.gguf";
        const listing = { ok: true, files: [], safetensors: { format: "BF16", files: [{ path: "model.safetensors", name: "model.safetensors", size: 3 * GB }], totalSize: 3 * GB } };
        const copy = { path: `${FOLDER}/${OWN}`, sizeBytes: 2 * GB, size: 2 * GB, mtime: 1, sha256: null, referencedBy: [], readBy: [] };
        const disk = { ok: true, localNames: [OWN], localFiles: { [OWN]: { size: 2 * GB, mtime: 1, path: `/m/${FOLDER}/${OWN}`, copies: [copy] } }, checkpointFolders: ["BF16"],
          folders: [{ path: FOLDER, kind: "safetensors", sizeBytes: 5 * GB, referencedBy: [], readBy: [] }], assemblies: {} };
        await boot({ [FILES_URL(ID)]: listing, [LOCAL_URL(ID)]: disk }); const e = page.el; page.catalog.setResults([{ id: ID }]); await page.select(ID); await settle();
        asked = []; answers = [false]; await fire(node(e.repo, { act: "delete", names: JSON.stringify([FOLDER]) }), "click"); await settle();
        return [e.repo.innerHTML.includes(OWN), asked.map((q) => [q[0], q[1], q[4].lines])]; })()""",
     J([False, [["Delete the folder “cedar/acme/BF16” from the disk? This cannot be undone. (5.00\u00a0GB)", "",
                 ["Model files that lie in the folder will be deleted with it (1): cedar/acme/BF16/cedar-own-BF16.gguf."]]]]),
     "чекпойнт и свой GGUF в одной папке (issue #772): Hugging Face этого GGUF не показывает, строки у него на странице нет, а вопрос корзины папки его называет: заново его не скачать; "
     "сколько в папке файлов, контроллер не сказал — вопрос без числа (#787)"),
    ("a_folder_a_download_writes_into_is_not_deleted", "",
     r"""await (async () => { const ID = "acme/tiny-build", FOLDER = "tiny-build/acme/compact", GC = "/api/models/gc", JOBS = "/api/hf/download/jobs";
        const table = [{ runner: "strata", word: "compact", folder: FOLDER, format: null, files: [{ path: "compact.strata", name: "compact.strata", size: 3 * GB }], totalSize: 3 * GB }];
        const there = { path: FOLDER, kind: "table", sizeBytes: 3 * GB, referencedBy: [], readBy: [] }, disk = { ok: true, localNames: [], localFiles: {}, checkpointFolders: [], folders: [there] };
        const writes = (status, folder, jobId = "x1") => { replies[JOBS] = { ok: true, jobs: status === "done" ? [] : [{ jobId, status, repo: ID, title: ID, total_files: 1, filePaths: [`${folder}/compact.strata`] }] };
          replies[`/api/hf/download/status?job=${jobId}`] = { ok: true, status, total_files: 1, filePaths: [`${folder}/compact.strata`], total_bytes: 8, total_bytes_done: 2 }; };
        await boot({ [FILES_URL(ID)]: { ok: true, files: [], table }, [LOCAL_URL(ID)]: disk }); const e = page.el; page.catalog.setResults([{ id: ID }]); await page.select(ID); await settle();
        const shut = () => /<button[^>]*data-act="delete"[^>]*aria-disabled="true"/.test(e.repo.innerHTML);
        const press = async (...pressed) => { asked = []; answers = pressed; (doc.els.hfToast || {}).textContent = ""; globalThis.__fetchCalls.length = 0; const before = shut();
          await fire(node(e.repo, { act: "delete", names: JSON.stringify([FOLDER]) }), "click"); return [before, asked.length, calls().filter(([, path]) => path === GC).length, (doc.els.hfToast || {}).textContent, shut()]; };
        replies[GC] = { ok: true, deleted: [FOLDER], freedGb: 3, kept: [], cells: [], stopped: [], strata: [] };
        writes("running", FOLDER); const unseen = await press(true); const seen = await press(true);
        writes("done", FOLDER); await runTimers(); const ended = await press(false);
        writes("retrying", `${FOLDER}-b`, "x2"); const beside = await press(false); return { unseen, seen, ended, beside }; })()""",
     J({"unseen": [False, 0, 0, LANDING, True], "seen": [True, 0, 0, LANDING, True], "ended": [False, 1, 0, "", False], "beside": [False, 1, 0, "", False]}),
     "в папку идёт загрузка (issue #772): корзина не спрашивает и не удаляет, а говорит почему, и закрыта; загрузку начали не с этой страницы — страница узнаёт о ней при нажатии, до вопроса; "
     "загрузка кончилась — корзина снова спрашивает; загрузка в соседнюю папку, чьё имя начинается так же, не мешает"),
    ("the_keyboard_comes_back_to_the_row_after_a_deletion", "",
     r"""await (async () => { const { Page } = await import("./_js_dom.mjs"), { HfDeletion } = await import(pathToFileURL(process.env.JS_ROOT + "/hf-deletion.js").href), GC = "/api/models/gc";
        const row = (word, bin) => `<div data-t="hf-checkpoint" data-t-id="${word}">${word}<span>${bin ? `<button data-act="delete" data-t="hf-file-delete" data-t-id="m/a/${word}">bin</button>` : ""}<button data-act="checkpoint">get</button></span></div>`;
        const run = async (said, answer, window) => { const small = new Page(""), root = small.body, disk = new Set(["one", "two"]), draw = () => { root.innerHTML = [...["one", "two"].map((word) => row(word, disk.has(word))), "<input>"].join(""); };
          draw(); replies[GC] = answer; const bin = () => root.querySelectorAll('[data-act="delete"]').at(-1), at = () => { const on = small.activeElement; return on === root ? "" : [on.closest("[data-t-id]:not(button)")?.dataset.tId, on.dataset.act].join(" ").trim(); };
          const copies = { repo: () => ({ copiesOf: (name) => [{ path: name, sizeBytes: 1, referencedBy: [], readBy: [] }] }) };
          const deletion = new HfDeletion({ catalog: copies, downloads: { jobs: [], adopt: async () => {} }, confirm: async () => { small.holds = null; window?.(root); return said; },
            refresh: async () => { if (calls().some(([, path]) => path === GC)) disk.delete("two"); draw(); }, drawn: draw, root: () => root, toast: () => {} });
          globalThis.__fetchCalls.length = 0; bin().focus(); await deletion.run("acme/m", ["m/a/two"], bin()); return at(); };
        const gone = { ok: true, deleted: ["m/a/two"], freedGb: 1, kept: [], cells: [], stopped: [], strata: [] };
        return [await run(false, gone), await run(true, gone), await run(false, gone, (root) => root.querySelector("input").focus())]; })()""",
     J(["two delete", "two checkpoint", ""]),
     "клавиатура после окна удаления (issue #772): «нет» — она снова на корзине этой строки; удалили, корзины больше нет — на том, что ещё есть в строке; "
     "человек сам ушёл в другое поле — страница клавиатуру не отбирает"),

    ("a_deletion_under_way_holds_its_bins_through_every_drawing", "",
     r"""await (async () => { const names = ["g-Q8_0.gguf"], GC = "/api/models/gc", copies = [{ path: "g/x/Q8_0/g-Q8_0.gguf", sizeBytes: 12 * GB, referencedBy: [], readBy: [] }];
        const disk = { ok: true, localNames: ["g-Q8_0.gguf", "mmproj-g-bf16.gguf"], localFiles: { "g-Q8_0.gguf": { size: 12 * GB, copies }, "mmproj-g-bf16.gguf": { size: 1, copies: [] } } };
        await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: disk }); const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const bin = () => node(e.repo, { act: "delete", names: JSON.stringify(names) }), now = () => [bins(e.repo.innerHTML), asked.length];
        const before = now(); replies[GC] = { ok: true, deleted: ["a"], freedGb: 12, kept: [], cells: [], stopped: [], strata: [] }; answers = [true]; const open = gate(GC);
        await fire(bin(), "click"); const under = now(); await fire(node(e.repo, { act: "star" }), "click"); const drawnAgain = now(); await fire(bin(), "click"); const pressedAgain = now();
        replies[LOCAL_URL(G)] = { ok: true, localNames: ["mmproj-g-bf16.gguf"], localFiles: { "mmproj-g-bf16.gguf": { size: 1, copies: [] } } }; open(); await settle();
        const after = now(), sent = calls().filter(([, path]) => path === GC).length; replies[LOCAL_URL(G)] = disk; await page.refreshLocal(G); await settle(); throws[GC] = "offline"; answers = [true]; await fire(bin(), "click");
        return { before, under, drawnAgain, pressedAgain, after, sent, failed: now() }; })()""",
     J({"before": [["free", "free"], 0], "under": [["busy", "free"], 1], "drawnAgain": [["busy", "free"], 1], "pressedAgain": [["busy", "free"], 1], "after": [["free"], 1], "sent": 1,
        "failed": [["free", "free"], 3]}),
     "идёт удаление (issue #772): корзина файла закрыта и с меткой работы, и остаётся такой, когда страница перерисовалась (нажали звезду); второе нажатие ничего не спрашивает и "
     "не шлёт; корзина соседнего файла свободна; файл удалён — строки с корзиной нет; ответа нет — об этом говорит окно, и корзина снова свободна"),
    ("delete_asks_in_the_language_the_page_speaks_now", "",
     r"""await (async () => { const names = ["g-Q8_0.gguf"], copies = [{ path: "g/Q8_0/g-Q8_0.gguf", sizeBytes: 12 * GB, referencedBy: [], readBy: [] }];
        await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: names, localFiles: { "g-Q8_0.gguf": { size: 12 * GB, copies } } } }); page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const press = async (code) => { localStorage.setItem("llamacppAdminLang", code); asked = []; await page.deletion.run(G, names); return [asked[0][0], asked[0][2]]; };
        return [await press("de"), await press("ru"), await press("en")]; })()""",
     J([["1 Modelldatei von der Festplatte löschen? Dies kann nicht rückgängig gemacht werden. (12.0\u00a0GB)", "Löschen"],
        ["Удалить 1 файл модели с диска? Это необратимо. (12.0\u00a0ГБ)", "Удалить"],
        ["Delete 1 model file from the disk? This cannot be undone. (12.0\u00a0GB)", "Delete"]]),
     "вопрос удаления — на языке, на котором страница говорит сейчас: общего словаря она до первого нажатия не читала, а тур меняет язык без перезагрузки"),

    ("two_files_of_one_name_are_two_files_to_every_press", "",
     r"""await (async () => { const GC = "/api/models/gc", FRESH = "/api/models/freshness", STAGED = "/api/models/staged/download", VERIFY = "/api/hf/verify", LAND = "g/bartowski";
        const row = (variant, size) => ({ kind: "model", quant: "", size, oid: variant, variant, name: "unet.gguf", path: `${variant}/unet.gguf`, date: "2026-07-27T00:00:00Z" });
        const copy = (folder, size, sha256 = null) => ({ path: `${LAND}/${folder}/unet.gguf`, sizeBytes: 57, size, mtime: 1788790379, sha256, referencedBy: [], readBy: [] });
        const disk = (...copies) => ({ ok: true, localNames: copies.length ? ["unet.gguf"] : [], localFiles: copies.length ? { "unet.gguf": { size: copies[0].size, mtime: 1788790379, copies } } : {} });
        const at = async (sizes, local) => { reset(); await boot({ [FILES_URL(G)]: { ok: true, files: [row("full", sizes[0]), row("small", sizes[1])] }, [LOCAL_URL(G)]: local }); page.catalog.setResults(REPOS()); await page.select(G); await settle(); globalThis.__fetchCalls.length = 0; };
        await at([12 * GB, 12 * GB], disk(copy("full", 12 * GB), copy("small", 12 * GB)));
        replies[GC] = { ok: true, deleted: ["x"], freedGb: 12, kept: [], cells: [], stopped: [], strata: [] }; answers = [true]; asked = [];
        await fire(node(page.el.repo, { act: "delete", names: JSON.stringify(["small/unet.gguf"]) }), "click"); await settle();
        const deleted = [asked[0][1], calls().filter(([, path]) => path === GC).map(([, , body]) => body.files)];
        await at([12 * GB, 12 * GB], disk(copy("full", 11 * GB), copy("small", 11 * GB)));
        const fresh = (variant) => ({ state: "size", remoteSize: 12 * GB, name: "unet.gguf", remotePath: `${variant}/unet.gguf`, repo: G });
        replies[FRESH] = { ok: true, watch: { keepPrev: true }, repos: { [G]: { files: { [`${LAND}/full/unet.gguf`]: fresh("full"), [`${LAND}/small/unet.gguf`]: fresh("small") } } } }; replies[STAGED] = { ok: true, jobId: "s" }; answers = [true];
        await fire(node(page.el.repo, { act: "fetch-new", paths: JSON.stringify(["small/unet.gguf"]) }), "click");
        const fetched = calls().filter(([, path]) => path === STAGED).map(([, , body]) => body.file);
        await at([12 * GB, 12 * GB], disk(copy("default", 12 * GB))); const says = () => [...page.el.repo.innerHTML.matchAll(/<span class="hfp-fresh ([\w-]+)/g)].map((m) => m[1]);
        const before = says(); replies[VERIFY] = { ok: true, jobId: "v1" }; replies[`${VERIFY}?job=v1`] = { ok: true, job: { done: true, files: { "small/unet.gguf": { state: "same" } }, checkpoints: [], totalBytes: 1, bytesDone: 1 } };
        replies[LOCAL_URL(G)] = disk(copy("default", 12 * GB, "small")); await fire(node(page.el.repo, { act: "verify" }), "click"); await settle(); const after = says();
        page.downloads.toggle(G, page.catalog.repo(G).files, true); const plan = page.downloads.plan((repo, file, dir) => page.catalog.repo(repo).writesOver(file, dir));
        return { deleted, fetched, before, after, dirs: plan.groups[0].dirs.map((d) => d.dir), over: plan.overwrite }; })()""",
     J({"deleted": ["g/bartowski/small/unet.gguf", [["g/bartowski/small/unet.gguf"]]], "fetched": ["g/bartowski/small/unet.gguf"],
        "before": ["is-unknown", "is-unknown"], "after": ["is-same"], "dirs": ["gemma-4-12B-it-GGUF/bartowski/full"], "over": []}),
     "два файла с одним именем (issue #772): корзина одного удаляет только его копию; «обновить» одного шлёт его ключ отчёта, а не ключ соседа; "
     "«Проверить» прочла старую копию — диск перечитан, и «совпадает» стоит только у того файла, чья это копия; его из выбора страница снимает, второй идёт в свою папку, и поверх старой копии ничего не ляжет"),

    ("fetch_new_asks_then_posts_the_staged_download", "",
     r"""await (async () => { const FRESH = "/api/models/freshness", STAGED = "/api/models/staged/download";
         const K8 = "gemma-4-12B-it-GGUF/bartowski/Q8_0/g-Q8_0.gguf", K4 = "gemma-4-12B-it-GGUF/bartowski/Q4_K_M/g-Q4_K_M.gguf";
         const report = (keepPrev) => ({ ok: true, watch: { keepPrev }, repos: { [G]: { files: {
           [K8]: { state: "size", remoteSize: 12 * GB, name: "g-Q8_0.gguf", repo: G }, [K4]: { state: "size", remoteSize: 7 * GB, name: "g-Q4_K_M.gguf", repo: G } } } } });
         await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q8_0.gguf"], localFiles: { "g-Q8_0.gguf": { size: 12 * GB - 5, mtime: 1788790379 } } },
           [FRESH]: report(true), [STAGED]: { ok: true, jobId: "s1" } });
         const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle(); globalThis.__fetchCalls.length = 0;
         const btn = (paths) => node(e.repo, { act: "fetch-new", paths: JSON.stringify(paths) });
         await fire(btn([]), "click"); const empty = [asked.length, calls().length];
         answers = [false]; await fire(btn(["g-Q8_0.gguf"]), "click"); const declined = [asked[0], calls().map(([m, p]) => `${m} ${p}`)];
         asked = []; answers = [true]; globalThis.__fetchCalls.length = 0; await fire(btn(["g-Q8_0.gguf"]), "click");
         const accepted = calls();
         replies[STAGED] = { ok: false, error: "busy" }; answers = [true]; await fire(btn(["g-Q8_0.gguf"]), "click");
         const refused = [doc.els.hfToast.textContent, fetchButtons()];
         replies[FRESH] = report(false); replies[STAGED] = { ok: true, jobId: "s2" }; asked = []; answers = [true]; globalThis.__fetchCalls.length = 0;
         await fire(btn(["g-Q8_0.gguf", "g-Q4_K_M.gguf"]), "click");
         const many = [asked[0], calls().filter(([m]) => m === "POST").map(([, , body]) => body)];
         replies[FRESH] = { ok: true, watch: { keepPrev: false }, repos: {} };
         replies[STAGED] = { ok: false, error: "g-Q8_0.gguf: not in the last freshness report — run a check first" };
         asked = []; answers = [true]; globalThis.__fetchCalls.length = 0;
         await fire(btn(["g-Q8_0.gguf"]), "click");
         const unreported = [asked[0][1].includes("(12.0\u00a0GB)"), calls().filter(([m]) => m === "POST").map(([, , body]) => body), doc.els.hfToast.textContent];
         return [empty, declined, accepted, refused, many, unreported]; })()""",
     J([[0, 0],
        [["Download the new build?", "g-Q8_0.gguf will be downloaded from Hugging Face (12.0\u00a0GB) over the file on this disk.\n\nThe current build is kept as the previous one, so it can be put back.", "fetch new", False],
         ["GET /api/models/freshness"]],
        [["GET", "/api/models/freshness", None], ["POST", "/api/models/staged/download", {"file": "gemma-4-12B-it-GGUF/bartowski/Q8_0/g-Q8_0.gguf"}], ["GET", "/api/hf/download/status?job=s1", None], ["GET", "/api/hf/download/jobs", None]],
        ["busy", {"g-Q8_0.gguf": "fetch new"}],
        [["Download the new build?", "g-Q8_0.gguf will be downloaded from Hugging Face (12.0\u00a0GB) over the file on this disk.\n\nThe current build is not kept: once the new one arrives, it cannot be put back.\nThis row has 2 files; all of them are fetched.", "fetch new", True],
         [{"file": "gemma-4-12B-it-GGUF/bartowski/Q8_0/g-Q8_0.gguf"}, {"file": "gemma-4-12B-it-GGUF/bartowski/Q4_K_M/g-Q4_K_M.gguf"}]],
        [True, [{"file": "g-Q8_0.gguf"}], "g-Q8_0.gguf: not in the last freshness report — run a check first"]]),
      "«fetch new» на /hf (issue #266): пустой список — ничего; вопрос тот же, что на /models, размер — из сведений репозитория (хранит прежнюю — не опасный, не хранит — опасный), «нет» — только чтение отчёта, ни одной посылки; посылка идёт ключом отчёта сторожа (путь на диске, не путь на HF), принято — док спрашивает о задании по номеру из ответа; отказ — тост, кнопка свободна; строка из двух файлов — вопрос называет оба и качает оба; отчёт файла не знает — посылка его путём, сервер отказывает своими словами, тост"),

    # Issue #787: the pressed button alone said «starting…», and any drawing put a free one in its place while the caravan was still being asked.
    ("fetch_new_stays_busy_whatever_draws_the_page", "",
     r"""await (async () => { const FRESH = "/api/models/freshness", STAGED = "/api/models/staged/download", JOBS = "/api/hf/download/jobs", OTHER = "someone/other-GGUF";
         const K8 = "gemma-4-12B-it-GGUF/bartowski/Q8_0/g-Q8_0.gguf", K4 = "gemma-4-12B-it-GGUF/bartowski/Q4_K_M/g-Q4_K_M.gguf", STATUS = (job) => `/api/hf/download/status?job=${job}`;
         const row = (name) => ({ state: "size", remoteSize: GB, name, repo: G }), copy = (path) => ({ path, size: 5, sizeBytes: 5, mtime: 1788790379, sha256: null, referencedBy: [], readBy: [] });
         const local = { "g-Q8_0.gguf": { size: 5, mtime: 1788790379, copies: [copy(K8)] }, "g-Q4_K_M.gguf": { size: 5, mtime: 1788790379, copies: [copy(K4)] } };
         await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: Object.keys(local), localFiles: local }, [FRESH]: { ok: true, watch: { keepPrev: true }, repos: { [G]: { files: { [K8]: row("g-Q8_0.gguf"), [K4]: row("g-Q4_K_M.gguf") } } } },
           [FILES_URL(OTHER)]: FILES(), [LOCAL_URL(OTHER)]: { ok: true, localNames: Object.keys(local), localFiles: local }, [STAGED]: { ok: true, jobId: "s1" },
           [STATUS("s1")]: { ok: true, status: "running", filePaths: [K8], total_bytes: 100, total_bytes_done: 40, total_files: 1 } });
         page.catalog.setResults(REPOS()); await page.select(G); await settle(); globalThis.__fetchCalls.length = 0;
         const press = (...paths) => fire(node(page.el.repo, { act: "fetch-new", paths: JSON.stringify(paths) }), "click"), dock = () => page.downloads.jobs.map((job) => [job.jobId, job.title, job.state]);
         const buttons = fetchButtons, before = buttons(); answers = [true, true]; const go = gate(STAGED); await press("g-Q8_0.gguf"); const pressed = buttons();
         page.renderRepo(); page.downloads.changed(); const drawn = buttons(); await press("g-Q8_0.gguf"); const twice = [asked.length, calls().filter(([m]) => m === "POST").length];
         await page.select(OTHER); await settle(); const another = buttons(); await page.select(G); await settle(); const back = buttons();
         throws[JOBS] = "offline"; go(); await settle(); const accepted = [dock(), page.el.dock.innerHTML.includes('data-t-id="s1"'), buttons()];
         replies[STATUS("s1")] = { ok: true, status: "error", error: "no room" }; await runTimers(); const failed = [dock(), buttons()];
         replies[STAGED] = { ok: false, error: "busy" }; answers = [true]; await press("g-Q4_K_M.gguf"); const refused = [doc.els.hfToast.textContent, buttons()];
         return { before, pressed, drawn, twice, another, back, accepted, failed, refused }; })()""",
     J({"before": {"g-Q4_K_M.gguf": "fetch new", "g-Q8_0.gguf": "fetch new"}, "pressed": {"g-Q4_K_M.gguf": "fetch new", "g-Q8_0.gguf": "starting… (off)"},
        "drawn": {"g-Q4_K_M.gguf": "fetch new", "g-Q8_0.gguf": "starting… (off)"}, "twice": [1, 1], "another": {"g-Q4_K_M.gguf": "fetch new", "g-Q8_0.gguf": "fetch new"},
        "back": {"g-Q4_K_M.gguf": "fetch new", "g-Q8_0.gguf": "starting… (off)"},
        "accepted": [[["s1", "bartowski/gemma-4-12B-it-GGUF", "running"]], True, {"g-Q4_K_M.gguf": "fetch new"}],
        "failed": [[["s1", "bartowski/gemma-4-12B-it-GGUF", "error"]], {"g-Q4_K_M.gguf": "fetch new", "g-Q8_0.gguf": "fetch new"}],
        "refused": ["busy", {"g-Q4_K_M.gguf": "fetch new", "g-Q8_0.gguf": "fetch new"}]}),
     "Б17 (#787): «Запуск…» держит страница, а не нажатая кнопка. Её перерисовали, пока Караван отвечает, — кнопка той же строки закрыта и говорит «Запуск…», соседняя свободна; второе нажатие ничего не "
     "спрашивает и не шлёт; ушли в другой репозиторий с файлом того же имени — там кнопка свободна, вернулись — закрыта. Караван ответил — задание стоит в доке сразу, по номеру из ответа, "
     "хотя список заданий не прочитан, и пока оно качает, кнопки у файла нет, как на /models. Задание кончилось ошибкой или Караван отказал — кнопка снова свободна"),

    ("fetch_new_and_unread_settings", "",
     r"""await (async () => { const FRESH = "/api/models/freshness", STAGED = "/api/models/staged/download";
         await boot({ [FILES_URL(G)]: FILES(), [LOCAL_URL(G)]: { ok: true, localNames: ["g-Q8_0.gguf"], localFiles: { "g-Q8_0.gguf": { size: 12 * GB - 5, mtime: 1788790379 } } },
           [FRESH]: { ok: true, watch: { keepPrev: true }, repos: {} }, [STAGED]: { error: "in English", key: "settingsUnread", params: { file: "admin.json", why: "the file is empty" } } });
         const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle(); globalThis.__fetchCalls.length = 0;
         answers = [true]; await fire(node(e.repo, { act: "fetch-new", paths: JSON.stringify(["g-Q8_0.gguf", "g-Q4_K_M.gguf"]) }), "click");
         return [doc.els.hfToast?.textContent || "", fetchButtons(), page.downloads.jobs.length, calls().map(([m, p]) => `${m} ${p}`)]; })()""",
     J(["The caravan did not read its settings file admin.json: the file is empty. Nothing was changed. Repair the file and restart the caravan, or load the settings from a file on the System page.",
        {"g-Q8_0.gguf": "fetch new"}, 0, ["GET /api/models/freshness", "POST /api/models/staged/download"]]),
      "Н103: в отказе о непрочитанных настройках нет поля `ok`. Страница не принимает его за согласие: говорит слова, отпускает кнопку, задания в док не ставит и второй файл не просит"),

    ("token_popover", "",
     r"""await (async () => { await boot(); const e = page.el;
        const look = () => [(e.tokenStatus.innerHTML || e.tokenStatus.textContent), e.tokenText.textContent, e.tokenPop.hidden, e.tokenBtn.attrs["aria-expanded"], e.tokenInput.hidden, e.tokenSave.hidden, e.tokenEdit.hidden, e.tokenClear.hidden];
        const start = look(); await fire(e.tokenBtn, "click"); const opened = look();
        answers = [false]; await fire(e.tokenEdit, "click"); const declinedEdit = [asked.pop(), page.tokenEditing];
        answers = [true]; await fire(e.tokenEdit, "click"); const editing = [look(), e.tokenInput.focused];
        e.tokenInput.value = "  hf_example_value  "; replies["/api/hf/token"] = { ok: true, set: true, masked: "hf_…alue" };
        globalThis.__fetchCalls.length = 0; await fire(e.tokenSave, "click"); const saved = [calls(), look(), e.tokenInput.value, e.tokenSave.disabled];
        answers = [true]; await fire(e.tokenEdit, "click"); e.tokenInput.value = "abc"; const esc = await fire(e.tokenInput, "keydown", { key: "Escape" });
        const escaped = [page.tokenEditing, e.tokenInput.value, e.tokenPop.hidden, esc.stopped];
        answers = [true]; await fire(e.tokenEdit, "click"); e.tokenInput.value = " hf_second "; globalThis.__fetchCalls.length = 0; await fire(e.tokenInput, "keydown", { key: "Enter" }); const entered = calls();
        await fire(node(e.tokenPop, {}), "click"); const insideStays = e.tokenPop.hidden;
        const overlay = mkEl(); overlay.className = "hf-confirm-overlay"; await fire(node(overlay, {}), "click"); const overlayStays = e.tokenPop.hidden;
        await fire(node(null, {}), "click"); const outsideCloses = [e.tokenPop.hidden, page.tokenEditing];
        await fire(e.tokenBtn, "click"); await fire(node(null, {}), "keydown", { key: "Escape" }); const escCloses = e.tokenPop.hidden;
        answers = [false]; globalThis.__fetchCalls.length = 0; await fire(e.tokenClear, "click"); const clearDeclined = [asked.pop(), calls().length];
        answers = [true]; replies["/api/hf/token"] = { ok: true, set: false }; await fire(e.tokenClear, "click"); const cleared = [calls(), look()];
        answers = [true]; await page.editToken(); throws["/api/hf/token"] = "offline"; e.tokenInput.value = "x"; await page.saveToken(); const failedSave = [page.tokenEditing, doc.els.hfToast.textContent, e.tokenSave.disabled];
        return { start, opened, declinedEdit, editing, saved, escaped, entered, insideStays, overlayStays, outsideCloses, escCloses, clearDeclined, cleared, failedSave }; })()""",
     J({"start": TOKEN_OFF + [True, "false", True, True, False, True], "opened": TOKEN_OFF + [False, "true", True, True, False, True],
        "declinedEdit": [["Change HF token?", "", "Change", False], False], "editing": [TOKEN_OFF + [False, "true", False, False, True, True], 1],
        "saved": [[["POST", "/api/hf/token", {"token": "hf_example_value"}]], ["⟦active⟧ set", "Set: hf_…alue", False, "true", True, True, False, False], "", False],
        "escaped": [False, "", False, True], "entered": [["POST", "/api/hf/token", {"token": "hf_second"}]],
        "insideStays": False, "overlayStays": False, "outsideCloses": [True, False], "escCloses": True,
        "clearDeclined": [["Clear HF token?", "", "Clear", True], 0],
        "cleared": [[["POST", "/api/hf/token", {"token": ""}], ["GET", "/api/hf/token", None]], TOKEN_OFF + [True, "false", True, True, False, True]],
        "failedSave": [True, "The caravan did not answer", False]}),
     "токен: статус и поповер; «изменить» только после вопроса, поле с фокусом; сохранение обрезает пробелы, показывает маску с сервера и чистит поле; Esc в поле отменяет правку, не закрывая поповер; Enter сохраняет; клик внутри и в окне вопроса не закрывает, снаружи и Esc — закрывают; «очистить» после опасного вопроса и перечитывает; сбой сохранения — тост, правка остаётся"),

    ("disk_card_by_state_and_room", "",
     r"""await (async () => { await boot(); const e = page.el; const GIB = 1073741824;
        const set = (state, freeGb) => { replies["/api/model-stores"] = { stores: [{ id: "local", builtin: true, path: "/models", state, free: freeGb * GIB, total: 1800 * GIB }] }; };
        const look = () => [e.diskCard.hidden, e.diskCard.innerHTML, page.downloads.fit(0).known];
        const out = [look()];
        set("low-space", 49); await page.refreshDisk(); out.push(look());
        set("missing", 0); await page.refreshDisk(); out.push(look());
        throws["/api/model-stores"] = "offline"; await page.refreshDisk(); out.push(look());
        delete throws["/api/model-stores"]; globalThis.__fetchCalls.length = 0; intervals[0][1](); await settle(); out.push(calls().map(([, p]) => p));
        return out; })()""",
     J([[False, CARD_OK, True],
        [False, CARD_LOW, True],
        [False, CARD_MISSING, False],
        [True, CARD_MISSING, False],
        ["/api/model-stores"]]),
     "карта диска как на /models (issue #25): имя, свободно и всего, полоса и процент заполнения; low-space — янтарная полоса и слово состояния; "
     "missing — слово без цифр (не измерено — не рисуем, даже если числа пришли), место для загрузок неизвестно; сбой — карта скрыта; таймер перечитывает /api/model-stores"),

    ("header_version_user_language", "",
     r"""await (async () => { localStorage.setItem("llamacppAdminLang", "ru");
        await boot({ "/health": { ok: true, version: "1.3.350", commit: "abc1234" }, "/api/auth/me": { enabled: true, authenticated: true, user: "operator", role: "viewer" } });
        const $ = (id) => doc.els[id];
        const version = [$("projectGitBranch").textContent, $("projectGitBranch").title]; const user = [$("userChip").hidden, $("userChipName").textContent];
        const ub = await fire($("userChipBtn"), "click"); const menuOpen = [$("userMenu").hidden, $("userChipBtn").attrs["aria-expanded"], ub.stopped];
        await fire(node(null, {}), "click"); const menuClosed = [$("userMenu").hidden, $("userChipBtn").attrs["aria-expanded"]];
        const lang = [$("langTriggerEmoji").textContent, $("langTriggerCode").textContent, $("langTrigger").attrs["aria-label"], ($("langMenu").innerHTML.match(/class="lang-option/g) || []).length,
          $("langMenu").innerHTML.includes('<li class="lang-option selected" role="option" data-lang="ru" aria-selected="true"><span class="lang-emoji" aria-hidden="true">🪆</span><span class="lang-name">Русский</span></li>'),
          $("langMenu").innerHTML.includes('<li class="lang-option" role="option" data-lang="de" aria-selected="false"><span class="lang-emoji" aria-hidden="true">🥨</span><span class="lang-name">Deutsch</span></li>'),
          $("langMenu").innerHTML.includes("<svg")];
        await fire($("langTrigger"), "click"); const langOpen = [$("langMenu").hidden, $("langTrigger").attrs["aria-expanded"]];
        const option = node($("langMenu"), { lang: "de" }); option.className = "lang-option"; await fire(node(option, {}), "click"); const picked = [localStorage.getItem("llamacppAdminLang"), reloads, $("langMenu").hidden];
        await fire(node(null, {}), "click"); const langClosed = $("langMenu").hidden;
        globalThis.__fetchCalls.length = 0; await fire($("userMenuLogout"), "click"); const loggedOut = [calls(), globalThis.location.href];
        reset(); await boot({ "/api/auth/me": { enabled: true, authenticated: false } });
        return [version, user, menuOpen, menuClosed, lang, langOpen, picked, langClosed, loggedOut, doc.els.userChip.hidden]; })()""",
     J([["v1.3.350", "lama-caravan v1.3.350 @ abc1234"], [False, "operator · viewer"], [False, "true", True], [True, "false"],
        ["", "RU", "Язык интерфейса", 6, True, True, False], [False, "true"], ["de", 1, True], True,
        [[["POST", "/api/auth/logout", {}]], "/login"], True]),
     "шапка: версия и коммит; пользователь с ролью, меню открывается и закрывается кликом снаружи; выход — POST и на /login; язык: шесть вариантов, текущий выбран, выбор сохраняется для всего приложения и перезагружает страницу; без входа — чип скрыт"),

    ("frontier_panel", "",
     r"""await (async () => { await boot(); const e = page.el; const state = () => [page.frontierOpen, e.frontier.hidden, page.frontierFor];
        await fire(node(e.listHead, { act: "frontier" }), "click"); const opened = [...state(), e.frontier.innerHTML.includes('data-t="hf-frontier-refresh"'), e.frontier.innerHTML.includes("is-own")];
        await fire(node(e.frontier, {}), "click"); const inside = page.frontierOpen;
        await fire(node(e.listHead, { act: "frontier" }), "click"); const opener = page.frontierOpen;
        await fire(node(null, {}), "click"); const outside = [...state(), e.frontier.innerHTML];
        page.openFrontier(G); await fire(node(null, {}), "keydown", { key: "Escape" }); const escaped = state();
        page.openFrontier(null); await fire(node(e.frontier, { act: "frontier-close" }), "click"); const closedByButton = state();
        page.openFrontier(null); globalThis.__fetchCalls.length = 0; replies["/api/hf/reference-models?force=1"] = { ok: true, source: "aa", models: FRONTIER().slice(0, 2) };
        const openRefresh = gate("/api/hf/reference-models?force=1"); await fire(node(e.frontier, { act: "frontier-refresh" }), "click");
        const refreshing = [page.bench.frontier, e.frontier.innerHTML.includes("Loading data from Artificial Analysis…"), calls().map(([, p]) => p)];
        openRefresh(); await settle(); const refreshed = [page.bench.frontierModels().length, e.frontier.innerHTML.includes("built-in snapshot"), e.frontier.hidden];
        page.closeFrontier(); page.bench.frontier = null; globalThis.__fetchCalls.length = 0; page.openFrontier(null); await settle(); const lazy = calls().map(([, p]) => p);
        return [opened, inside, opener, outside, escaped, closedByButton, refreshing, refreshed, lazy]; })()""",
     J([[True, False, None, True, False], True, True, [False, True, None, ""], [False, True, None], [False, True, None],
        [None, True, ["/api/hf/reference-models?force=1"]], [2, False, False], ["/api/hf/reference-models"]]),
     "фронтир: открывается из шапки списка; клик внутри и по самой кнопке не закрывает; снаружи, Esc и ✕ — закрывают и чистят; обновление — сразу «загружаю», запрос с force=1, новый источник без пометки снимка; не загруженный — грузится при открытии"),

    ("dock_controls_reach_downloads", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES() }); const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const pick = async () => { const n = node(e.repo, { act: "pick", paths: JSON.stringify(["g-Q4_K_M.gguf"]) }); n.checked = true; await fire(n, "change"); };
        const click = (data) => fire(node(e.dock, data), "click"); const d = page.downloads;
        await pick(); await click({ act: "sel-details" }); const details = [d.detailsOpen, e.dock.innerHTML.includes('data-t="hf-selection-plan"')]; await click({ act: "sel-details" }); details.push(d.detailsOpen);
        await click({ act: "sel-remove", repo: G, path: "g-Q4_K_M.gguf" }); const removed = [d.count(), e.dock.hidden];
        await pick(); await click({ act: "sel-clear" }); const cleared = d.count();
        await pick(); globalThis.__fetchCalls.length = 0; replies["/api/hf/download"] = { ok: true, jobId: "j1" }; replies["/api/hf/download/status?job=j1"] = { ok: true, status: "running", total_bytes: 100, total_bytes_done: 10 };
        await click({ act: "download" }); const started = [calls().map(([m, p]) => `${m} ${p}`), d.jobsOpen, d.count(), e.dock.innerHTML.includes('data-t="hf-download-job" data-t-id="j1"')];
        await click({ act: "jobs" }); const jobsClosed = [d.jobsOpen, e.dock.innerHTML.includes('data-t="hf-downloads"')]; await click({ act: "jobs" });
        globalThis.__fetchCalls.length = 0; await click({ act: "job-cancel", uid: "dlj1" }); const cancel = calls();
        d.addJob({ jobId: "j9", state: "error", error: "x" }); await click({ act: "job-dismiss", uid: "dlj2" }); const dismissed = d.jobs.map((j) => j.jobId);
        globalThis.__fetchCalls.length = 0; replies["/api/hf/download/resume"] = { ok: false, error: "no manifest" };
        await click({ act: "resume", dest: "gemma-4-12B-it-GGUF/bartowski/Q4_K_M", name: "g-Q4_K_M.gguf" }); const resume = [calls(), doc.els.hfToast.textContent];
        const toDelete = []; const realDiscard = d.discard; d.discard = (...a) => toDelete.push(a); await click({ act: "discard", dest: "m/a/Q4", name: "x.gguf" }); d.discard = realDiscard;
        globalThis.__fetchCalls.length = 0; await click({}); await click({ act: "unknown" });
        return [details, removed, cleared, started, jobsClosed, cancel, dismissed, resume, toDelete, calls().length]; })()""",
     J([[True, True, False], [0, True], 0, [["POST /api/hf/download", "GET /api/hf/download/status?job=j1"], True, 0, True], [False, False],
        [["POST", "/api/hf/download/cancel", {"jobId": "j1"}]], ["j1"],
        [[["POST", "/api/hf/download/resume", {"destDir": "gemma-4-12B-it-GGUF/bartowski/Q4_K_M", "name": "g-Q4_K_M.gguf"}]], "no manifest"], [["m/a/Q4", "x.gguf"]], 0]),
     "док: подробности, ✕ у файла (док прячется), очистка, «скачать» (задание в списке), свернуть/развернуть задания, отмена, ✕ у ошибки, «продолжить» — всё доходит до загрузок; клик мимо — ничего"),

    ("a_repository_says_the_mark_of_its_model", "",
     r"""await (async () => { await boot({ "/api/model-notes": { ok: true, ratings: { "gemma-4-12B-it-GGUF": -7, other: 2 } } }); const of = (id, model) => page.rowHtml({ id, author: "x", model, has: () => false, countLabel: () => "1", libraryNames: [] });
        const said = of(G, "gemma-4-12B-it-GGUF"), none = of("x/none-GGUF", "none-GGUF");
        page.ratings = {}; await boot({ "/api/model-notes": new Error("down") }); const after = page.ratings;
        return [/data-t="model-rating" data-t-state="dislike" data-t-score="-7"/.test(said), said.includes(">×7</span>"), none.includes("model-rating"), after]; })()""",
     J([True, True, False, {}]),
     "/hf: строка репозитория показывает оценку модели той папки, куда он скачивается (владелец, 2026-10-28), и её число нажатий (issue #180: 👍 ×7); negative: у другой модели значка нет, а непрочитанные оценки — это никаких значков, не падение"),

    ("a_repository_says_the_engine_id_marks_of_its_model", "",
     r"""await (async () => { const of = (id, model) => page.rowHtml({ id, author: "x", model, has: () => false, countLabel: () => "1", libraryNames: [] });
        await boot({ "/api/model-notes": { ok: true, ratings: {}, runners: RUNNERS() }, "/api/engine-ids": { ok: false, error: "down" }, "/api/model-fits": { ok: false, error: "down" } });
        const unread = [rowFits(of(G, GM)), page.fits.reading.state, page.engineIds];
        await boot({ "/api/model-notes": { ok: true, ratings: {}, engines: { "none-GGUF": ["vllm"] }, runners: RUNNERS() }, ...FIT_READS() });
        const said = of(G, GM), none = of("x/none-GGUF", "none-GGUF");
        return [unread, rowFits(said), said.includes(`data-t="model-fits" data-t-id="${GM}"`), none.includes("model-fit")]; })()""",
     J([[[], "failed", None], ["E1 auto", "E2 manual"], True, False]),
     "/hf: строка репозитория показывает айдишники движков, на которые помечена модель его папки (issue #720): «видели в работе» раньше «сказано»; "
     "negative: непрочитанные пометки — никаких фишек, не падение; у айдишника без движка, у другой модели и у пометки #23 из /api/model-notes фишек нет"),

    ("a_row_says_its_marks_on_a_line_of_their_own", "",
     r"""await (async () => { const of = (id, model) => page.rowHtml({ id, author: "x", model, has: () => false, countLabel: () => "1", localCount: 2, libraryCount: 1, libraryNames: [] });
        const PIECES = ["hfp-name", "hfp-meta", "hfp-local", "hfp-lib", "hfp-scores", "model-rating", "model-fits"];
        const lines = (html) => html.split(/(?=<div class="hfp-row-)/).slice(1).map((line) => `${line.match(/hfp-row-([a-z]+)/)[1]}: ${PIECES.filter((name) => line.includes(`class="${name}`)).join(" ")}`);
        await boot({ "/api/model-notes": { ok: true, ratings: { [GM]: 3, "rated-GGUF": -1 }, runners: RUNNERS() }, ...FIT_READS() });
        const waiting = of(G, GM), still = (html) => html.replace(/(<span class="hfp-scores">).*?(<\/span><\/div>)/, "$1$2"), come = [];
        for (const said of [{ ok: true, scores: { aa_intelligence: 14.2 }, inline: ["aa_intelligence"] }, null]) { page.bench.cache.set(G, said); come.push(of(G, GM)); }
        return [lines(waiting), lines(of("x/rated-GGUF", "rated-GGUF")), lines(of("x/none-GGUF", "none-GGUF")),
          come.map((row) => [row !== waiting, still(row) === still(waiting)]), new Set([waiting, ...come]).size]; })()""",
     J([["top: hfp-name", "bot: hfp-meta hfp-local hfp-lib hfp-scores", "marks: model-rating model-fits"],
        ["top: hfp-name", "bot: hfp-meta hfp-local hfp-lib hfp-scores", "marks: model-rating"], ["top: hfp-name", "bot: hfp-meta hfp-local hfp-lib hfp-scores"],
        [[True, True], [True, True]], 3]),
     "/hf: оценка и айдишники движков стоят в строке списка отдельной линией и не отнимают место у сведений (issue #727); бенчмарки меняют только своё место в конце линии сведений: "
     "ждём, пришёл показатель, «нет данных» — остальная разметка строки та же; negative: у модели без оценки и без айдишников третьей линии нет. Ширину и высоту мерит test_js_hf_page_chrome.py"),

    ("an_engine_id_marked_in_the_head_is_kept_for_the_model", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES(), "/api/model-notes": { ok: true, runners: RUNNERS() }, ...FIT_READS() });
        const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const row = () => rowFits(page.rowHtml({ id: G, author: "x", model: GM, has: () => false, countLabel: () => "1", libraryNames: [] }));
        const start = headFits(e.repo.innerHTML);
        await fire(node(e.repo, { fitAdd: GM }), "click"); const opened = headFits(e.repo.innerHTML);
        const box = node(e.repo, { fitSearch: GM }); box.value = "vllm"; await fire(box, "input");
        const press = async (number, to, reply) => { replies["/api/model-fits"] = reply; globalThis.__fetchCalls.length = 0;
          await fire(node(e.repo, { fitSet: number, fitFor: GM, fitTo: to }), "click"); await settle(); };
        await press("E2", "off", { ok: true, model: GM, engineId: "E2", fit: false, fits: { E1: { source: "auto", at: 1766102400 } } });
        const taken = [calls(), headFits(e.repo.innerHTML), row(), (e.repo.innerHTML.match(new RegExp(`data-fit-search="${GM}" value="([^"]*)"`)) || [])[1]];
        await press("E9", "on", { ok: false, error: "no engine id E9" });
        const refused = [headFits(e.repo.innerHTML).chips, doc.els.hfToast.textContent];
        await press("E1", "off", { ok: true, model: GM, engineId: "E1", fit: false, fits: {} });
        const cleared = [GM in page.fits.reading.fits, headFits(e.repo.innerHTML).chips, row()];
        await fire(e.repo, "keydown", { key: "Escape" }); const shut = headFits(e.repo.innerHTML).picks;
        return { start, opened, taken, refused, cleared, shut }; })()""",
     J({"start": {"chips": ["E1", "E2"], "off": ["E1", "E2"], "add": 1, "picks": []},
        "opened": {"chips": ["E1", "E2"], "off": ["E1", "E2"], "add": 1, "picks": [["E1", True, False], ["E2", True, False], ["E3", False, False]]},
        "taken": [[["POST", "/api/model-fits", {"model": "gemma-4-12B-it-GGUF", "engineId": "E2", "fit": False}]],
                  {"chips": ["E1"], "off": ["E1"], "add": 1, "picks": [["E1", True, True], ["E2", False, False], ["E3", False, True]]}, ["E1 auto"], "vllm"],
        "refused": [["E1"], "no engine id E9"],
        "cleared": [False, [], []],
        "shut": []}),
     "айдишники движков в шапке репозитория (issue #720): фишки с ×, «+ Айдишник движка» открывает выбор (айдишник без движка не предложен), × снимает "
     "пометку — ответ контроллера ложится в прочитанное, строка списка следует за ним, набранное в поиске выбора переживает перерисовку, последняя снятая "
     "убирает модель из прочитанного, Escape закрывает выбор; negative: отказ говорит почему своим тостом страницы и не меняет прочитанное"),

    ("a_mark_names_an_engine_the_catalogue_alone_knows", "",
     r"""await (async () => { const hovers = (html) => [...html.matchAll(/data-t="model-fit" [^>]*? title="([^"]*)"/g)].map((m) => m[1]);
        const READS = () => ({ [FILES_URL(G)]: FILES(), "/api/model-notes": { ok: true, ratings: {}, runners: RUNNERS() }, "/api/model-fits": { ok: true, fits: { [GM]: { E1: { source: "manual", at: null }, E7: { source: "manual", at: null } } } },
          "/api/engine-ids": { ok: true, engineIds: [{ number: "E1", engine: "llama-server", name: "" }, { number: "E7", engine: "lineengine", name: "" }] },
          "/api/engine-catalog": { ok: true, engines: [{ id: "llama-server", name: null, icon: "🦙", labelKey: "runnerLlama", registered: true }, { id: "lineengine", name: "Threadworks", icon: "🧵", registered: false, note: "Set up by hand." }] } });
        const look = () => { const b = globalThis.document.body; return [hovers(page.el.list.innerHTML), hovers(page.el.repo.innerHTML).length, b.dataset.tState, "tStateDetail" in b.dataset, doc.els.hfToast?.textContent ?? ""]; };
        const open = async (over = {}) => { await boot({ ...READS(), ...over }); page.catalog.setResults(REPOS()); await page.select(G); await settle(); return look(); };
        const known = await open(), chips = page.el.repo.innerHTML.includes(">🧵 Threadworks · E7 "); await fire(node(page.el.repo, { fitAdd: GM }), "click");
        const box = node(page.el.repo, { fitSearch: GM }); box.value = "thread"; await fire(box, "input"); page.renderRepo(); const found = headFits(page.el.repo.innerHTML).picks;
        reset(); const refused = await open({ "/api/engine-catalog": { ok: false, error: "restarting" } });
        reset(); throws["/api/engine-catalog"] = "Failed to fetch"; const cut = await open();
        reset(); const come = gate("/api/engine-catalog"), silent = await open(); come(); await settle(); const late = look();
        return { known, chips, found, refused, cut, silent, late }; })()""",
     J({"known": [["llama.cpp · E1 — marked", "Threadworks · E7 — marked\nSet up by hand."], 2, "ready", False, ""], "chips": True, "found": [["E1", True, True], ["E7", True, False]],
        "refused": [["llama.cpp · E1 — marked", "lineengine · E7 — marked"], 2, "ready", False, ""], "cut": [["llama.cpp · E1 — marked", "lineengine · E7 — marked"], 2, "ready", False, ""],
        "silent": [["llama.cpp · E1 — marked", "lineengine · E7 — marked"], 2, "ready", False, ""], "late": [["llama.cpp · E1 — marked", "Threadworks · E7 — marked\nSet up by hand."], 2, "ready", False, ""]}),
     "движок, которого нет в реестре (#760): его имя, значок и заметку говорит каталог — в строке списка, в шапке репозитория и в поиске выбора; движок реестра назван как раньше; "
     "negative: каталог отказал, связь оборвалась, ответа нет — страница готова и молчит, движок стоит под своим id без заметки; ответ пришёл позже — подсказка его сказала"),

    ("a_viewer_sees_the_engine_id_marks_in_the_head_and_cannot_change_them", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES(), "/api/model-notes": { ok: true, runners: RUNNERS() }, ...FIT_READS(),
          "/api/auth/me": { enabled: true, authenticated: true, user: "operator", role: "viewer" } });
        const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const seen = [headFits(e.repo.innerHTML), /data-fit-(?:set|add)=/.test(e.repo.innerHTML)];
        globalThis.__fetchCalls.length = 0; await fire(node(e.repo, { fitSet: "E1", fitFor: GM, fitTo: "off" }), "click"); await settle();
        return [...seen, calls().length, GM in page.fits.reading.fits]; })()""",
     J([{"chips": ["E1", "E2"], "off": [], "add": 0, "picks": []}, False, 0, True]),
     "зритель видит в шапке репозитория айдишники движков модели (issue #720) и не может их менять: фишки без × и без «+ Айдишник движка»; "
     "negative: нажатие × из старой разметки ничего не шлёт и не меняет прочитанное"),

    # One lost answer took an administrator for a viewer until the page was reloaded, and a refused one took a viewer for an administrator (#753).
    ("who_looks_is_asked_until_it_answers", "",
     r"""await (async () => { const { setTimeout } = globalThis, clock = Date.now, held = []; let asks = 0, first = null;
        const run = async (lost, me) => { reset(); Date.now = clock; held.length = 0; asks = 0; first = lost;
          await boot({ [FILES_URL(G)]: FILES(), "/api/model-notes": { ok: true, runners: RUNNERS() }, ...FIT_READS(), "/api/auth/me": () => { asks += 1; if (asks > 1) return me; if (first) return first; throw new TypeError("network down"); } });
          const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle(); const can = () => [asks, /data-fit-(?:set|add)=/.test(e.repo.innerHTML), doc.els.userChip.hidden];
          const before = can(); Date.now = () => clock() + 3000; for (const go of held.splice(0)) go(); await settle(); return [before, can()]; };
        globalThis.setTimeout = (fn, ms) => { if (ms === 3000) held.push(fn); else setTimeout(fn, ms); return 0; };
        try { const signed = (role) => ({ enabled: true, authenticated: true, user: "ann", role });
          return [await run(null, signed("admin")), await run({ __status: 503, error: "busy" }, signed("viewer"))]; } finally { globalThis.setTimeout = setTimeout; Date.now = clock; } })()""",
     J([[[1, False, True], [2, True, False]], [[1, False, True], [2, False, False]]]),
     "ответ «кто вошёл» потерян или контроллер занят (#753): страница спрашивает ещё раз — администратор меняет пометки айдишников без перезагрузки, гость нет; negative: отказ с ошибкой — не ответ: "
     "раньше гость после него мог менять пометки, а отказывал контроллер"),

    ("the_comment_stands_in_the_head_and_in_the_downloads_row", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES(), [FILES_URL(Q)]: FILES(), "/api/model-notes": NOTES({ "gemma-4-12B-it-GGUF": "fast on a 5090" }) });
        const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle(); const head = e.repo.innerHTML; const d = page.downloads;
        d.addJob({ jobId: "j1", repoId: G, title: G, state: "running" }); d.addJob({ jobId: "j2", repoId: "", title: "someone/else", state: "running" });
        d.jobsOpen = true; page.renderDock(); const dock = e.dock.innerHTML;
        await page.select(Q); await settle(); const other = e.repo.innerHTML;
        return [boxState(head, "hf-repo-comment", "gemma-4-12B-it-GGUF"), boxWords(head, "hf-repo-comment-input", "gemma-4-12B-it-GGUF"),
                boxState(dock, "hf-download-comment", "j1"), boxWords(dock, "hf-download-comment-input", "j1"), dock.includes('data-t="hf-download-comment" data-t-id="j2"'),
                boxState(other, "hf-repo-comment", "Qwen3.6-35B-A3B-GGUF"), boxWords(other, "hf-repo-comment-input", "Qwen3.6-35B-A3B-GGUF")]; })()""",
     J(["kept", "fast on a 5090", "kept", "fast on a 5090", False, "empty", ""]),
     "комментарий модели — в шапке репозитория и в строке его загрузки, тот же, что на /models (модель в библиотеке приходит со своим); "
     "negative: у загрузки без репозитория поля нет, у модели без комментария поле пустое"),

    ("typing_in_either_box_saves_the_one_comment", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES() }); const e = page.el; page.catalog.setResults(REPOS()); await page.select(G); await settle();
        const d = page.downloads; d.addJob({ jobId: "j1", repoId: G, title: G, state: "running" }); d.jobsOpen = true; page.renderDock();
        const turn = async () => { const due = timers.filter((x) => x.ms === 0); timers = timers.filter((x) => x.ms !== 0); for (const x of due) await x.fn(); await settle(); };
        const notes = () => calls().filter(([, p]) => p === "/api/model-notes");
        const inHead = node(e.repo, { commentModel: "gemma-4-12B-it-GGUF" }); inHead.value = "noted in the head";
        replies["/api/model-notes"] = { ok: true, model: "gemma-4-12B-it-GGUF", field: "comment", note: "noted in the head" }; globalThis.__fetchCalls.length = 0;
        await fire(inHead, "input"); await fire(inHead, "focusout"); await turn(); await turn();
        const fromHead = [notes(), boxWords(e.repo.innerHTML, "hf-repo-comment-input", "gemma-4-12B-it-GGUF"), boxWords(e.dock.innerHTML, "hf-download-comment-input", "j1"),
                          boxState(e.dock.innerHTML, "hf-download-comment", "j1")];
        const inRow = node(e.dock, { commentModel: "gemma-4-12B-it-GGUF" }); inRow.value = "and from the row"; inRow.blur = () => { fire(inRow, "focusout"); };
        replies["/api/model-notes"] = { ok: true, note: "and from the row" }; globalThis.__fetchCalls.length = 0;
        await fire(inRow, "input"); const enter = await fire(inRow, "keydown", { key: "Enter" }); await turn(); await turn();
        const fromRow = [notes().map(([m, , b]) => [m, b.note]), enter.prevented, boxWords(e.repo.innerHTML, "hf-repo-comment-input", "gemma-4-12B-it-GGUF")];
        const stray = node(e.repo, { act: "nothing" }); globalThis.__fetchCalls.length = 0; await fire(stray, "input"); await fire(stray, "focusout"); await turn();
        return [fromHead, fromRow, notes().length]; })()""",
     J([[[["POST", "/api/model-notes", {"model": "gemma-4-12B-it-GGUF", "field": "comment", "note": "noted in the head"}]], "noted in the head", "noted in the head", "saved"],
        [[["POST", "and from the row"]], True, "and from the row"], 0]),
     "набрал и отпустил в шапке — уходит один комментарий модели, и строка загрузки показывает его тоже; Enter в строке загрузки отпускает поле и сохраняет, "
     "шапка показывает новое; negative: событие не из поля ничего не шлёт"),

    ("paint_goes_around_a_box_being_typed_in", "",
     r"""await (async () => { await boot(); const e = page.el; const d = page.downloads;
        d.addJob({ jobId: "j1", repoId: G, title: G, state: "running", pct: 10 }); d.jobsOpen = true; page.renderDock(); const writes = e.dock.writes;
        const typing = node(e.dock, { t: "hf-download-comment-input", tId: "j1", commentModel: "gemma-4-12B-it-GGUF" }); typing.hfKeep = true; doc.activeElement = typing;
        d.jobs[0].pct = 55; page.renderDock();
        const around = paintCalls.map(([docArg, el, html, keep, sel]) => [docArg === doc, el === e.dock, html.includes("width:55%"), keep === typing, sel]);
        const kept = [e.dock.writes === writes, page.painted.get(e.dock).includes("width:55%")];
        paintAnswer = false; d.jobs[0].pct = 80; page.renderDock(); const waited = [e.dock.writes === writes, page.painted.get(e.dock).includes("width:80%")];
        doc.activeElement = null; page.renderDock(); const caughtUp = [e.dock.writes - writes, e.dock.innerHTML.includes("width:80%")];
        const plain = node(e.dock, { t: "hf-download-cancel", tId: "j1" }); doc.activeElement = plain; paintCalls = []; d.jobs[0].pct = 90; page.renderDock();
        return [around, kept, waited, caughtUp, [paintCalls.length, e.dock.writes - writes]]; })()""",
     J([[[True, True, True, True, '[data-t="hf-download-comment-input"][data-t-id="j1"]']], [True, True], [True, False], [1, True], [0, 2]]),
     "поле, в котором печатают, не переписывается: контейнер рисуется вокруг него (hf-paint.js получает документ, контейнер, новую разметку, поле и его ключ), "
     "и прогресс рядом идёт дальше; места для поля нет — контейнер ждёт и рисуется, когда поле отпустили; negative: обычная кнопка в фокусе — обычная перерисовка"),

    ("the_comments_are_read_again_when_the_page_is_back", "",
     r"""await (async () => { await boot(); globalThis.__fetchCalls.length = 0; const seen = doc.listeners.visibilitychange || [];
        doc.visibilityState = "hidden"; for (const fn of seen) fn({}); await settle(); const hidden = calls().length;
        doc.visibilityState = "visible"; replies["/api/model-notes"] = NOTES({ "gemma-4-12B-it-GGUF": "written at /models" }, { "gemma-4-12B-it-GGUF": "like" });
        for (const fn of seen) fn({}); await settle(); const back = [calls().map(([m, p]) => `${m} ${p}`), page.comments.kept("gemma-4-12B-it-GGUF"), page.ratings];
        replies["/api/model-notes"] = { ok: false, error: "restarting" }; for (const fn of seen) fn({}); await settle();
        return [seen.length, hidden, back, [page.comments.read, page.comments.kept("gemma-4-12B-it-GGUF"), page.ratings]]; })()""",
     J([1, 0, [["GET /api/engine-ids", "GET /api/model-notes", "GET /api/engine-catalog", "GET /api/model-fits"], "written at /models", {"gemma-4-12B-it-GGUF": "like"}],
        ["ok", "written at /models", {"gemma-4-12B-it-GGUF": "like"}]]),
     "страница вернулась на экран — комментарии, оценки и пометки айдишников движков (issue #720) читаются снова: написанное на /models в другой вкладке видно здесь; "
     "negative: скрытая страница не спрашивает, позднее неудачное чтение не отнимает прочитанное"),

    ("a_reading_that_failed_offers_no_box_and_asks_again", "",
     r"""await (async () => { await boot({ [FILES_URL(G)]: FILES(), "/api/model-notes": { ok: false, error: "the controller restarts" } });
        const e = page.el; page.catalog.setResults(REPOS()); const asked = () => calls().filter(([, p]) => p === "/api/model-notes").length;
        globalThis.__fetchCalls.length = 0; await page.select(G); await settle();
        const first = [asked(), e.repo.innerHTML.includes('data-t="hf-repo-comment-input"'), (e.repo.innerHTML.match(/hfp-comment-note hfp-bad">([^<]*)</) || [])[1]];
        replies["/api/model-notes"] = NOTES(); globalThis.__fetchCalls.length = 0; await page.select(G); await settle();
        const second = [asked(), e.repo.innerHTML.includes('data-t="hf-repo-comment-input"')];
        globalThis.__fetchCalls.length = 0; await page.select(G); await settle();
        return [first, second, asked()]; })()""",
     J([[1, False, "Could not read the comments: the controller restarts. No box until they are read, so as not to write over one."], [1, True], 0]),
     "комментарии не прочитались — поля нет, сказано почему (пустое поле записало бы поверх непрочитанного), и открытый репозиторий спрашивает снова; "
     "прочиталось — поле есть; negative: после удачного чтения выбор репозитория больше не спрашивает"),
    ("dock_open_page_button_opens_the_hubs_page", "",
     r"""await (async () => { await boot(); const e = page.el; const d = page.downloads; const went = []; const opened = []; const real = globalThis.location.assign; const realOpen = globalThis.open;
        globalThis.location.assign = (url) => { went.push(url); }; globalThis.open = (url) => { opened.push(url); return {}; };
        try { const job = d.addJob({ jobId: "j7", state: "error", error: "HTTP Error 403: Forbidden",
                access: { kind: "gated", url: "https://huggingface.co/nvidia/personaplex-7b-v1", repo: "nvidia/personaplex-7b-v1", status: 403, tokenSet: true } });
          await fire(node(e.dock, { act: "job-open-page", uid: job.uid }), "click"); await fire(node(e.dock, { act: "job-open-page", uid: "dlj404" }), "click");
          return [went, opened]; } finally { globalThis.location.assign = real; globalThis.open = realOpen; } })()""",
     J([["https://huggingface.co/nvidia/personaplex-7b-v1"], []]),
     "кнопка «Open the page» у отказа закрытого репозитория доходит до загрузок и ведёт на страницу репозитория в ЭТОЙ ЖЕ вкладке (location.assign), окон не открывает; чужой uid — ничего"),

    ("tour_steps_and_languages", "",
     r"""await (async () => { await boot(); page.startTour(); const config = tourCalls.find((c) => c[0] === "create")[1];
        const steps = config.steps().map((s) => [s.anchor, s.center, typeof s.onRender]); const labels = config.labels(); const started = tourCalls.filter((c) => c[0] === "start").length;
        const holder = mkEl(); let rerendered = 0; config.steps()[0].onRender(holder, { rerender: () => { rerendered += 1; } });
        const wrap = holder.appended[0]; const buttons = (wrap.innerHTML.match(/data-ob-lang=/g) || []).length;
        const head = wrap.innerHTML.startsWith('<div class="ob-langs-head">Language</div><div class="ob-langs-grid">');
        const selected = /class="ob-lang selected" data-ob-lang="en"><svg [^>]+data-icon="language".*?<\/svg> English<\/button>/.test(wrap.innerHTML);
        wrap.listeners.click[0]({ target: node(wrap, {}) }); const idle = [localStorage.getItem("llamacppAdminLang"), rerendered];
        wrap.listeners.click[0]({ target: node(node(wrap, { obLang: "ru" }), {}) }); const chosen = [localStorage.getItem("llamacppAdminLang"), doc.els.obBtnLabel.textContent, rerendered];
        const auto = tourCalls.find((c) => c[0] === "auto"); doc.els.appLoader = mkEl("appLoader"); const readyWithLoader = auto[2](); auto[3]();
        return [steps, labels, started, wrap.className, head, buttons, selected, idle, chosen, readyWithLoader, tourCalls.filter((c) => c[0] === "start").length,
                tourCalls.find((c) => c[0] === "init")[1].title()]; })()""",
     J([[[None, True, "function"], ["#hfSearchForm", False, "undefined"], ["#hfFilters", False, "undefined"], ["#hfTabs", False, "undefined"],
         ["#hfList", False, "undefined"], ["#hfRepo", False, "undefined"], ["#hfDock", False, "undefined"]],
        {"next": "Next →", "back": "← Back", "done": "Done", "skip": "Close"}, 1, "ob-langs", True, 6, True, [None, 0], ["ru", "Тур", 1], False, 2,
        "Как пользоваться этой страницей"]),
     "тур: семь шагов, первый по центру с выбором языка (все шесть, текущий отмечен); выбор сохраняется, переименовывает кнопку тура и перерисовывает шаг; клик мимо — ничего; автостарт ждёт, пока уйдёт лоадер"),

    ("words_in_the_page_language", "",
     r"""await (async () => { localStorage.setItem("llamacppAdminLang", "ru"); await boot(); const e = page.el;
        return [e.searchInput.placeholder, e.searchInput.attrs["aria-label"], e.searchBtn.textContent, e.tokenSave.textContent, e.tokenEdit.textContent, e.tokenClear.textContent,
                e.pages.querySelectorAll(".topbar-page").map((icon) => [icon.kids[".topbar-page-label"].textContent, icon.title]), e.sort.innerHTML.split("</option>")[0], e.tabResults.innerHTML, e.tabFavs.innerHTML,
                e.sizeChips.innerHTML.includes('aria-pressed="true">Все <em>0</em></button>'), e.list.innerHTML.includes("Search to browse"), e.tokenBtn.kids[".hfp-token-label"].textContent,
                BAR_WORDS.map(({ key }) => [key, doc.els[`word:${key}`].textContent])]; })()""",
     J(["поставщик или модель", "Поиск по Hugging Face", "Найти", "Сохранить", "Изменить", "Очистить",
        [["Машины", "Машины — Машины, подключённые к Каравану"],
         ["Схема железа", "Схема железа — Из чего собрана эта машина и как быстро связаны её части"],
         ["Схема железа", "Схема железа — Выбрать машину: из чего она собрана и как быстро связаны её части"],
         ["Модели", "Модели — Всё, что контроллер может раздавать: размеры, какие сборки что используют, и чистка остального."],
         ["Hugging Face", "Браузер моделей HuggingFace"],
         ["Кванты и форматы", "Кванты и форматы — Что значат имена квантов и форматы вокруг модели"],
         ["Движки", "Движки — Айдишники движков, версии на машинах и заметки"],
         ["Параметры запуска движков", "Параметры запуска движков"],
         ["Маршрутизация", "Маршрутизация — Куда идут запросы: клиенты, пулы и модели"],
         ["Бенчмарки", "Бенчмарки — Бенчмарки моделей Каравана"],
         ["Счётчики токенов", "Счётчики токенов — Сколько Караван сгенерировал — по периодам и за всё время"]],
        '<option value="downloads">Загрузки', "Результаты <em>0</em>", "⟦favorite⟧ Избранное <em>0</em>", True, False, "HF-токен",
        [["boardPageName", "Главная доска"], ["appTitle", "LAMA CARAVAN"], ["authLogout", "Выйти"]]]),
     "язык страницы: подписи, кнопки, порядок, вкладки, чипы и подпись токена — по-русски, английского не остаётся; подписи и подсказки всех "
     "значков шапки — по-русски тоже (issue #106), «Hugging Face» — имя, оно не переводится; остальные слова шапки — «Главная доска» и «Выйти» — "
     "читаются с самой шапки, а не по списку страницы (issue #772)"),
]


class HfBar:
    """The bar's page icons as static/hf.html holds them: what the page's script words, read off the markup scripts/gen_header.py made."""

    ICON = re.compile(r'<(a|button) id="([\w-]+)" class="topbar-page"([^>]*)>(.*?)</\1>', re.S)

    @classmethod
    def icons(cls):
        html = (Path(__file__).resolve().parent.parent / "static" / "hf.html").read_text(encoding="utf-8")
        nav = re.search(r'<nav id="headerPages".*?</nav>', html, re.S).group(0)
        out = []
        for _, ident, attrs, inner in cls.ICON.findall(nav):
            hover = re.search(r'data-title-i18n="([^"]*)"', attrs)
            label = re.search(r'<span class="topbar-page-label"(?: data-i18n="([A-Za-z]\w*)")?>([^<]*)</span>', inner)
            out.append({"id": ident, "hover": hover.group(1) if hover else None, "label": label.group(1) if label else None,
                        "words": label.group(2).replace("&amp;", "&") if label else ""})
        return out

    @classmethod
    def words(cls):
        """Every other word of the bar with a key of its own, in the bar's order; the tour's button is worded with the tour."""
        html = (Path(__file__).resolve().parent.parent / "static" / "hf.html").read_text(encoding="utf-8")
        bar = re.sub(r'<nav id="headerPages".*?</nav>', "", re.search(r'<header class="topbar".*?</header>', html, re.S).group(0), flags=re.S)
        return [{"key": key, "said": said} for before, key, said in re.findall(r'<\w+([^>]*) data-i18n="([A-Za-z]\w*)"[^>]*>([^<]*)<', bar) if 'id="obBtnLabel"' not in before]


if __name__ == "__main__":
    sys.exit(run("js hf-page", ".probe_js_hf_page.tmp.mjs", PREAMBLE.replace("__HF_BAR__", json.dumps(HfBar.icons(), ensure_ascii=False))
                 .replace("__HF_BAR_WORDS__", json.dumps(HfBar.words(), ensure_ascii=False)), PINS,
                 stubs="onboarding,hf-paint"))
