#!/usr/bin/env python3
"""Real request badges: absence, explicit switches, budgets, adaptation and concurrent request IDs. Harness functions only orchestrate this stateless module test."""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
import "./_js_globals.mjs";
import assert from "node:assert/strict";
const { translate } = await import("../static/js/i18n-data.js");
globalThis.__stubReturns = {"i18n.t": (key, vars = {}) => translate("en", key, vars)};
const { RequestReasoning: R } = await import("../static/js/request-reasoning.js");
assert.equal(R.label({}), "No data");
assert.equal(R.label({request: {reasoning: {mode: "default"}}}), "Default");
assert.notEqual(R.label({}), R.label({reasoning: {asked: {mode: "off"}}}));
assert.match(R.words({mode: "on", effort: "minimal"}), /On.*minimal/);
assert.match(R.words({mode: "specified", budgetTokens: 0}), /budget 0 tokens/);
assert.match(R.words({mode: "specified", budgetTokens: 1}), /budget 1 token$/);
const changed = {reasoning: {asked: {mode: "on", effort: "high"}, sent: {mode: "on", effort: "low"}}};
assert.match(R.label(changed), /high → .*low/);
assert.match(R.details(changed), /Requested by client.*high.*Forwarded to engine.*low/s);
assert.match(R.badge({reasoning: {asked: {mode: "unknown", effort: '<script>"'}}}), /&lt;script&gt;&quot;/);
const row = (id, mode) => ({id, routedOutputId: "model-a", phase: "upstream", reasoning: {asked: {mode}}});
const agents = {alice: {active: [row("one", "on"), row("two", "off")]}, bob: {active: [row("three", "default"), {...row("other", "on"), routedOutputId: "model-b"}]}};
assert.equal(R.active("model-a", agents).length, 3);
const html = R.requestsHtml("model-a", agents);
assert.equal((html.match(/data-reasoning-request=/g) || []).length, 3);
assert.match(html, /data-reasoning-request="one"/);
assert.match(html, /data-reasoning-request="two"/);
assert.match(html, /data-reasoning-mode="off"/);
assert.match(R.requestsHtml(null, {}, true), /did not report/);
assert.equal(R.requestsHtml(null, {}, false), "");
console.log("request reasoning: absence, adaptation, budget and parallel-request checks passed");
'''

def main():
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts/.probe_request_reasoning.tmp.mjs"
    probe.write_text(PROBE)
    try:
        result = subprocess.run(probe_args(node, ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n"},
                                capture_output=True, text=True, timeout=30)
        print(result.stdout, end="")
        print(result.stderr, end="")
        return result.returncode
    finally:
        probe.unlink(missing_ok=True)

if __name__ == "__main__":
    raise SystemExit(main())
