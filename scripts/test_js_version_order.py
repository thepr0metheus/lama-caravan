#!/usr/bin/env python3
"""Which version of an engine stands first, by value (static/js/version-order.js, issue #748).

The build window's tile of an engine and the engine's step of a saved build stand the newest version first. Pinned here, on the shapes of
version the engines give themselves, each claim with its negative:
  * the numbers are compared one after another, as numbers: 0.10.0 before 0.8.0, b12232 before b10743;
  * a commit's hash is no number, with git's «g» or without it, whatever it begins with; llama.cpp's «b1000000» is a build's number;
  * equal numbers, a version without numbers and an ID without a version: the ID with the greater number first, and the greater as a number —
    E10 before E9;
  * whatever order the cards come in, they leave in the same one, and the array handed in stays as it was.

Run: python3 scripts/test_js_version_order.py
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r"""
import assert from "node:assert/strict";
const { VersionOrder } = await import("../static/js/version-order.js");

/** The order the cards leave in, whichever of the two ways they came. */
const order = (...cards) => {
  const rows = cards.map(([key, version]) => ({ key, version }));
  const [there, back] = [rows, [...rows].reverse()].map((from) => VersionOrder.newestFirst(from).map((card) => card.key).join(" "));
  assert.equal(there, back, "the order does not hang on the order the cards came in");
  return there;
};

// The versions of the four engines that have more than one, as the coordinator read them out by the rule of the task.
assert.equal(order(["E22", "0.6.0"], ["E33", "0.8.0"], ["E21", "0.10.0"]), "E21 E33 E22", "0.10.0 is newer than 0.8.0: numbers, not letters");
assert.equal(order(["E6", "v0.2.19"], ["E7", "v0.2.28"], ["E32", "v0.2.33"]), "E32 E7 E6");
assert.equal(order(["E2", "v1.1.0"], ["E3", "v1.1.1"]), "E3 E2");
assert.equal(order(["E4", "prism-b10743-adfffbe"], ["E5", "prism-b12232-f702476"]), "E5 E4", "a build's number is a number, the hash after it is not");

// A hash decides nothing: the numbers before it do, and with none left the ID's own number does.
assert.equal(order(["E1", "n1.7-release-19-gd2b7e75"], ["E2", "n1.7-release-20-g0000001"]), "E2 E1");
assert.equal(order(["E1", "9999999a"], ["E2", "0.1.0"]), "E2 E1", "a hash that begins with digits is not version 9999999");
assert.equal(order(["E5", "3428dfd"], ["E6", "b6a6aca"], ["E7", "074ca6d"]), "E7 E6 E5", "nothing but hashes: the ID made last first");
assert.equal(order(["E8", "prism-b12232-0e12345"], ["E9", "prism-b12232-f702476"]), "E9 E8", "one build, two hashes: equal");
assert.deepEqual(["b1000000", "b10743", "v1.1.0", "n1.7-release-19-gd2b7e75", "v0.2.20-poly.15", "20261204", "t0002", "latest"].map((version) => VersionOrder.numbers(version)),
  [[1000000], [10743], [1, 1, 0], [1, 7, 19], [0, 2, 20, 15], [20261204], [2], []], "negative: a build's number of seven digits is no hash, nor is a day");

// Equal, or nothing to compare.
assert.equal(order(["E9", "1.0"], ["E10", "1.0.0"], ["E11", "v1"]), "E11 E10 E9", "a number not said is nought, and E10 is greater than E9");
assert.equal(order(["E25", ""], ["E26", ""], ["E27", undefined]), "E27 E26 E25", "IDs without a version");
assert.equal(order(["E30", ""], ["E2", "0.0.1"]), "E2 E30", "a version before no version, however late the ID was made");
assert.equal(order(["E30", "nightly"], ["E31", "stable"]), "E31 E30", "words with no number are no order");
assert.equal(order(["E1", "v0.2.20-poly.15"], ["E2", "v0.2.20"], ["E3", "v0.2.20-poly.9"]), "E1 E3 E2");

const given = Object.freeze([{ key: "E1", version: "1" }, { key: "E2", version: "2" }]);
assert.deepEqual(VersionOrder.newestFirst(given).map((card) => card.key), ["E2", "E1"]);
assert.deepEqual(given.map((card) => card.key), ["E1", "E2"], "negative: the array handed in keeps its order");
assert.deepEqual(VersionOrder.newestFirst([]), []);
console.log("version order OK: the numbers one after another, a hash is none of them, then the ID made last");
"""


def main():
    node = find_node()
    if node is None:
        print("version order: SKIPPED — no node")
        return 0
    path = ROOT / "scripts" / ".probe_version_order.tmp.mjs"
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
