#!/usr/bin/env python3
"""Actual last-copy.js: what a page says of the last copy of a model before copies are deleted on a machine, and after.

A scout deletes by itself only what the library has, and names what stays. The windows promised the opposite: "the library keeps the models" was said over a copy no
library had. LastCopy is the one place of these words now: the sentence of a window by what the machine's scout does, the names of what stayed after the press, the
refusal to leave a folder, and what the window of one model says before a person deletes its copy.

Pinned, by value: the sentence where the scout keeps such copies, and the one where it does not say that it does; what stayed, by its reason (copy-reasons.js), with its
size, and a long list cut; how long a line with names stands; a refusal by its key, and one in the scout's words; the question about one model, and every answer that is no
answer; where else a whole copy lies; the sentence made of the two. The words of the machine are read out of its rules, and the sentences in all the languages, each with the
holes the code fills.

The module, i18n.js and utils.js are loaded FOR REAL; the network and the toast are the harness's.

Run: python3 scripts/test_js_last_copy.py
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
#: The words, with the holes the code fills in each.
HOLES = {"modelLastCopiesStay": "", "modelLastCopiesKeepFolder": "", "modelLastCopiesKeepOld": "", "modelLastCopiesGo": "",
         "modelCopiesStayed": "why", "modelFolderKeepsCopies": "why", "modelFolderIsLibrary": "folder", "modelFolderUnasked": "folder",
         "modelCopiesNone": "models", "modelCopiesItself": "models", "modelCopiesOther": "models", "modelCopiesWritten": "models", "modelCopiesUnknown": "models",
         "modelCopyInLibrary": "", "modelCopyNotThere": "", "modelCopyItself": "", "modelCopyOther": "", "modelCopyWritten": "", "modelCopyUntold": "",
         "modelCopyElsewhere": "hosts", "modelCopyLast": "", "modelCopyMaybeLast": ""}
#: Every word a machine says such a copy by, as its rules have them: a page with no sentence for one says that nobody knows.
RULES = (ROOT / "rust" / "crates" / "rules" / "src" / "kept_copies.rs").read_text(encoding="utf-8")
WORDS = {name: re.search(rf'pub const {name}: &\'static str = "(\w+)";', RULES).group(1)
         for name in ("NONE", "ITSELF", "OTHER", "WRITTEN", "UNKNOWN", "FOLDER_KEEPS", "FOLDER_IS_LIBRARY", "FOLDER_UNASKED", "FOLDER")}

PROBE = r'''
import "./_js_globals.mjs";
import assert from "node:assert/strict";
const spoken = [];
const toastEl = { classList: { add() {}, remove() {} }, set textContent(words) { spoken.push(words); }, get textContent() { return spoken.at(-1) ?? ""; } };
globalThis.__fields = { toast: toastEl };
const { LastCopy } = await import("../static/js/last-copy.js");
const { refusalSaid } = await import("../static/js/utils.js");
const { CopyReasons } = await import("../static/js/copy-reasons.js");
const WORDS = JSON.parse(process.env.WORDS);
const pass = [];
const eq = (got, want, why) => { assert.deepEqual(got, want, why + ` (got ${JSON.stringify(got)})`); pass.push(why); };
const size = (bytes) => `${bytes} B`;

// ── before the press ──
eq(LastCopy.before({ keepsLastCopies: true }, "modelLastCopiesStay"), "Copies the library does not have stay on the disk.", "a scout that keeps such copies: the window says so");
const GO = "The scout of this machine is an old one: when it deletes, it does not check whether the library has the copies. Update the scout first.";
eq([undefined, null, {}, { keepsLastCopies: false }, { keepsLastCopies: "true" }, { keepsLastCopies: 1 }].map((facts) => LastCopy.before(facts, "modelLastCopiesStay")), Array(6).fill(GO),
   "negative: a scout that does not say that it keeps them is not trusted to: the window promises nothing and says what to do");

// ── after it ──
const kept = (name, pair, sizeBytes = 4) => ({ name, sizeBytes, pair });
eq([undefined, null, {}, { removed: 3 }, { kept: [] }, { kept: "a" }].map((result) => LastCopy.stayed(result, size)), Array(6).fill(""), "nothing stayed, or a scout of before that says nothing of it: no line");
eq(LastCopy.stayed({ kept: [kept("a", "none", 7), kept("b", "none", 5)] }, size), "These copies stayed on the disk. The library does not have the file: a (7 B), b (5 B).",
   "what the library lacks, by name and size");
eq(Object.keys(CopyReasons.KEYS), [WORDS.NONE, WORDS.ITSELF, WORDS.OTHER, WORDS.WRITTEN, WORDS.UNKNOWN], "every word of a machine has a sentence here, and the worst is read first");
eq(LastCopy.stayed({ kept: Object.keys(CopyReasons.KEYS).reverse().map((word, at) => kept(`m${at}`, word)) }, size),
   "These copies stayed on the disk. The library does not have the file: m4 (4 B). These are the library's own files: m3 (4 B). The library has another file, or only a part of it: m2 (4 B). "
   + "The file in the library was written less than 10 minutes ago: m1 (4 B). The caravan could not tell whether the library has the file: m0 (4 B).",
   "each by its own reason, in one order whatever the machine's is");
eq(LastCopy.stayed({ kept: [kept("a", "unknown"), kept("b", "none"), kept("c", "later"), kept("d", "toString"), kept("e")] }, size),
   "These copies stayed on the disk. The library does not have the file: b (4 B). The caravan could not tell whether the library has the file: a (4 B), c (4 B), d (4 B), e (4 B).",
   "negative: a reason this page does not know is not called absent from the library");
const many = (n) => LastCopy.stayed({ kept: Array.from({ length: n }, (_, at) => kept(`m${at + 1}`, "none")) }, size);
eq([many(8).endsWith("m8 (4 B)."), many(9).endsWith("m8 (4 B), +1."), many(9).includes("m9")], [true, true, false], "eight names in a line, and how many more there are");
eq(LastCopy.after("Freed 3", { kept: [kept("a", "none")] }, size), "Freed 3. These copies stayed on the disk. The library does not have the file: a (4 B).", "the line of a clearing, and then what stayed");
eq(LastCopy.after("Freed 3", { kept: [] }, size), "Freed 3", "negative: nothing stayed — the line is as it was");
const told = (say) => { spoken.length = 0; say(); return [...spoken]; };
eq([told(() => LastCopy.say("Freed 3", { kept: [kept("a", "none")] }, size)), told(() => LastCopy.say("Freed 3", {}, size))].map((said) => said.join()),
   ["Freed 3. These copies stayed on the disk. The library does not have the file: a (4 B).", "Freed 3"], "the same line in the toast, which stands as long as it takes to read");

// ── a refusal: every page shows it by the message `api()` makes of the answer ──
const refused = (key, params) => refusalSaid({ ok: false, error: "h1: words of the scout", key, params });
eq(refused(WORDS.FOLDER_KEEPS, { unknown: "c", none: "a, b, +2" }),
   "The folder stays, and nothing was deleted. The library does not have the file: a, b, +2. The caravan could not tell whether the library has the file: c. Move the folder together with its files.",
   "a folder that keeps such copies: said in the page's words, with their names, by each reason");
eq(refused(WORDS.FOLDER_IS_LIBRARY, { [WORDS.FOLDER]: "/mnt/lib" }),
   "The folder /mnt/lib lies in the library or holds one: the files there are not copies. Nothing was changed. Choose another folder for the copies.", "a folder of the library is no folder for the copies, and says which it is");
eq(refused(WORDS.FOLDER_UNASKED, { [WORDS.FOLDER]: "/mnt/lib" }),
   "The caravan could not tell whether the folder /mnt/lib lies in the library. Nothing was deleted. Try again later.", "nor are the files of one nobody could tell of deleted");
eq([refused(WORDS.FOLDER_KEEPS, { later: "a" }), refused(WORDS.FOLDER_KEEPS, {}), refused(WORDS.FOLDER_KEEPS), refused()], Array(4).fill("h1: words of the scout"),
   "negative: with no reason this page knows there is no sentence with a hole in it: the machine's own words stand, as in any refusal without a key");

// ── one model ──
const DOOR = "/api/topology/client-llama/cache-work-pair?hostId=h%201&name=org%2Fa%20b%2Fq4";
const look = async (reply) => { globalThis.__fetchReply = { [DOOR]: reply }; globalThis.__fetchCalls.length = 0; return LastCopy.look("h 1", "org/a b/q4"); };
const said = (pair) => ({ ok: true, hostId: "h 1", look: { ok: true, name: "org/a b/q4", pair } });
const answers = [];
for (const pair of ["there", ...Object.keys(CopyReasons.KEYS), null]) answers.push(await look(said(pair)));
eq([answers, globalThis.__fetchCalls.map((c) => [c.method, c.path])], [["there", "none", "itself", "other", "written", "unknown", null], [["GET", DOOR]]], "the machine is asked once, its name and the model's escaped whole, and its word is the answer");
const lost = [];
for (const reply of [said(undefined), said("yes"), said(""), { ok: true, hostId: "h 1", look: null }, { ok: true }, { __status: 502, error: "no answer" }, { __status: 404, error: "no such machine" }]) lost.push(await look(reply));
eq(lost, Array(7).fill("unknown"), "negative: a scout of before, a silent machine and a word this page does not know leave it unknown — never «the library has it»");

const files = ["org/a/q4/a-1.gguf", "org/a/q4/a-2.gguf"];
const row = { name: "org/a/q4", files, fileFacts: files.map((file, i) => ({ file, bytes: 3 + 2 * i })), bytes: 8, complete: true };
const machine = (id, { inventory, chosen = true, files, name = id.toUpperCase() } = {}) => ({ id, name, modelCache: { work: { chosen, ...(inventory ? { inventory } : {}) }, copies: files ? { files } : undefined } });
const other = (copy) => machine("h2", { inventory: [copy] });
const warning = (node, here = row) => LastCopy.ofOne("none", LastCopy.elsewhere([node], "h1", here));
const maybe = "The library does not have this model in full. This may be the last copy.";
const one = (file, bytes) => ({ ...row, files: [file], fileFacts: [{ file, bytes }], bytes });
const main = one("org/a/q4/main.gguf", 2048);
eq(warning(other(one("org/a/q4/other.gguf", 4096)), main), maybe, "a complete folder of the same name can hold a different model");
eq(warning(machine("h2", { files: main.files }), main), maybe, "the cache lists even an empty file under the same path");
eq(warning(machine("h1", { inventory: [row], files })), maybe, "the cache here cannot vouch for the files either");
eq(warning(other(one(main.files[0], 4096)), main), maybe, "a file of another size does not give this one back");
eq(warning(other({ ...row, fileFacts: files.map((file) => ({ file, bytes: 4 })) })), maybe, "the same total can hide two different parts");
const old = { ...row, fileFacts: undefined };
eq([warning(other(old)), warning(other(row), old)], [maybe, maybe], "measurements are needed on both machines");
eq(warning(other({ ...row, fileFacts: row.fileFacts.slice(0, 1) })), maybe, "every part needs its own size");
eq(warning(other(one(files[0], 3))), maybe, "a complete group can still lack the second file");
const reversed = { ...row, files: [...files].reverse(), fileFacts: [...row.fileFacts].reverse() };
eq(LastCopy.elsewhere([machine("h1", { inventory: [row] }), other(reversed), machine("h3", { files })], "h1", row), ["H2"],
   "only another SSD with the same files and sizes is named, in either order");
eq(LastCopy.elsewhere([machine("h2", { inventory: [{ ...row, complete: false }] }), machine("h3", { inventory: [{ ...row, complete: undefined }] }), machine("h4", { inventory: [row], chosen: false }),
                       machine("h5", { files: [row.files[0]] }), machine("h6"), { id: "h7" }, null], "h1", row), null,
   "negative: half a copy, a folder that is not chosen, a part of the parts and a machine that says nothing are no copy");
eq([LastCopy.elsewhere(undefined, "h1", row), LastCopy.elsewhere([machine("h2", { files: ["x"] })], "h1", { ...row, files: [] })], [[], []], "negative: no machines, and a model of no files, are nowhere");

eq([LastCopy.ofOne("there", []), LastCopy.ofOne("there", ["H2"]), LastCopy.ofOne(null, [])], ["The copy in the library stays.", "The copy in the library stays.", ""],
   "the library has it: said; nothing of the copy came whole: there is none to speak of");
eq([LastCopy.ofOne("none", []), LastCopy.ofOne("none", ["H2", "H3"])],
   ["The library does not have this model in full. This is the last copy the caravan knows of.", "The library does not have this model in full. There is a copy of it on: H2, H3."],
   "the library lacks it: it is the last copy, unless another machine has one");
eq([LastCopy.ofOne("other", []), LastCopy.ofOne("itself", []), LastCopy.ofOne("other", ["H2"])],
   ["The library has another file under this name, or only a part of it. This is the last copy the caravan knows of.",
    "This is the library's own file: the folder of the copies lies in the library. This is the last copy the caravan knows of.",
    "The library has another file under this name, or only a part of it. There is a copy of it on: H2."],
   "another file, and the library's own: neither gives this copy back");
eq(LastCopy.ofOne("written", []), "The file in the library was written less than 10 minutes ago and may not be complete. This may be the last copy.",
   "a file that may be written still: nobody can tell yet");
eq([LastCopy.ofOne("unknown", []), LastCopy.ofOne("unknown", ["H2"])],
   ["The caravan does not know whether the library has this model. This may be the last copy.", "The caravan does not know whether the library has this model. There is a copy of it on: H2."],
   "negative: not known is not «the last», and not «the library keeps it» either");

// ── the words ──
{
  const langs = JSON.parse(process.env.LANGS), want = JSON.parse(process.env.HOLES), en = (await import("../static/js/i18n/en.js")).default;
  const holes = (s) => [...String(s).matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");
  const lacking = [], wrong = [], same = [];
  for (const lang of langs) {
    const m = (await import(`../static/js/i18n/${lang}.js`)).default;
    for (const [key, h] of Object.entries(want)) {
      if (!m[key]) { lacking.push(`${lang}.${key}`); continue; }
      if (holes(m[key]) !== h) wrong.push(`${lang}.${key}: ${holes(m[key])}`);
      if (lang !== "en" && m[key] === en[key]) same.push(`${lang}.${key}`);
    }
  }
  eq(lacking, [], `all ${Object.keys(want).length} words exist in all ${langs.length} languages`);
  eq(wrong, [], "every language fills the holes the code fills, and no other");
  eq(same, [], "no language is left with the English text");
}

for (const why of pass) console.log("  ok  " + why);
console.log(`js last-copy OK: ${pass.length} pins — the windows, what stayed, the refusal, one model, the words`);
'''


def main():
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_last_copy.tmp.mjs"
    probe.write_text(PROBE)
    try:
        harness = ROOT / "scripts" / "_js_harness.mjs"
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "", "LANGS": json.dumps(LANGS),
                                     "HOLES": json.dumps(HOLES), "WORDS": json.dumps(WORDS), "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=90)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
