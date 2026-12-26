#!/usr/bin/env python3
"""Actual cell-note.js: a cell's note on the machine's page (the owner, 2026-11-03: "I want to be able to sign the cells, to give them a comment of my own,
visible here") — since issue #104 in a saved assembly's Power node.

The note is the one the cell always had (`cellNotes` of the topology, `POST /api/topology/server-slot/note`): shown on its card and in its window, it
was not in its row. A cell is known by its id alone (cellId: `c<port>` for one made before 2026-11-07, `c` and 8 hex digits since) — it holds a port only
while it runs — so the notes are keyed, drawn, asked and sent by it. Pinned, by value: what the page holds as a cell's note (none, spaces, words, and
never a note kept under the old machine-and-port key); the line of a noted cell, escaped, with the hooks the binding finds and the page's name for
the cell, and no ✎ for one with none (it went with the row's old form; a note is written in the Settings node's details); the question — the present words in the box, the cell named as the row names it or by its id, the limit named — and what
is sent: the cell's id and the trimmed words (no machine, no port), empty to take the note off, nothing when nothing changed or the operator stepped
back; what is said after, and why a save was refused, in the reader's language; the binding of every hook under the page's root; the words in all six languages.

And what is typed and not saved yet (`NOTE_DRAFTS`, issue #764), wherever it was typed — in the details of an assembly or in that question: the page keeps it
by the cell's id until it is what the controller keeps; an empty field is an edit too; somebody else's note meanwhile takes nothing away and is told of; a
save takes away only what it sent, and a reading of the board that set out before its answer brings no old note back; a refusal leaves the words where they are.

The module is loaded FOR REAL with utils.js and state.js; i18n (English words, filled as the board fills them) and the dialogs are stand-ins; the network
and the toast are the harness's.

Run: python3 scripts/test_js_cell_note.py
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
KEYS = ["cellNoteChange", "cellNotePrompt", "cellNotePlaceholder", "cellNoteSave", "cellNoteSaved", "cellNoteRemoved", "cellNoteNow", "cellNoteNowNone", "cmdNotSavedYet",
        "noteHiddenMark", "engineMoveBuildGone", "hardwareNoteFailed", "onDemandNoAnswer", "authRoleViewer"]

PROBE = r'''
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import assert from "node:assert/strict";
const en = (await import("../static/js/i18n/en.js")).default;
const prompted = [], refreshes = [];
let typed = null;
globalThis.__stubReturns = {
  "i18n.t": (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, name) => (vars[name] === undefined ? `{${name}}` : vars[name])),
  // As the page words a refusal (i18n.js errorWords): by its key, where the controller names one, else in the controller's own sentence.
  "i18n.errorWords": (err) => (err?.data?.key ? (en[err.data.key] ?? `words of ${err.data.key}`) : String(err?.message)),
  "dialogs.appPrompt": async (message, opts) => { prompted.push({ message, opts }); return typeof typed === "function" ? typed(opts.value) : typed; },
};
const toastEl = { textContent: "", classList: { add() {}, remove() {} } };
globalThis.__fields = { toast: toastEl };
const spoken = [];
Object.defineProperty(toastEl, "textContent", { get() { return spoken.at(-1) ?? ""; }, set(v) { spoken.push(v); } });
const st = await import("../static/js/state.js");
const { CellNote, NOTE_DRAFTS } = await import("../static/js/cell-note.js");
const pass = [];
const pin = (cond, why) => { assert.ok(cond, why); pass.push(why); };
const eq = (got, want, why) => { assert.deepEqual(got, want, why + ` (got ${JSON.stringify(got)})`); pass.push(why); };
const ROUTE = "/api/topology/server-slot/note";
// The controller keeps the note as set_note does — trimmed, 280 characters of it — and answers what it kept.
const keeps = ({ body }) => { const { cellId, note } = JSON.parse(body); return { ok: true, cellId, note: [...note.trim()].slice(0, 280).join("").trim() }; };
const reset = () => { prompted.length = 0; refreshes.length = 0; spoken.length = 0; typed = null; globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = { [ROUTE]: keeps };
                      for (const words of [NOTE_DRAFTS.typed, NOTE_DRAFTS.last]) words.clear(); };
const refresh = async () => { refreshes.push(1); };
const sent = () => globalThis.__fetchCalls.map((c) => ({ path: c.path, body: JSON.parse(c.body) }));
// A machine with an old cell (its id says the port it was made on), parked, and a new one running on a port its run leased.
const world = (notes) => st.setTopology({ nodes: [{ id: "hotel", servers: [{ cellId: "c22007", port: null }, { cellId: "c3f9a02b1", port: 22025 }] }],
                                          cellNotes: notes });

// ── what the page holds ──
{
  world({ c22007: " for the coder ", c3f9a02b1: "   ", c5e01d7aa: 5 });
  eq([CellNote.of("c22007"), CellNote.of("c3f9a02b1"), CellNote.of("c0d1e2f3a"), CellNote.of("c5e01d7aa")], ["for the coder", "", "", ""],
     "a note is the words the topology holds for that cell's id, trimmed; spaces, none and a number are no note");
  world({ "hotel:22007": "kept by the port", "hotel:22025": "kept by the port" });
  eq([CellNote.of("c22007"), CellNote.of("c3f9a02b1"), CellNote.of("hotel:22007")], ["", "", "kept by the port"],
     "negative: a note under the old machine-and-port key is no cell's note — a cell is asked by its id alone, and a key is taken as it is given");
  world(undefined);
  pin(CellNote.of("c22007") === "", "negative: a topology that says no notes says none for every cell");
}

// ── the line of a noted cell ──
{
  world({ c22007: "for <the> coder" });
  eq(CellNote.lineHtml("c22007"), '<button type="button" class="machine-model-note" data-cell-note="c22007" data-machine-own data-t="machine-model-note" data-t-id="c22007"'
     + ' title="for &lt;the&gt; coder\n\nClick to change the note">⟦note⟧ for &lt;the&gt; coder</button>',
     "a noted cell's line: the card's ⟦note⟧ and its words, escaped, the whole of them in the tip; the cell's id is its address and its data-t-id");
  pin(CellNote.lineHtml("c22007", ' Hermes "4" ').includes('data-cell-note="c22007" data-cell-note-name="Hermes &quot;4&quot;" data-machine-own'),
      "the row's name for the cell rides with the line, trimmed and escaped — the question names the cell by it");
  pin(CellNote.lineHtml("c3f9a02b1") === "", "negative: no note, no line");
  pin(CellNote.addHtml === undefined, "negative: the ⟦edit⟧ of the row's old form is gone with it (issue #104) — a note is written in the Settings node's details");
  pin(!/22025|data-node-cell-port|data-llama-port/.test(CellNote.lineHtml("c22007", "x")),
      "negative: the line names no port — not the leased one of a running cell, not as an address");
}

// ── the question and what is sent ──
{
  world({ c22007: "for the coder" });
  reset();
  typed = "  long context, do not stop  ";
  await CellNote.edit("c22007", refresh, { name: " Hermes-4-70B " });
  eq([prompted[0].message, prompted[0].opts.value, prompted[0].opts.confirmLabel],
     ["A note on the assembly Hermes-4-70B — your own words, shown in its row and on its card (at most 280 characters; empty removes it):", "for the coder", "Save note"],
     "the question names the cell as the row names it, and the limit, with the present words in the box");
  eq(sent(), [{ path: ROUTE, body: { cellId: "c22007", note: "long context, do not stop" } }], "the words go to the note's own route by the cell's id, trimmed");
  pin(!("hostId" in sent()[0].body) && !("port" in sent()[0].body), "negative: no machine and no port go with the note — the controller knows the cell by its id");
  eq([spoken, refreshes.length], [["Note saved"], 1], "the operator is told, and the page drawn again");
  reset();
  world({ c22007: "for the coder" });
  typed = "   ";
  await CellNote.edit("c22007", refresh);
  eq([sent()[0].body.note, spoken], ["", ["Note removed"]], "empty words take the note off");
  eq(prompted[0].message.split(" — ")[0], "A note on the assembly c22007",
     "a row that gives no name: the question names the cell by its id — said, not left as a hole, never as a port");
  reset();
  world({ c22007: "for the coder" });
  typed = "for the coder";
  await CellNote.edit("c22007", refresh);
  pin(sent().length === 0 && refreshes.length === 0, "negative: the same words send nothing");
  reset();
  typed = null;
  await CellNote.edit("c22007", refresh);
  pin(sent().length === 0 && spoken.length === 0, "negative: stepped back, nothing is sent or said");
  world({});
  reset();
  typed = "first words";
  await CellNote.edit("c3f9a02b1", refresh);
  eq([prompted[0].opts.value, sent()[0].body], ["", { cellId: "c3f9a02b1", note: "first words" }], "a cell with none asks with an empty box");
  reset();
  typed = "x";
  globalThis.__fetchReply[ROUTE] = { __status: 404, error: "no cell c22007" };
  await CellNote.edit("c22007", refresh, { name: "Hermes-4-70B" });
  eq([spoken, refreshes.length, NOTE_DRAFTS.shown("c22007")], [["The assembly Hermes-4-70B is deleted."], 1, "x"],
     "negative: the controller refuses — why is said in the reader's language, the cell by the name the question gave it, and the words typed are still the page's");
}

// ── what is typed and not saved (issue #764) ──
/** What the page has of cell `id`: the words its field holds, whether they are typed and not saved, and what somebody else has saved meanwhile. */
const held = (id) => [NOTE_DRAFTS.shown(id), !!NOTE_DRAFTS.of(id), NOTE_DRAFTS.met(id)];
{
  reset();
  world({ c22007: "for the coder" });
  eq([held("c22007"), held("c3f9a02b1")], [["for the coder", false, null], ["", false, null]], "nothing typed: a field holds the note the controller keeps, or nothing");
  NOTE_DRAFTS.type("c22007", "for the coder, till Friday");
  world({ c22007: "for the coder" });
  eq([held("c22007"), held("c3f9a02b1")], [["for the coder, till Friday", true, null], ["", false, null]], "words typed stay over a reading of the board, and are that cell's alone");
  st.setTopology({ nodes: [], cellNotes: {} });
  eq([held("c3f9a02b1"), held("c5e01d7aa")], [["", false, null], ["", false, null]], "negative: the cell is deleted — what was typed of it comes up at no other one");
  world({ c22007: "for the coder" });
  NOTE_DRAFTS.type("c22007", "");
  eq(held("c22007"), ["", true, null], "an empty field is an edit too: the note is not back in it before it is saved");
  NOTE_DRAFTS.type("c22007", "for the coder");
  eq([held("c22007"), NOTE_DRAFTS.typed.size], [["for the coder", false, null], 0], "typed back to what is kept: nothing to save any more");
  NOTE_DRAFTS.type("c22007", " for the coder \n");
  eq(held("c22007"), [" for the coder \n", false, null], "boundary: spaces around the words are no other note — the controller keeps none of them —, and they stand in the field: the next word is typed after one");
  world({ c22007: "theirs" });
  eq(held("c22007"), ["theirs", false, null], "negative: somebody else saves another note — nothing was edited here, and the field holds theirs");
  world({ c22007: "one\r\ntwo" });
  NOTE_DRAFTS.type("c22007", "one\ntwo");
  eq(held("c22007"), ["one\ntwo", false, null], "boundary: a note of two lines written by a program is the one the field holds, whichever way its lines are ended");
  NOTE_DRAFTS.type("c22007", "للمبرمج حتى الجمعة");
  eq(held("c22007"), ["للمبرمج حتى الجمعة", true, null], "Arabic words are kept as they are typed");
}
{
  reset();
  world({ c22007: "for the coder" });
  NOTE_DRAFTS.type("c22007", "mine");
  world({ c22007: "theirs" });
  const theirs = held("c22007");
  NOTE_DRAFTS.type("c22007", "mine, longer");
  const longer = held("c22007");
  world({});
  const erased = held("c22007");
  world({ c22007: "for the coder" });
  eq([theirs, longer, erased, held("c22007")], [["mine", true, "theirs"], ["mine, longer", true, "theirs"], ["mine, longer", true, ""], ["mine, longer", true, null]],
     "somebody else saves the same note: the words typed stay, and what is kept now is told, erased too, until it is the one typed over again");
  world({ c22007: "mine, longer" });
  const agreed = held("c22007");
  world({ c22007: "theirs again" });
  eq([agreed, held("c22007")], [["mine, longer", false, null], ["theirs again", false, null]], "somebody else saves the very words typed here: nothing is left to save, and they do not come back later");
}

// ── the save of what is typed ──
{
  reset();
  world({ c22007: "for the coder", c3f9a02b1: "of another" });
  NOTE_DRAFTS.type("c22007", " till Friday ");
  const late = st.TOPOLOGY_READINGS.setOut(), before = st.topology;
  await NOTE_DRAFTS.save("c22007");
  eq([sent(), spoken, held("c22007"), CellNote.of("c22007"), CellNote.of("c3f9a02b1")],
     [[{ path: ROUTE, body: { cellId: "c22007", note: "till Friday" } }], ["Note saved"], [" till Friday ", false, null], "till Friday", "of another"],
     "the words typed go trimmed, the person is told, and the note is the page's at once, before the board is read again; negative: the note of another cell stays");
  pin(!st.TOPOLOGY_READINGS.land(late, before) && CellNote.of("c22007") === "till Friday", "negative: a reading that set out before the answer brings the old note back no more");
  reset();
  NOTE_DRAFTS.type("c22007", "");
  await NOTE_DRAFTS.save("c22007");
  eq([sent()[0].body.note, spoken, held("c22007")], ["", ["Note removed"], ["", false, null]], "an empty field takes the note off");
  reset();
  world({ c22007: "for the coder" });
  await NOTE_DRAFTS.save("c22007");
  await NOTE_DRAFTS.save("c3f9a02b1");
  eq([sent(), spoken], [[], ["Note saved", "Currently saved: no note"]], "nothing typed: nothing is sent — a field older than somebody's note does not write it over —, and the press is answered by what stands");
  reset();
  NOTE_DRAFTS.type("c22007", "for the coder ");
  await NOTE_DRAFTS.save("c22007");
  eq([sent(), spoken, NOTE_DRAFTS.shown("c22007")], [[], ["Note saved"], "for the coder "], "a space typed after the note and nothing else: the note is what it was, so nothing is sent, and the space stays in the field");
}
{
  reset();
  world({ c22007: "for the coder" });
  let answer;
  const real = globalThis.fetch;
  globalThis.fetch = (...asked) => new Promise((resolve) => { const go = real(...asked); answer = () => resolve(go); });
  NOTE_DRAFTS.type("c22007", "till Friday");
  const saving = NOTE_DRAFTS.save("c22007"), again = NOTE_DRAFTS.save("c22007");
  NOTE_DRAFTS.type("c22007", "till Friday, then st");
  const under = [NOTE_DRAFTS.sending.has("c22007"), sent().length];
  world({ c22007: "till Friday" });
  const read = held("c22007");
  answer();
  await Promise.all([saving, again]);
  globalThis.fetch = real;
  eq([under, read, held("c22007"), NOTE_DRAFTS.sending.size, spoken], [[true, 1], ["till Friday, then st", true, null], ["till Friday, then st", true, null], 0, ["Note saved"]],
     "typed on while the note is saved: the answer leaves the newer words, and the person's own save is told as nobody else's; negative: a second press meanwhile sends nothing more");
}
{
  eq(CellNote.refused("A", { status: 400, data: { key: "noteHiddenMark", error: "raw" } }),
     "Not saved: Remove the hidden value marker from the note.", "a note asks for a correction once");
  const refused = async (reply) => {
    reset();
    world({ c22007: "for the coder" });
    NOTE_DRAFTS.type("c22007", "till Friday");
    const real = globalThis.fetch;
    if (typeof reply === "function") globalThis.fetch = reply; else globalThis.__fetchReply[ROUTE] = reply;
    await NOTE_DRAFTS.save("c22007");
    globalThis.fetch = real;
    return [spoken.join(), ...held("c22007"), NOTE_DRAFTS.sending.size];
  };
  const stays = ["till Friday", true, null, 0];
  eq([await refused({ __status: 404, error: "no cell c22007" }), await refused({ __status: 403, error: "read-only account" }), await refused({ __status: 409, error: "the board is moving", key: "boardMoves" }),
      await refused({ __status: 500, error: "disk full" }), await refused(async () => { throw new TypeError("Failed to fetch"); }),
      await refused(async () => new Response("<html>Bad Gateway</html>", { status: 502, statusText: "Bad Gateway" }))].map(([said, ...rest]) => [said.split(": not the caravan")[0], ...rest]),
     [["The assembly c22007 is deleted.", ...stays], ["Not saved: viewer (read-only)", ...stays], ["Not saved: words of boardMoves", ...stays], ["Not saved: disk full", ...stays],
      ["The controller does not answer: Failed to fetch", ...stays], ["The controller does not answer: 502 Bad Gateway", ...stays]],
     "a save that failed says why in the reader's language, and the words typed stay: the cell is deleted, the account only reads, a refusal the page has words for, one it has none for, no network, a gateway's page");
}

// ── the question, and what is typed in the details ──
{
  reset();
  world({ c22007: "one\ntwo" });
  typed = (value) => value;
  await CellNote.edit("c22007", refresh);
  const untouched = [prompted[0].opts.value, sent().length];
  reset();
  NOTE_DRAFTS.type("c22007", "three\n four ");
  typed = (value) => value;
  await CellNote.edit("c22007", refresh);
  eq([untouched, prompted[0].opts.value, sent()[0].body.note, held("c22007")], [["one two", 0], "three four", "three\n four", ["three\n four ", false, null]],
     "the box of the question has one line: the lines of a note stand apart in it, and one nobody changed there is not written over joined; words typed in the details and not saved are asked of there too");
  reset();
  world({ c22007: "for the coder" });
  typed = "till Friday";
  globalThis.__fetchReply[ROUTE] = { __status: 500, error: "disk full" };
  await CellNote.edit("c22007", refresh);
  typed = null;
  await CellNote.edit("c22007", refresh);
  eq([held("c22007"), prompted[1].opts.value], [["till Friday", true, null], "till Friday"], "a save refused from the question loses nothing either: the words are in the details, and in the question when it is asked again");
}

// ── the binding ──
{
  const made = (dataset) => ({ dataset, handlers: {}, addEventListener(type, fn) { this.handlers[type] = fn; } });
  const btns = [made({ cellNote: "c22007" }), made({ cellNote: "c3f9a02b1", cellNoteName: "gemma" }), made({ cellNote: "" })];
  const asked = [];
  const root = { querySelectorAll(selector) { asked.push(selector); return selector === "[data-cell-note]" ? btns : []; } };
  CellNote.bind(root, refresh);
  pin(asked.join() === "[data-cell-note]" && btns.every((b) => typeof b.handlers.click === "function"), "every note under the root gets its click");
  world({ c22007: "x" });
  reset();
  typed = "y";
  // Waited on as the asking itself: the harness keeps timers, and a wait on one never ends under it.
  await btns[0].handlers.click({});
  eq(sent()[0]?.body, { cellId: "c22007", note: "y" }, "a click asks for that cell's note");
  reset();
  typed = null;
  await btns[1].handlers.click({});
  pin(prompted[0]?.message.startsWith("A note on the assembly gemma — "), "a click asks with the row's name for the cell, as the button carries it");
  reset();
  pin(btns[2].handlers.click({}) === null && prompted.length === 0, "negative: a button that names no cell asks nothing");
  CellNote.bind(null, refresh);
  pass.push("negative: no root, no binding, no throw");
}

// ── the words ──
{
  const langs = JSON.parse(process.env.LANGS), keys = JSON.parse(process.env.KEYS);
  const holes = (s) => [...String(s).matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");
  const want = { cellNotePrompt: "cell,most", cellNoteSaved: "", cellNoteRemoved: "", cellNoteNow: "note", cellNoteNowNone: "" };
  const lacking = [], wrong = [], same = [];
  for (const lang of langs) {
    const m = (await import(`../static/js/i18n/${lang}.js`)).default;
    for (const key of keys) {
      if (!m[key]) { lacking.push(`${lang}.${key}`); continue; }
      if (lang !== "en" && m[key] === en[key]) same.push(`${lang}.${key}`);
      if (key in want && holes(m[key]) !== want[key]) wrong.push(`${lang}.${key}: ${holes(m[key])}`);
    }
  }
  eq(lacking, [], `all ${keys.length} words exist in all ${langs.length} languages`);
  eq(wrong, [], "every language fills the holes the code fills, and no other");
  eq(same, [], "no language is left with the English text");
}

for (const why of pass) console.log("  ok  " + why);
console.log(`js cell-note OK: ${pass.length} pins`);
'''


def main() -> int:
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_cell_note.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        harness = ROOT / "scripts" / "_js_harness.mjs"
        result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs", "LANGS": json.dumps(LANGS), "KEYS": json.dumps(KEYS),
                                     "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=90)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())
