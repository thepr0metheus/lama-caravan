#!/usr/bin/env python3
"""Actual pools.js: what is done to a pool.

A pool is what an agent's cable goes to (the operator, 2026-10-10): an ordered chain of rows,
each one account with ONE model, or a model of a machine. Routing's board draws the pools (test_js_pool_rows.py,
test_js_pool_board.py) and asks pools.js for an edit: the pool goes whole (POST /api/pools/save) with only what the pool
keeps, the order a carry left behind goes the same way, and deleting a pool names the clients that lose it. The words of the
proxy's reasons are pinned here against the proxy's own source.

The modules are loaded FOR REAL; i18n, utils and dialogs are stubbed: a key stands for its words, and every
write is recorded.

Run: python3 scripts/test_js_pools.py
"""
import json
import os
import re
from pathlib import Path
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
import assert from "node:assert/strict";
const calls = [], applied = [], notices = [];
let reply = async (path) => ({ topology: { saved: path } });
globalThis.__stubReturns = {
  // A key stands for its words, with its values after it: "poolCreated(name=Fast)".
  "i18n.t": (k, p) => (p ? `${k}(${Object.entries(p).map(([a, b]) => `${a}=${b}`).join(",")})` : k),
  "utils.escapeHtml": (x) => String(x ?? "").replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;"),
  "utils.api": async (path, options) => { calls.push([path, options ? JSON.parse(options.body) : null]); return reply(path, options); },
  "utils.toast": (message) => notices.push(message),
  "utils.copyText": async () => true,
};
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const { PoolCards } = await import("../static/js/pools.js");
const { PoolEdits } = await import("../static/js/pool-edits.js");

const sub = { id: "sub", name: "Sub <A>", accountType: "openai-subscription", subscription: true, hasCredential: true, oauthEmail: "a@example.test" };
const key = { id: "or", name: "Router", type: "openrouter", hasCredential: true, keyLast4: "ab12" };
const bare = { id: "bare", name: "Bare", type: "custom", hasCredential: false };
const alias = { ...sub, id: "sub-test", name: "Sub test", testAliasOf: "sub" };
const step = (id, accountId, model, extra = {}) => ({ id, accountId, model, enabled: true, switchAt: {}, ...extra });
const POOL = () => ({ id: "work", name: "Work", contextAuto: true,
  switchMax: 90, steps: [step("sub", "sub", "gpt-6", { switchAt: { "18000": 10 }, usageAccountId: "sub", switchReached: null, readAt: 5 }),
    step("or", "or", "deepseek-v4", { unlisted: true })] });
const cardsWith = (over = {}, pools = [POOL()]) => {
  const c = new PoolCards({ apply: (top) => applied.push(top), ...over });
  c.set({ pools });
  return c;
};
const count = (html, re) => (html.match(re) || []).length;

// ── the words of the proxy's reasons, and what goes back to the server ──
assert.deepEqual(Object.keys(PoolCards.REASONS).sort(), __PROXY_REASONS__,
  "every reason the proxy gives (rust/crates/proxy/src/pool_steps) has its words, and no word stands for a reason it never gives");
assert.deepEqual([PoolCards.subscription(sub), PoolCards.subscription(key), PoolCards.subscription({ baseUrl: "https://chatgpt.com/backend-api/codex" }), PoolCards.subscription(null)],
  [true, false, true, false], "a subscription is known by its type or its address; no account is none");
// only what the pool keeps
{
  const out = PoolCards.payload({ ...POOL(), mode: "manual", manualStepId: "sub", manualUntil: 5 });
  assert.deepEqual(Object.keys(out).sort(), ["contextAuto", "contextLength", "id", "name", "steps"],
    "negative: a hand pick the board still holds is not sent back");
  assert.equal("reader" in PoolCards.payload({ ...POOL(), reader: "qwen-vl" }), false,
    "negative: a reader a pool still carries from an older reading is not sent back through the pool's door — the reader is "
    + "the board's, and it goes to its own door (static/js/reader-block.js `ReaderBlock.body`)");
  assert.deepEqual(PoolCards.body(out), { pool: out },
    "the door takes the pool under `pool` (rust/crates/admin/src/routes/pools.rs reads it there), and this is the one place that says it");
  assert.deepEqual(PoolCards.body({ id: "work", name: "Work" }), { pool: { id: "work", name: "Work" } },
    "negative: a body with the id at the top level names no pool, and the door answers `unknown pool: None` for it");
  assert.deepEqual(Object.keys(out.steps[0]).sort(), ["accountId", "enabled", "id", "model", "stopAt", "switchAt"],
    "negative: the level reached, the reading's time and the marks stay on the board");
  assert.equal(out.contextLength, "", "no window stated is sent as blank, not as zero");
}
// ── a field of a pool, saved ──
{
  const cards = cardsWith(), field = (fields) => cards.save("work", () => fields);
  const answer = await field({ name: "Night" });
  assert.deepEqual([calls.at(-1)[0], calls.at(-1)[1].pool.name, calls.at(-1)[1].pool.steps.length], ["/api/pools/save", "Night", 2], "the pool goes whole, with its one field changed");
  assert.deepEqual([answer, applied.at(-1)], [{ topology: { saved: "/api/pools/save" } }, { saved: "/api/pools/save" }], "the board is drawn from the controller's answer");
  assert.equal(cards.pools[0].name, "Work", "the board's copy is not edited in place");
  const n = calls.length;
  assert.deepEqual([await field({ name: "Work" }), await field({ contextAuto: true }), await field({ contextLength: "" }), calls.length], [PoolEdits.NOTHING, PoolEdits.NOTHING, PoolEdits.NOTHING, n],
    "what the pool says already saves nothing: a window cleared where none is stated is such a one");
  assert.deepEqual([await cards.save("nope", () => ({ name: "Night" })), await cards.save("work", () => null), calls.length], [null, null, n], "negative: no pool, or a change that can be made no more — nothing is sent");
  cards.set({ pools: [{ ...POOL(), contextLength: 8192 }] });
  assert.deepEqual([await field({ contextLength: "8192" }), calls.length], [PoolEdits.NOTHING, n], "nor does the number the pool states already: typed as text, kept as a number");
  await field({ contextLength: "" });
  assert.equal(calls.at(-1)[1].pool.contextLength, "", "a cleared window is sent blank: the server drops it");
  reply = async () => { throw new Error("save failed"); };
  assert.deepEqual([await field({ name: "Night" }), notices.at(-1)], [null, "save failed"], "a refused save is said, and answers null");
  reply = async (path) => ({ topology: { saved: path } });
}
// deleting a pool: the controller says what leads to it; with nothing, a plain question
{
  const asked = [];
  const cards = cardsWith({ confirm: async (msg, opts) => { asked.push([msg, opts.title]); return true; } });
  cards.set({ pools: [POOL(), { ...POOL(), id: "night", name: "Night" }] });
  reply = async (path) => path.startsWith("/api/pools/refs")
    ? { clients: [] } : { deleted: "work", topology: { t: 1 } };
  calls.length = 0;
  await cards.remove("work");
  assert.deepEqual(calls.map((c) => c[0]), ["/api/pools/refs?id=work", "/api/pools/delete"]);
  assert.deepEqual(calls[1][1], { id: "work" }, "nothing held: no resolution is sent");
  assert.equal(asked[0][0], "poolDeleteText(name=Work)", "the plain question: no ports to name — a pool has none");
  assert.equal(notices.at(-1), 'poolDeleted(name=Work)');
  assert.ok(!asked[0][0].includes("poolDeleteClients"), "negative: no client calls it — not a word about clients");
  // the clients of the entry that call it by name lose it with it: the window names them first (2026-10-11)
  reply = async (path) => path.startsWith("/api/pools/refs")
    ? { clients: ["Demo", "Bot"] } : { deleted: "work", topology: { t: 1 } };
  asked.length = 0;
  await cards.remove("work");
  assert.ok(asked[0][0].startsWith('poolDeleteText(name=Work) poolDeleteClients(names=Demo, Bot)'),
    "the clients that lose it are named in the question, before anything is deleted");
  // A cached answer from the previous release still asks the same question.
  reply = async () => ({ held: { cables: 1, rules: ["default"] }, clients: ["Demo"] });
  cards.confirm = async (msg, opts) => {
    assert.equal(msg, "poolDeleteText(name=Work) poolDeleteClients(names=Demo)");
    assert.equal(opts.detail, undefined);
    return false;
  };
  calls.length = 0;
  assert.equal(await cards.remove("work"), null);
  assert.deepEqual(calls.map((c) => c[0]), ["/api/pools/refs?id=work"], "negative: cancelled — nothing is deleted");
  reply = async () => ({ refs: {} });
  calls.length = 0;
  assert.equal(await cards.remove("work"), null);
  assert.equal(notices.at(-1), "poolDeleteUnknown", "the controller could not say what leads to it: the pool stays");
  reply = async () => { throw new Error("refs down"); };
  assert.equal(await cards.remove("work"), null);
  assert.equal(notices.at(-1), "refs down");
  reply = async (path) => ({ topology: { saved: path } });
}
// a carried step's order is saved (step-carry.js carries it)
{
  const cards = cardsWith();
  calls.length = 0;
  const saved = await cards.sort("work", ["or", "sub"]);
  assert.deepEqual([calls.at(-1)[0], calls.at(-1)[1].pool.steps.map((s) => s.id)], ["/api/pools/save", ["or", "sub"]]);
  assert.deepEqual(saved, { topology: { saved: "/api/pools/save" } }, "the save's answer is what sort answers (1.3.503)");
  const n = calls.length;
  assert.deepEqual([await cards.sort("work", ["sub", "or"]), await cards.sort("work", ["sub"])], [PoolEdits.NOTHING, PoolEdits.NOTHING],
    "the order that stands, whole or a part of it, is kept as it is: null would put a carried step back (issue #762)");
  assert.equal(await cards.sort("nope", ["or", "sub"]), null, "negative: a pool the page does not have keeps nothing");
  assert.equal(calls.length, n, "negative: neither is sent");
  const was = reply;
  reply = async () => { throw new Error("pool changed"); };
  const before = notices.length;
  assert.equal(await cards.sort("work", ["or", "sub"]), null, "negative: a refused save answers null — the board draws the kept order");
  assert.equal(notices.at(-1), "pool changed", "and the toast says why");
  assert.equal(notices.length, before + 1);
  reply = was;
}

// ── an edit stands beside what another window has done meanwhile (issue #762; the turn, the version and the words — test_js_pool_edits.py) ──
{
  const st = await import("../static/js/state.js");
  globalThis.__stubReturns["utils.isStaleCopy"] = (error) => !!error.data?.topology;
  const local = (output) => ({ id: "r1", kind: "output", output, enabled: true });
  const at = (revision, more = {}) => ({ ...POOL(), steps: [...POOL().steps, local("mm:old")], revision, ...more });
  // The machine: each model by its output, with its assemblies.
  const machine = (models) => ({ routers: [{ outputs: Object.keys(models).map((id) => ({ id, upstreamType: "machine", hostId: "hotel", upstreamModel: id })) }],
    nodes: [{ id: "hotel", entryModels: Object.entries(models).map(([id, cells]) => ({ id, copies: cells.map((cell) => ({ id: cell })) })) }] });
  const was = { "mm:old": ["c1"] };
  // A window that knows the pool as version 1 while the controller holds `theirs`, version 2, and the board has the models `models` by now: what `act` makes it send and say.
  const beside = async (theirs, act, models = was) => {
    const cards = cardsWith({ read: () => cards.set({ pools: st.topology.pools, board: st.topology }) });
    st.setTopology({ pools: [at("v1")], ...machine(was) });
    cards.read();
    calls.length = 0; notices.length = 0;
    let stale = true;
    reply = async (path) => {
      const board = { pools: [at("v2", theirs)], ...machine(models) };
      if (stale) { stale = false; throw Object.assign(new Error("changed since"), { data: { topology: board } }); }
      return { topology: st.topology, saved: path };
    };
    const answer = await act(cards);
    reply = async (path) => ({ topology: { saved: path } });
    return [!!answer, calls.map(([, body]) => body), [...notices]];
  };
  {
    const [, [first, second], said] = await beside({ contextLength: 8192, contextAuto: false }, (cards) => cards.save("work", () => ({ name: "Night" })));
    assert.deepEqual([first.revision, first.pool.contextAuto, second.revision, second.pool.name, second.pool.contextLength, second.pool.contextAuto, said],
      ["v1", true, "v2", "Night", 8192, false, ["staleCopyRetried"]],
      "the name typed here and the window set elsewhere both stand: the pool goes whole, and is the controller's own with one field changed");
  }
  {
    const theirs = { name: "Theirs", steps: [...POOL().steps, local("mm:new"), { id: "r2", kind: "open", enabled: true }] };
    const carry = (cards) => cards.sort("work", ["r1", "sub", "or"], ["sub", "or", "r1"]);
    const [kept, [first, second], said] = await beside(theirs, carry, { "mm:new": ["c1"] });
    assert.deepEqual([kept, first.pool.steps.map((s) => s.id), second.pool.steps.map((s) => s.id), second.pool.name, said],
      [true, ["r1", "sub", "or"], ["r1", "sub", "or", "r2"], "Theirs", ["staleCopyRetried"]],
      "a row carried here while a machine's report renamed its model and another window named the pool and added a row: all of it stands");
    const [stranger, bodies, words] = await beside(theirs, carry, { "mm:new": ["c2"] });
    assert.deepEqual([stranger, bodies.length, words], [false, 1, ["staleCopyNotSaved"]],
      "negative: the model carried was deleted, and another window put another one under its number (issue #772): it is not carried in its place");
  }
  {
    const theirs = { steps: [local("mm:old"), ...POOL().steps] };
    const carry = (...from) => (cards) => cards.sort("work", ["or", "sub", "r1"], ...from);
    const [kept, bodies, said] = await beside(theirs, carry(["sub", "or", "r1"]));
    assert.deepEqual([kept, bodies.length, said], [false, 1, ["staleCopyNotSaved"]], "negative: the rows stand in another order now: the place means nothing there, and the order is not saved");
    const [bare, sent, words] = await beside(theirs, carry());
    assert.deepEqual([bare, sent.length, words], [false, 1, ["staleCopyNotSaved"]], "an order said without the one it was carried from is made from the rows as they stood");
    const [, none, learnt] = await beside({}, (cards) => {
      st.setTopology({ pools: [at("v2", theirs)] });
      return carry(["sub", "or", "r1"])(cards);
    });
    assert.deepEqual([none, learnt], [[], ["staleCopyNotSaved"]], "and so is an order the page has learnt of since the row was taken in the hand: nothing is sent");
  }
  {
    // A row taken away sets its number free, and the next one added gets it.
    const carry = (...ids) => (cards) => cards.sort("work", ids, ["sub", "or", "r1"]), board = { ...was, "mm:other": ["c2"] };
    const [first, second] = POOL().steps, cell = { steps: [first, second, local("mm:other")] }, cloud = { steps: [first, { ...second, model: "gpt-large" }, local("mm:old")] };
    for (const [theirs, ids] of [[cell, ["r1", "sub", "or"]], [cloud, ["or", "sub", "r1"]], [cloud, ["sub", "r1", "or"]]]) {
      const [kept, bodies, said] = await beside(theirs, carry(...ids), board);
      assert.deepEqual([kept, bodies.length, said], [false, 1, ["staleCopyNotSaved"]],
        `the row carried is another one by now under the same number (${ids.join(" ")}): it does not take the place the first one was carried to`);
    }
    const [kept, [, again], said] = await beside(cloud, carry("r1", "sub", "or"), board);
    assert.deepEqual([kept, again.pool.steps.map((s) => s.id), said], [true, ["r1", "or", "sub"], ["staleCopyRetried"]],
      "another row than the carried one is new under a number set free: the carry stands, and the new row keeps its place as every new one does");
  }
  delete globalThis.__stubReturns["utils.isStaleCopy"];
  st.setTopology(null);
}

console.log("pools UI OK: the words of the proxy's reasons, writes of what the pool keeps, a field saved or left as it is, deletion with affected clients, the order a carried step leaves, an edit beside another window's");
'''


def proxy_reasons():
    """The reasons the proxy gives a row, read from its own source: each `"reason": "<word>"` it
    gives a row and the words it gives a provider's status. The board's table of words
    (PoolCards.REASONS) is pinned against this list, so a reason added to the proxy without words
    — or words kept for a reason the proxy no longer gives — turns this snapshot red."""
    folder = ROOT / "rust" / "crates" / "proxy" / "src" / "pool_steps"
    src = "".join(path.read_text(encoding="utf-8") for path in folder.glob("*.rs") if path.name != "tests.rs")
    calls = re.findall(r'\b(?:un)?fit\((.*)', src)
    words = {word for call in calls for word in re.findall(r'"([a-z_]+)"', call)}
    # So is a reason said by a constant (issue #772). Two of these are a look's own (`nextRows`): what the last request found is never said with them.
    constants = dict(re.findall(r'const ([A-Z_]+): &\'static str = "([a-z_]+)";', src))
    words |= {constants[name] for call in calls for name in re.findall(r'Self::([A-Z_]+)', call) if name in constants} - {"unread", "turned_away"}
    words |= set(re.findall(r'\d{3} => \("([a-z_]+)", ', src))
    # A reason chosen in a helper and handed to `unfit(reason)` is the same fact as a literal in the
    # call: the picture rule answers `Sight::Blind("media_unsupported")` from `sight` (it answered
    # `Some(...)` from `cannot_read` before the board's reader read for a row). A snapshot that read
    # only the literals inside `unfit(` asked the board for no words for it, and the row showed
    # "Unavailable" while the guard stayed green.
    words |= set(re.findall(r'(?:Some|Blind)\("([a-z_]+)"\)', src))
    return sorted(words)


def main():
    node = find_node()
    if not node:
        raise SystemExit("node required")
    reasons = proxy_reasons()
    if len(reasons) < 10:
        raise SystemExit(f"pools UI FAILED: the proxy's reasons could not be read from pool_steps.py ({reasons})")
    probe = ROOT / "scripts" / ".probe_pools.tmp.mjs"
    probe.write_text(PROBE.replace("__PROXY_REASONS__", json.dumps(reasons)))
    try:
        harness = ROOT / "scripts" / "_js_harness.mjs"
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,utils,dialogs"}, capture_output=True, text=True, timeout=30)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
