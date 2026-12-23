#!/usr/bin/env python3
"""The parts the steps of the launch block are drawn of, by value (static/js/stage-parts.js, issue #747).

The owner's choice of 2026-12-22, «2 · Одна карточка»: a row of facts over what a step holds, and one card whose parts stand one under another.
The Model step takes them; the engine's step (#748) and the quant's (#749) take the same ones. Pinned here, each claim with its negative:
  * the facts: a caption and its value, the hover the whole of it; a fact with no words is not there; a value nobody knows says so;
  * the card: its parts in their order, each named; a part with no body is one line; only one where nothing is written is quiet;
  * what a step hands them is text, never markup — but for what it says is markup (`beside`, `body`, `more`, `end`, `mark`);
  * how a saved build's part is changed (stage-change.js): where there is nothing to change it to, the words alone, and no press. What it says in each
    state of the build is test_js_engine_step.py's.

What it looks like is test_model_texts_css.py, test_model_links_css.py and, in a real Chrome, test_js_model_card_chrome.py.

Run: python3 scripts/test_js_stage_parts.py
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r"""
import "./_js_globals.mjs";
import assert from "node:assert/strict";
const { StageParts } = await import("../static/js/stage-parts.js");
const known = { id: "size", word: "Size", text: "17.6 GiB", tip: "acme/Q4 · 17.6 GiB", state: "known" };

// The facts.
const one = (fact, more) => StageParts.factsHtml([fact], more);
assert.equal(one(known), '<div class="stage-facts" ><dl><div data-t="machine-build-fact" data-t-id="size" data-t-state="known" title="acme/Q4 · 17.6 GiB">'
  + '<dt><bdi>Size</bdi></dt><dd><bdi>17.6 GiB</bdi></dd></div></dl></div>', "its words are laid out by themselves, or in Arabic a number in them stands on its wrong side");
assert.match(one({ ...known, tip: "" }), /title="17\.6 GiB"/, "a fact with no hover of its own has its words there: a long one is cut in its line");
assert.match(one({ ...known, text: "not known", state: "unknown" }), /data-t-state="unknown"/, "a value nobody knows is told from one that is known");
for (const nothing of [null, undefined, { ...known, text: "" }]) assert.equal(one(nothing), '<div class="stage-facts" ><dl></dl></div>', "negative: a fact with no words has no caption either");
const row = StageParts.factsHtml([{ ...known, id: "a" }, null, { ...known, id: "b" }], { attrs: 'data-t="x"', more: "<i>mark</i>", end: "<nav></nav>" });
assert.match(row, /^<div class="stage-facts" data-t="x">/);
assert.deepEqual([...row.matchAll(/data-t-id="(\w)"/g)].map((m) => m[1]), ["a", "b"], "in the order they were given");
assert.ok(row.endsWith("</dl><i>mark</i><nav></nav></div>"), "what stands beside the facts, then the links at the end");
const sharp = one({ ...known, word: "<b>", text: 'a"<i>', tip: '"><script>' });
assert.ok(sharp.includes("<dt><bdi>&lt;b&gt;</bdi></dt><dd><bdi>a&quot;&lt;i&gt;</bdi></dd>") && sharp.includes('title="&quot;&gt;&lt;script&gt;"'), "a fact's words are text, never markup");

// The card.
const part = (over = {}) => ({ mark: "<svg/>", word: "Note", attrs: 'data-t="p"', ...over });
const card = StageParts.cardHtml([part({ body: "<p>said</p>", beside: "<button/>" }), part({ word: "Params", beside: "none", quiet: true }), part({ word: "Comment", beside: "reading" })], 'data-t="c"');
assert.match(card, /^<div class="stage-card" data-t="c">/);
assert.deepEqual([...card.matchAll(/<section class="([^"]*)" data-t="p">/g)].map((m) => m[1]), ["stage-part", "stage-part is-line is-quiet", "stage-part is-line"],
  "a written part, one where nothing is written — one line and quiet —, and one nobody has read: one line, and not quiet");
assert.deepEqual([...card.matchAll(/<b>(\w+)<\/b>/g)].map((m) => m[1]), ["Note", "Params", "Comment"], "each part named, in the order they were given");
assert.equal((card.match(/stage-part-body/g) || []).length, 1, "negative: a part of one line has no empty body under it");
assert.ok(card.includes('<span class="stage-part-mark" aria-hidden="true"><svg/></span><b>Note</b><button/></div><div class="stage-part-body"><p>said</p></div></section>'),
  "the mark, the name and the press in one line, the text under them");
assert.ok(StageParts.cardHtml([part({ word: "<i>" })]).includes("<b>&lt;i&gt;</b>"), "a part's name is text, never markup");

// How a saved build's part is changed.
const { StageChange } = await import("../static/js/stage-change.js");
const press = (state, attrs) => ({ state, live: true, stops: true, attrs, why: "", about: "" });
const change = (more) => StageChange.part("Change the quant", { fix: press("on", "data-fix"), power: press("running", "data-stop") }, more);
assert.deepEqual([...change().beside.matchAll(/<button [^>]*(data-stop|data-fix)/g)].map((m) => m[1]), ["data-stop", "data-fix"], "the two switches' own presses");
assert.equal(change({ only: "<only> this one" }).beside, '<span class="stage-change"><span data-t="machine-build-change-words" data-t-state="only">&lt;only&gt; this one</span></span>',
  "nothing to change to: said, and nothing is pressed");
assert.equal(change({ only: "" }).beside, change().beside, "negative: nothing said of it, the presses stay");
console.log("stage parts OK: the row of facts, the one card and how a part is changed, by value, with their negatives");
"""


def main():
    node = find_node()
    if node is None:
        print("stage parts: SKIPPED — no node")
        return 0
    path = ROOT / "scripts" / ".probe_stage_parts.tmp.mjs"
    path.write_text(PROBE, encoding="utf-8")
    try:
        done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path), capture_output=True, text=True, cwd=ROOT, timeout=60,
                              env={**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": ""})
    finally:
        path.unlink(missing_ok=True)
    print((done.stdout + done.stderr).strip())
    return done.returncode


if __name__ == "__main__":
    sys.exit(main())
