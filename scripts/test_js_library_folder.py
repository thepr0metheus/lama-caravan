#!/usr/bin/env python3
"""Actual library-folder.js: where the library lies on a machine, asked of the operator and looked at by its scout first (issue #119).

The owner, 2026-11-15, on a Mac with no library: the box showed "/mnt/models" in grey, Next went on with the box empty, the last question showed
"/mnt/models" as the path chosen, and only the refusal after it said there was no such folder. LibraryFolder is the question now: the box holds
the library the machine knows, as a value; its placeholder is an example for the machine's system, or none; Next is off while the box is empty;
and the scout looks at the folder before the dialog lets it go.

Pinned, by value: the example by system, and none for a system the page has no example for; what the page says of every answer of the look —
there (marked, named, unmarked, empty, counted up to a bound), not there, a file, not a full path, silent, a scout of before, one that could not
be asked, and an answer this page does not know — and which of them let the operator go on; the request the look sends; the options the question
passes to the dialog, and what it resolves. The words in all the languages, each with the holes the code fills.

The module is loaded FOR REAL, with utils.js; i18n (English words, filled in as the board fills them) and the dialog are stand-ins; the network
is the harness's.

Run: python3 scripts/test_js_library_folder.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
LANGS = sorted(p.stem for p in (ROOT / "static" / "js" / "i18n").glob("*.js"))
#: The words of the question and of the look, with the holes the code fills in each.
HOLES = {"libraryPathNeeded": "", "libraryLooking": "host", "libraryLookLater": "", "libraryLookFailed": "words", "libraryLookOldScout": "host",
         "libraryLookMissing": "host", "libraryLookFile": "host", "libraryLookRelative": "", "libraryLookSilent": "host", "libraryLookUnknown": "word",
         "libraryLookEmpty": "host", "libraryLookUnmarked": "host,n", "libraryLookMarked": "host,n", "libraryLookNamed": "host,n,name"}

PROBE = r'''
import "./_js_globals.mjs";
import assert from "node:assert/strict";
const en = (await import("../static/js/i18n/en.js")).default;
const prompted = [];
let typed = null;
globalThis.__stubReturns = {
  "i18n.t": (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, name) => (vars[name] === undefined ? `{${name}}` : vars[name])),
  // The dialog as its gate settles it (pinned by scripts/test_js_dialogs.py): the check is asked about the words, and a no is a step back.
  "dialogs.appPrompt": async (message, opts) => {
    const entry = { message, opts, checked: null };
    prompted.push(entry);
    if (typed === null || (opts.needed && !String(typed).trim())) return null;
    entry.checked = await opts.check(typed);
    return entry.checked.ok === true ? typed : null;
  },
};
const { LibraryFolder } = await import("../static/js/library-folder.js");
const pass = [];
const eq = (got, want, why) => { assert.deepEqual(got, want, why + ` (got ${JSON.stringify(got)})`); pass.push(why); };
const LATER = " The folder is checked once more when the cache turns off.";
const folder = (extra) => ({ ok: true, hostId: "h1", look: { ok: true, path: "/Volumes/lib", state: "folder", marked: true, name: "Main", models: 12, more: false, ...extra } });
const verdict = (answer, error) => LibraryFolder.verdict("Box", answer, error);

// ── the example by the machine's system ──
eq([LibraryFolder.example("darwin"), LibraryFolder.example("linux")], ["/Volumes/…", "/mnt/…"], "a Mac's example is under /Volumes, a Linux machine's under /mnt — each visibly an example");
eq(["windows", "", undefined, null, "toString", "__proto__", "Darwin"].map((said) => LibraryFolder.example(said)), ["", "", "", "", "", "", ""],
   "negative: a system the page has no example for, or none said, gets no placeholder at all — never another system's path");

// ── what the page says of the look ──
eq(verdict(folder()), { state: "library", lets: true, words: "The folder is there on Box: it is the caravan's library “Main”; models in it: 12." },
   "there, with the caravan's mark and its name: said, and he goes on");
eq(verdict(folder({ name: "" })).words, "The folder is there on Box: it is the caravan's library; models in it: 12.", "a mark that gives no name: the library, unnamed");
eq(verdict(folder({ marked: false, models: 3 })), { state: "unmarked", lets: true, words: "The folder is there on Box; models in it: 3. The caravan's library mark is not at its top: make sure it is the library." },
   "there with models but no mark: he goes on, told to make sure");
eq(verdict(folder({ models: 0 })), { state: "empty", lets: true, words: "The folder is there on Box, but no models lie in it: is the library mounted there? With the cache off, no model would start on this machine." },
   "there and empty — an unmounted share's folder: said plainly, with what it would cost");
eq([verdict(folder({ models: 5000, more: true })).words, verdict(folder({ models: 0, more: true, marked: false })).state],
   ["The folder is there on Box: it is the caravan's library “Main”; models in it: 5000+.", "unmarked"],
   "a count that stopped at its bounds says at least so many, and none found so far is not an empty folder");
for (const [state, words] of [
  ["missing", "There is no such folder on Box. Is the library mounted? Type the folder where it is mounted."],
  ["file", "On Box this is a file, not a folder."],
  ["relative", "This is not a full path: a full path starts with /."],
  ["silent", "The folder on Box did not answer in 5 seconds: is its share still mounted?"],
]) {
  eq(verdict({ ok: true, hostId: "h1", look: { ok: true, path: "/x", state } }), { state, lets: false, words }, `negative: ${state} — the box stays open, the scout's answer in words`);
}
eq(verdict({ ok: true, hostId: "h1", look: null }),
   { state: "unchecked", lets: true, words: `The folder is not checked: the scout of Box cannot look at folders yet — update it from the … menu.${LATER}` },
   "a scout of before cannot look: not checked, said so — never a folder found, nor one missing — and the scout's last word stands");
eq(verdict(null, new Error("h1 unreachable: timed out")), { state: "unchecked", lets: true, words: `The folder is not checked: h1 unreachable: timed out.${LATER}` },
   "a look that could not be asked: not checked, with its reason");
for (const [look, word, why] of [
  [{ ok: true, path: "/x", state: "deep" }, "deep", "a state this page does not know"],
  [{ ok: true, path: "/x", state: "folder" }, "folder", "a folder with no count"],
  [{ ok: true, path: "/x", state: "folder", models: -1 }, "folder", "a count below zero"],
  [{ ok: true, path: "/x", state: "folder", models: "12" }, "folder", "a count in text"],
  [undefined, "—", "an answer with no look in it"],
]) {
  eq(verdict({ ok: true, hostId: "h1", look }), { state: "unchecked", lets: true, words: `The folder is not checked: the scout said “${word}”, which this page does not know.${LATER}` },
     `negative: ${why} is no folder found — not checked, named, never guessed`);
}

// ── the look's request ──
{
  globalThis.__fetchCalls.length = 0;
  globalThis.__fetchReply = { "/api/topology/client-llama/cache-library?hostId=h%201&path=%2FVolumes%2Fmy%20lib%20%26%20more": folder() };
  const seen = await LibraryFolder.look("h 1", "Box", "/Volumes/my lib & more");
  eq([globalThis.__fetchCalls.map((c) => [c.method, c.path]), seen.state],
     [[["GET", "/api/topology/client-llama/cache-library?hostId=h%201&path=%2FVolumes%2Fmy%20lib%20%26%20more"]], "library"],
     "the machine and the folder go escaped whole — a space and an ampersand too — and the answer becomes a verdict");
  globalThis.__fetchReply = { [globalThis.__fetchCalls[0].path]: { __status: 404, error: "no scout has reported for host h 1" } };
  eq((await LibraryFolder.look("h 1", "Box", "/Volumes/my lib & more")).words, `The folder is not checked: no scout has reported for host h 1.${LATER}`,
     "negative: the controller's refusal is a look that did not happen, in its words");
}

// ── the question ──
{
  const line = { id: "h1", name: "Box", platform: "darwin", library: "" };
  typed = " /Volumes/lib ";
  globalThis.__fetchReply = { "/api/topology/client-llama/cache-library?hostId=h1&path=%2FVolumes%2Flib": folder() };
  const named = await LibraryFolder.ask(line, "Next");
  const opts = prompted[0].opts;
  eq([prompted[0].message, opts.value, opts.placeholder, opts.example, opts.confirmLabel, opts.needed, opts.checking],
     ["Where does the library lie on Box? The full path of the folder on that machine:", "", "/Volumes/…", true, "Next", "Type the full path of the folder first.", "Looking at the folder on Box…"],
     "the question: an empty box with the Mac's example, which Tab does not take; Next waits for a path and says why; while the scout looks, it says so");
  eq([named.path, named.seen.state, prompted[0].checked], ["/Volumes/lib", "library", { ok: true, words: "The folder is there on Box: it is the caravan's library “Main”; models in it: 12." }],
     "the scout looks at the trimmed path, and the question resolves with it and what was found");
  prompted.length = 0;
  typed = "/mnt/lib";
  globalThis.__fetchReply = { "/api/topology/client-llama/cache-library?hostId=h1&path=%2Fmnt%2Flib": folder() };
  await LibraryFolder.ask({ ...line, platform: "linux", library: "/mnt/lib" }, "Save");
  eq([prompted[0].opts.value, prompted[0].opts.placeholder, prompted[0].opts.confirmLabel], ["/mnt/lib", "/mnt/…", "Save"],
     "a library the machine knows stands in the box as a value — the placeholder stays an example");
  for (const [word, reply, why] of [[null, folder(), "stepped back"], ["   ", folder(), "an empty box"],
                                    ["/nope", { ok: true, hostId: "h1", look: { ok: true, path: "/nope", state: "missing" } }, "a folder that is not there"]]) {
    prompted.length = 0;
    typed = word;
    globalThis.__fetchReply = { "/api/topology/client-llama/cache-library?hostId=h1&path=%2Fnope": reply };
    eq(await LibraryFolder.ask(line, "Next"), null, `negative: ${why} — no folder comes back`);
  }
}

// ── the words ──
{
  const langs = JSON.parse(process.env.LANGS), want = JSON.parse(process.env.HOLES);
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
console.log(`js library-folder OK: ${pass.length} pins — the example, the verdicts, the look's request, the question, the words`);
'''


def main():
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_library_folder.tmp.mjs"
    probe.write_text(PROBE)
    try:
        harness = ROOT / "scripts" / "_js_harness.mjs"
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs", "LANGS": json.dumps(LANGS),
                                     "HOLES": json.dumps(HOLES), "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=90)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
