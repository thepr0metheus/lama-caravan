#!/usr/bin/env python3
"""Actual provider-glances.js: the cloud providers on the main board, and where Routing's pools lead.

The owner, 2026-10-12: the main board's third column holds the machines and, under them, the cloud
providers — each a block of its accounts, added there and never with its models (Routing has
them). Routing's card is cabled to the machines and accounts its pools lead to: PoolReach says
which — an account a row calls, a machine one of whose cells a row calls — by value, with the
negatives a cable must not be drawn for. ProviderGlances draws each provider the controller puts on
the board: its name, its accounts as rows — whether each can serve, a subscription's windows (no ⟳)
and the small ↺ of its saved resets, an API key's spend, a fault — its «＋» and, while empty, its ✕;
the «＋»s, ✕, ↺ and ⚙ are delegated from the column, and a reading that lands draws the blocks again.

The module is loaded FOR REAL; i18n, utils, cloud.js, usage-stats.js and topology-nodes.js are
stubbed: a key stands for its words, and a reading's HTML for its arguments. The saved resets are a
stand-in passed to the class.

Run: python3 scripts/test_js_provider_glances.py
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
import assert from "node:assert/strict";
const landed = new Set();
globalThis.__stubValues = { "usage-stats.READING_LANDED": landed, "usage-stats.proxySpendData": null,
  "limit-window.LimitWindow": { moment: (at) => `moment:${at}` },
  "cloud.CLOUD_PICKER_META": { "openai-subscription": { color: "#22c55e" }, openrouter: { color: "#a78bfa" } } };
globalThis.__stubReturns = {
  "i18n.t": (k) => k,
  "utils.escapeHtml": (x) => String(x ?? "").replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;"),
  "cloud.cloudPickerTileIcon": (kind) => `<svg kind="${kind}"></svg>`,
  "cloud.cloudProviderName": (kind) => `name:${kind}`,
  "cloud.cloudApiIssuesHtml": (a) => (a.id === "bad" ? "<tripped/>" : ""),
  "usage-stats.subscriptionUsageHtml": (owner, opts) => `<bars owner="${owner}" dated="${opts?.dated}"></bars>`,
  "usage-stats.proxySpendHtml": (id, opts) => `<spend id="${id}" zero="${opts?.zero}"${opts?.subscription ? " covered" : ""}></spend>`,
};
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const { PoolReach, ProviderGlances } = await import("../static/js/provider-glances.js");
const st = await import("../static/js/state.js");
const pass = [];
const pin = (cond, why) => { assert.ok(cond, why); pass.push(why); };

// ── where Routing's pools lead ──
{
  const top = {
    routers: [
      // A machine's model (mm:, on its scout's address) and an engine's (eng:): a cell is no output of its own since 2026-11-07.
      { outputs: [{ id: "mm:coder", upstreamHost: "10.0.0.5", upstreamPort: 8092, upstreamType: "machine", upstreamModel: "Coder" },
        { id: "eng:o1", upstreamHost: "10.0.0.6", upstreamType: "engine" }, { id: "cb:x", upstreamType: "cloud", upstreamHost: "" }] },
      { outputs: [{ id: "mm:coder", upstreamHost: "9.9.9.9", upstreamType: "machine" }] },
    ],
    pools: [
      { steps: [{ kind: "account", accountId: "sub" }, { kind: "output", output: "mm:coder" },
        { kind: "account", accountId: "key", enabled: false }, { kind: "open" }] },
      { steps: [{ kind: "account", accountId: "sub" }, { kind: "output", output: "eng:o1" }, { kind: "output", output: "mm:gone" },
        { kind: "output", output: "cb:x" }, { kind: "output", output: "mm:coder" }] },
    ],
  };
  const machineOf = (address) => ({ "10.0.0.5": "box-a", "10.0.0.6": "box-b" })[address] || address;
  const reach = PoolReach.of(top, machineOf);
  assert.deepEqual(reach, { accounts: ["sub"], machines: [{ key: "box-a", outputs: ["mm:coder"] }, { key: "box-b", outputs: ["eng:o1"] }] });
  pin(true, "an account a row calls, once however many rows call it; a machine one of whose models a row calls, with its outputs, once each");
  pin(!reach.accounts.includes("key"), "negative: a row switched off leads nowhere — no cable says a request can go there");
  pin(reach.machines.every((m) => m.key !== "9.9.9.9"), "the first router that has the output says where it answers: one place, not a guess per router");
  pin(!JSON.stringify(reach).includes("mm:gone") && !JSON.stringify(reach).includes("cb:x"),
    "negative: an output gone from every router, and a pool's own cloud output, lead to no machine");
  assert.deepEqual(PoolReach.of({}, machineOf), { accounts: [], machines: [] });
  assert.deepEqual(PoolReach.of(undefined, machineOf), { accounts: [], machines: [] });
  pin(true, "boundary: no pools, no topology — nothing reached, not a failure");
}

// ── the providers' blocks ──
const sub = { id: "sub", name: "Sub <A>", accountType: "openai-subscription", subscription: true, hasCredential: true };
const alias = { id: "sub-test", name: "Sub test", subscription: true, hasCredential: true, testAliasOf: "sub" };
const key = { id: "or", name: "Router", type: "openrouter", hasCredential: true };
const noKey = { id: "bare", name: "Bare", type: "custom", hasCredential: false };
const noLogin = { id: "sub2", name: "Sub 2", subscription: true, hasCredential: false };
const bad = { id: "bad", name: "Bad", type: "openai", hasCredential: true };
const TOP = () => ({ cloudAccounts: [sub, alias, key, noKey, noLogin, bad], boardProviders: [
  { kind: "openai-subscription", accounts: ["sub", "sub-test", "sub2"] }, { kind: "openrouter", accounts: ["or"] },
  { kind: "custom", accounts: ["bare"] }, { kind: "openai", accounts: ["bad"] }, { kind: "anthropic", accounts: [] },
  { kind: "ollama", accounts: ["gone"] }] });
const make = () => {
  const reads = [], spends = [], edits = [], adds = [], connects = [], removes = [], chosen = [], folded = [];
  const resets = { reads: [], read(a) { this.reads.push(a.id); }, chipHtml: (a) => `<chip ${a.testAliasOf || a.id}>`, choose: (a) => chosen.push(a.id) };
  const glances = new ProviderGlances({ readUsage: (o) => reads.push(o), readSpend: () => spends.push(1), edit: (id) => edits.push(id),
    add: () => adds.push(1), connect: (k) => connects.push(k), remove: (k) => removes.push(k), fold: (o) => folded.push(o), resets, landed });
  return { glances, reads, spends, edits, adds, connects, removes, chosen, folded, resets };
};
const group = (html, kind) => {
  const at = html.indexOf(`data-provider-group="${kind}"`);
  assert.ok(at >= 0, `group ${kind}`);
  return html.slice(at, html.indexOf("</section>", at));
};
const row = (html, id) => {
  const at = html.indexOf(`data-board-provider="${id}"`);
  assert.ok(at >= 0, `row ${id}`);
  const next = html.indexOf('data-board-provider="', at + 10);
  const end = html.indexOf("</section>", at);
  return html.slice(at, next > 0 && next < end ? next : end);
};
{
  const { glances } = make();
  const none = glances.html({ cloudAccounts: [sub], boardProviders: [] });
  pin(none.includes('data-t="provider-none"') && none.includes("boardProvidersNone") && !none.includes("provider-group"),
    "no provider on the board: the line that says so and what ⟦add⟧ does — not an empty column (an account with no provider is the controller's to place)");
}
{
  // Issue #769: the pools' file holds the accounts, the keys stand in one more. A file nobody read is said, and "no provider yet" is not.
  const left = (known, file) => ({ known, params: { file, why: "a comma too many" } }), said = (html) => [...html.matchAll(/data-t="unread-list" data-t-id="(\w+)">([^<]*)</g)].map((m) => [m[1], m[2].replace(/\W/g, "")]);
  const { glances } = make();
  const unknown = glances.html({ cloudAccounts: [], boardProviders: [], unreadLists: { pools: left(false, "cloud-providers.json") } });
  pin(JSON.stringify(said(unknown)) === '[["pools","listUnread"]]' && !unknown.includes("provider-none") && !unknown.includes("boardProvidersNone"),
    "the pools' file nobody read: the words of the file, and not that there is no provider", said(unknown), unknown);
  const held = glances.html({ ...TOP(), unreadLists: { pools: left(true, "cloud-providers.json"), keys: left(true, "provider-secrets.json") } });
  pin(JSON.stringify(said(held)) === '[["keys","listUnreadHeld"],["pools","listUnreadHeld"]]' && held.lastIndexOf('data-t="unread-list"') < held.indexOf("data-provider-group="),
    "a file that broke on the run: its words over the providers read last, which stay", said(held));
  const keys = glances.html({ ...TOP(), cloudAccounts: TOP().cloudAccounts.map((a) => ({ ...a, hasCredential: false, credentialUnread: true })), unreadLists: { keys: left(false, "provider-secrets.json") } });
  pin(JSON.stringify(said(keys)) === '[["keys","listUnread"]]' && keys.includes("cloudKeysUnread") && !keys.includes("poolLoginNeeded") && !keys.includes("cloudNoKeyYet") && keys.includes("data-provider-group="),
    "the keys nobody read: each account says so instead of asking for a sign-in or a key", said(keys));
}
{
  const { glances, reads, spends, resets } = make();
  const html = glances.html(TOP());
  pin(JSON.stringify([...html.matchAll(/data-provider-group="([^"]+)"/g)].map((m) => m[1]))
      === JSON.stringify(["openai-subscription", "openrouter", "custom", "openai", "anthropic", "ollama"]),
    "a block per provider, in the order the controller gives");
  const subs = group(html, "openai-subscription");
  pin(subs.includes("<strong>providerGroupSubscriptions</strong>") && subs.includes('<svg kind="openai-subscription"></svg>')
      && subs.includes("--provider-accent:#22c55e") && subs.includes('<span class="provider-group-count">3</span>')
      && JSON.stringify([...subs.matchAll(/data-board-provider="([^"]+)"/g)].map((m) => m[1])) === JSON.stringify(["sub", "sub-test", "sub2"]),
    "the subscriptions' block: its name, its sign in its colour, how many, its accounts as rows in the controller's order");
  pin(subs.includes('data-provider-group-add="openai-subscription"') && subs.includes("⟦add⟧ providerAddSubscription") && !subs.includes("data-provider-remove"),
    "its «⟦add⟧ subscription» at the foot; negative: a block with accounts has no ⟦close⟧ — they go first");
  const s = row(html, "sub");
  pin(s.includes('<bars owner="sub" dated="false"></bars>') && s.includes("<chip sub>") && s.includes("cloudConnected")
      && s.includes('data-t-state="ready"') && s.includes('data-provider-edit="sub"') && s.includes("Sub &lt;A>") && !s.includes("Sub <A>"),
    "a signed-in subscription's row: its windows as last read, no ⟦pending⟧, the banner over them without the moment (the status says it, issue #80); "
    + "the small ⟦undo⟧ of its saved resets; connected; ⟦settings⟧; its name escaped");
  pin(!s.includes("<spend") && !/gpt|model/i.test(s), "negative: no spend line and no model on a subscription's row — its models are Routing's");
  const a = row(html, "sub-test");
  pin(a.includes('<bars owner="sub"') && a.includes("<chip sub>") && a.includes('data-provider-edit="sub"'),
    "a test alias reads its original's windows and resets, and ⟦settings⟧ opens the original's window");
  const n = row(html, "sub2");
  pin(n.includes("poolLoginNeeded") && n.includes('data-t-state="waiting"') && !n.includes("<bars") && !n.includes("<chip"),
    "a subscription nobody signed into: sign-in needed; negative: no windows and no resets asked for");
  const k = row(html, "or");
  pin(k.includes('<spend id="or" zero="true"></spend>') && !k.includes("<bars") && !k.includes("<chip")
      && group(html, "openrouter").includes("⟦add⟧ providerAddKey") && group(html, "openrouter").includes("<strong>name:openrouter</strong>")
      && !group(html, "openrouter").includes("provider-group-count"),
    "an API key's row: its spend through the caravan, said as zero once read; its block «⟦add⟧ API key»; negative: no bars, no resets, "
    + "and a block of one account counts nothing — a count says more than one");
  pin(row(html, "bare").includes("cloudNoKeyYet") && !row(html, "bare").includes("<spend") && group(html, "custom").includes("⟦add⟧ providerAddEndpoint")
      && group(html, "custom").includes("--provider-accent:#94a3b8"),
    "a key not entered yet: said so, nothing read for it; the custom block adds an address, in the plain colour of a provider with none");
  pin(row(html, "bad").includes('<div class="provider-issues"><tripped/></div>') && !s.includes("provider-issues"),
    "a tripped endpoint is said on its row; negative: a healthy one has no fault line");
  const empty = group(html, "anthropic");
  pin(empty.includes("providerEmpty") && empty.includes('data-provider-remove="anthropic"') && empty.includes("⟦add⟧ providerAddKey")
      && !empty.includes("provider-group-count") && !empty.includes("data-board-provider"),
    "an empty provider: said empty, its ⟦close⟧ to take it off and its «⟦add⟧»; negative: no count, no row");
  pin(!group(html, "ollama").includes("data-board-provider") && group(html, "ollama").includes("providerEmpty"),
    "boundary: an id the accounts lack (one deleted between the two readings) draws no row");
  assert.deepEqual([reads, spends.length, resets.reads], [["sub", "sub"], 2, ["sub", "sub-test"]]);
  pin(true, "the windows are read for each signed-in subscription (the alias by its original), the resets for each, the spend once per API key with its key (two here)");
}

// ── the credit left of a key (credit-left.js; the owner, 2026-10-17) ──
{
  // The meter itself is pinned in test_js_credit_left.py; here, where a row asks for it and where it does not.
  const asked = [];
  const credit = (account) => { asked.push(account.id); return `<credit id="${account.id}"></credit>`; };
  const claude = { id: "an", name: "Claude", type: "anthropic", hasCredential: true, creditUsd: 200, creditAsOf: 1800000000 };
  const claudeNoKey = { id: "an2", name: "Claude 2", type: "anthropic", hasCredential: false, creditUsd: 50, creditAsOf: 1800000000 };
  const subWithFigure = { ...sub, id: "sub9", creditUsd: 10, creditAsOf: 1 };
  const top = { cloudAccounts: [claude, claudeNoKey, subWithFigure], boardProviders: [
    { kind: "anthropic", accounts: ["an", "an2"] }, { kind: "openai-subscription", accounts: ["sub9"] }] };
  const glances = new ProviderGlances({ readUsage() {}, readSpend() {}, credit, resets: { read() {}, chipHtml: () => "" }, landed });
  const html = glances.html(top);
  const c = row(html, "an");
  pin(c.includes('<spend id="an" zero="true"></spend><credit id="an"></credit>') && c.includes("cloudConnected"),
    "a key that can serve: its spend through the caravan, and right after it the credit left, when its operator typed one");
  pin(!row(html, "an2").includes("<credit") && !row(html, "sub9").includes("<credit") && JSON.stringify(asked) === JSON.stringify(["an"]),
    "negative: a key not entered yet and a subscription draw no credit and are not asked for one — the credit is a key's");
  const plain = new ProviderGlances({ readUsage() {}, readSpend() {}, resets: { read() {}, chipHtml: () => "" }, landed });
  const bare = row(plain.html(top), "an");
  pin(bare.includes('data-t="credit-left"') && bare.includes('data-t-state="unread"') && !bare.includes("sub-meter") && !row(plain.html(top), "sub9").includes("credit-left"),
    "by default the credit is drawn by CreditLeft against the spend reading: before the first reading landed it says the spend is not read, "
    + "with no bar; a subscription still draws none");
}

// ── a flat monthly price: the count of its requests is no money spent, and the line's hover says so (issue #772) ──
{
  const plan = { id: "plan", name: "Plan", type: "kimi-code", hasCredential: true, plan: true }, pay = { id: "pay", name: "Pay", type: "deepseek", hasCredential: true, plan: false };
  const html = make().glances.html({ cloudAccounts: [plan, pay], boardProviders: [{ kind: "kimi-code", accounts: ["plan"] }, { kind: "deepseek", accounts: ["pay"] }] });
  pin(row(html, "plan").includes('<spend id="plan" zero="true" covered></spend>') && row(html, "pay").includes('<spend id="pay" zero="true"></spend>'),
    "a plan's spend line is told that the plan covers it, as a subscription's is; negative: a key paid by the token is not");
}

// ── issue #80: the status says whether requests can go now, not only that the account is signed in ──
{
  const keepT = globalThis.__stubReturns["i18n.t"];
  globalThis.__stubReturns["i18n.t"] = (k, params) => (params ? `${k}(${Object.values(params).join(",")})` : k);
  try {
    const asked = [];
    const verdicts = { sub: { known: true, refused: true, until: "2026-11-17T16:11:00Z" }, sub2: { known: true, refused: true, until: "" },
      sub3: { known: true, refused: false, until: "" }, sub4: { known: false, refused: false, until: "" } };
    const verdict = (owner) => { asked.push(owner); return verdicts[owner]; };
    const glances = new ProviderGlances({ readUsage() {}, readSpend() {}, verdict, credit: () => "", resets: { read() {}, chipHtml: () => "" }, landed });
    const subs = ["sub", "sub2", "sub3", "sub4"].map((id) => ({ id, name: id, subscription: true, hasCredential: true }));
    const top = { cloudAccounts: [...subs, key], boardProviders: [{ kind: "openai-subscription", accounts: subs.map((a) => a.id) }, { kind: "openrouter", accounts: ["or"] }] };
    const html = glances.html(top);
    const limited = row(html, "sub");
    pin(limited.includes('data-t="provider-state" data-t-state="limited"') && limited.includes('class="provider-state warn"')
        && limited.includes(">cloudLimitUntil(moment:2026-11-17T16:11:00Z)</span>") && limited.includes('title="cloudLimitTitle"')
        && !limited.includes("cloudConnected"),
      "OpenAI refuses (429) until the window resets: the status says «Limit until <moment>» in the warning colour, its hover says why; negative: not «Connected»");
    pin(row(html, "sub2").includes(">cloudLimitReached</span>") && row(html, "sub2").includes('data-t-state="limited"'),
      "a refusal with no moment said: «Limit reached», no moment made up");
    pin(row(html, "sub3").includes(">cloudConnected</span>") && row(html, "sub3").includes('data-t-state="ready"')
        && row(html, "sub4").includes(">cloudConnected</span>"),
      "negative: requests go — «Connected»; a reading not landed yet keeps the sign-in's word, not a limit");
    pin(row(html, "or").includes(">cloudConnected</span>") && JSON.stringify(asked) === JSON.stringify(["sub", "sub2", "sub3", "sub4"]),
      "negative: a key account is not asked for OpenAI's verdict — the verdict is a subscription's");
  } finally {
    globalThis.__stubReturns["i18n.t"] = keepT;
  }
}

// ── the column: the "＋"s, ✕, ↺ and ⚙ delegated; a reading draws the blocks again ──
{
  const { glances, edits, adds, connects, removes, chosen, folded } = make();
  const column = { dataset: {}, listeners: {}, addEventListener(type, fn) { this.listeners[type] = (this.listeners[type] || 0) + 1; this.fn = fn; } };
  const container = { innerHTML: "", isConnected: true, parentElement: column };
  let after = 0;
  glances.mount(container, TOP(), { after: () => { after += 1; } });
  glances.mount(container, TOP(), { after: () => { after += 1; } });
  pin(container.innerHTML.includes('data-provider-group="openai-subscription"'), "mounted: the blocks stand in the column's container");
  pin(column.listeners.click === 1 && landed.size === 1, "the column's listener and the reading's callback are bound once, however often it is drawn");
  const el = (attr, value) => ({ hasAttribute: (n) => n === attr, dataset: { [attr.slice(5).replace(/-(\w)/g, (_, c) => c.toUpperCase())]: value } });
  const click = (target) => column.fn({ target: { closest: () => target }, stopPropagation() {} });
  click(el("data-provider-add", ""));
  click(el("data-provider-group-add", "openai-subscription"));
  click(el("data-provider-remove", "anthropic"));
  click(el("data-pool-resets", "sub"));
  click(el("data-provider-edit", "sub"));
  column.fn({ target: { closest: () => null }, stopPropagation() {} });
  assert.deepEqual([adds.length, connects, removes, chosen, edits, folded], [1, ["openai-subscription"], ["anthropic"], ["sub"], ["sub"], []]);
  pin(true, "«⟦add⟧ Add cloud provider» opens the picker, a block's «⟦add⟧» connects an account of it, ⟦close⟧ takes an empty one off, ⟦undo⟧ opens the account's resets, ⟦settings⟧ its window; negative: a click elsewhere does nothing");
  st.setTopology({ cloudAccounts: [sub, key], boardProviders: [{ kind: "openrouter", accounts: ["or"] }] });
  [...landed][0]();
  pin(container.innerHTML.includes('data-board-provider="or"') && !container.innerHTML.includes('data-board-provider="sub"') && after === 1,
    "a reading that lands draws the blocks the board holds now, then what follows them (the cables, whose ends moved)");
  container.isConnected = false;
  [...landed][0]();
  pin(after === 1, "negative: a column no longer in the page is not drawn into, and nothing follows");
  pin(new ProviderGlances({ landed: new Set(), resets: {} }).redraw() === false, "boundary: nothing mounted — nothing drawn, said as false");
}
// ── issue #80: the plan-limit banner's ▸ on the main board — no listener of this column knew it ──
{
  const { glances, folded } = make();
  const column = { dataset: {}, addEventListener(type, fn) { this.fn = fn; } };
  const container = { innerHTML: "", isConnected: true, parentElement: column };
  let after = 0;
  st.setTopology(TOP());
  glances.mount(container, TOP(), { after: () => { after += 1; } });
  container.innerHTML = "";
  const fold = { hasAttribute: (n) => n === "data-sub-banner-fold", dataset: { subBannerFold: "sub" } };
  let stopped = false;
  // The click's target answers `closest` only for a selector that names the fold: the column's listener must ask for it.
  column.fn({ target: { closest: (selector) => (String(selector).includes("[data-sub-banner-fold]") ? fold : null) }, stopPropagation() { stopped = true; } });
  pin(JSON.stringify(folded) === JSON.stringify(["sub"]) && container.innerHTML.includes('data-provider-group="openai-subscription"') && after === 1 && stopped,
    "the banner's ⟦right⟧ folds its account out and draws the blocks again, then what follows them (the cables, whose ends moved)");
  column.fn({ target: { closest: () => null }, stopPropagation() {} });
  pin(folded.length === 1 && after === 1, "negative: a click elsewhere folds nothing and draws nothing");
}
// ── «Retry» of a tripped endpoint on its account's row — no listener of this column knew it either (issue #772) ──
{
  const asked = [], waits = [];
  const glances = new ProviderGlances({ readUsage() {}, readSpend() {}, resets: { read() {}, chipHtml: () => "" }, landed: new Set(), retry: (key) => { asked.push(key); return new Promise((done) => waits.push(done)); } });
  const column = { dataset: {}, addEventListener(type, fn) { this.fn = fn; } };
  glances.mount({ innerHTML: "", isConnected: true, parentElement: column }, TOP());
  const button = { disabled: false, hasAttribute: (n) => n === "data-api-retry", dataset: { apiRetry: "bad:chat" } };
  column.fn({ target: { closest: (selector) => (String(selector).includes("[data-api-retry]") ? button : null) }, stopPropagation() {} });
  const waiting = button.disabled;
  waits[0]();
  await new Promise((done) => setImmediate(done));
  assert.deepEqual([asked, waiting, button.disabled], [["bad:chat"], true, false]);
  pin(true, "«Retry» asks the Caravan for its own endpoint, once a press: the button waits for the answer and may be pressed again after it");
}
for (const why of pass) console.log("  ok  " + why);
console.log(`js provider-glances OK: ${pass.length} pins — where Routing's pools lead, each provider a block of its accounts, its ⟦add⟧ and ⟦close⟧, a reading draws again`);
'''


def main():
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_provider_glances.tmp.mjs"
    probe.write_text(PROBE)
    try:
        harness = ROOT / "scripts" / "_js_harness.mjs"
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"),
                                     "JS_STUBS": "i18n,utils,dialogs,cloud,limit-window,usage-stats,topology-nodes,topology-render"},
                                capture_output=True, text=True, timeout=30)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
