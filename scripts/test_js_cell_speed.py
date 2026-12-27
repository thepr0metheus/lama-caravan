#!/usr/bin/env python3
"""Actual cell-speed.js: when a cell's line breathes, and which speed it shows (1.3.588).

The owner, 2026-10-18, shown a Strata cell on the machine page: the switch of the line breathed, both video cards stood at 0 %, and the line said
"211.3\u00a0t/s". The cell had answered once and held its last speed (the scout holds it while the cell is idle); the line took a speed above 0 for
work. The rule is a request running now: the scout says how many (`requestsProcessing`) and the line breathes on a number above 0. The held
speed stays on the line, quiet, with `last` before it and its hint on hover.

Pinned, by value, each with its negative:
  - the table of cases (scripts/cell_speed_cases.py) — the same one the card builder's and the live patch's snapshots read: which cases
    work, which hold a speed, which say nothing, and the hint each one carries;
  - a count is a whole number from 0 and nothing else: text, a float, a negative, a boolean, junk are "not told" (null), never 0 and never 1;
  - "not told" is its own state: with no count the line claims no work, and a speed above 0 is the last one;
  - the speed: a number above 0 on a running cell, a numeric string too (as the old rule read it); junk, a negative, infinity are no speed;
  - the stage an answer is in (issue #182, the one rule the blocks' drops and the line under a row both read): prefill while the server reads
    the prompt, decode while it writes the answer, and the rate the line may show is that stage's — the reading rate while it reads;
  - the words: the board's number formatter is handed over (the class does not import polling.js), `last` stands before a held figure only,
    nothing when there is no figure; the hint only for a held one;
  - a cell that does not run has no speed and no work whatever its report said, and a missing server is no crash;
  - the two facts of the Power step's row (issue #676): the speed short enough for a row, with `last` and the exact figure in the hover and for a
    reader of the screen; a speed nobody measured says so, quiet, with the reason; the prompt's speed only when the server said one.

The module is loaded for real, with the real i18n (English); the words the pins expect are read out of static/js/i18n/en.js.

Run: python3 scripts/test_js_cell_speed.py
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402
from cell_speed_cases import CASES, COUNTS, HELP, LAST, en  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const { CellSpeed } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-speed.js").href);
const reset = () => {};
const fmt = (n) => `<${n}>`;
const face = (server, running) => { const c = new CellSpeed(server, running);
  return { working: c.working, held: c.held, words: c.words(fmt), hint: c.hint() }; };
"""

PINS = []

# ── the table: the same cases the builder's and the patch's snapshots read ──
for name, server, running, want, why in CASES:
    expected = {"working": want["busy"], "held": want["held"], "hint": want["title"],
                "shape": ("none" if not want["text"] else "held" if want["held"] else "plain")}
    PINS.append((
        f"table_{name}",
        "",
        f"(f => ({{ working: f.working, held: f.held, hint: f.hint, "
        f"shape: f.words === '' ? 'none' : f.words.startsWith({json.dumps(LAST + ' ')}) ? 'held' : 'plain' }}))"
        f"(face({json.dumps(server)}, {json.dumps(running)}))",
        json.dumps(expected),
        f"the table — {name}: {why}",
    ))

# ── the facts of the Power step's row (issue #676) ──
SPEED, PROMPT, UNREAD = en("cwTileSpeed"), en("cwFactPrompt"), en("cwSpeedUnread")
QUIET = {"id": "prompt", "word": PROMPT, "text": "", "said": "", "tip": "", "state": "known", "live": True}


def told(text, said="", tip="", state="known"):
    return {"id": "speed", "word": SPEED, "text": text, "said": said, "tip": tip, "state": state, "live": True}


FACTS = [
    ("held", {"genTps": 555.08, "promptTps": 5786.4, "requestsProcessing": 0},
     [told("555\u00a0t/s", f"{LAST} 555.1\u00a0t/s", HELP), {**QUIET, "text": "5786\u00a0t/s", "tip": en("cwPromptSpeed").replace("{tps}", "5786.4")}],
     "between two answers the speed is the last one's: the row has the figure alone, the hover and the reader's words say it is the last one, exactly"),
    ("working", {"genTps": 45.678, "requestsProcessing": 1}, [told("45.7\u00a0t/s", tip="45.7\u00a0t/s"), QUIET],
     "while it answers the figure is of this moment: negative — nothing says `last`; a prompt's speed nobody said has no words"),
    ("slow", {"genTps": 0.51234, "promptTps": 9.8765, "requestsProcessing": 1},
     [told("0.512\u00a0t/s", tip="0.5\u00a0t/s"), {**QUIET, "text": "9.88\u00a0t/s", "tip": en("cwPromptSpeed").replace("{tps}", "9.9")}],
     "three digits that mean something, whatever the size: a slow model is not rounded to nothing"),
    ("none_yet", {"genTps": 0, "requestsProcessing": 0}, [told(UNREAD, en("cwSpeedNone"), state="unknown"), QUIET],
     "no request measured yet: said as not known, with the reason; negative — not a dash and not 0"),
    ("no_metrics", {"noMetrics": True}, [told(UNREAD, en("cwSpeedNoMetrics"), state="unknown"), QUIET], "its server keeps no metrics, and the reason says that"),
    ("no_metrics_next", {"noMetrics": True, "metricsNext": True}, [told(UNREAD, en("cwSpeedNoMetricsNext"), state="unknown"), QUIET], "and that a restart brings them"),
]
PINS += [(f"facts_{name}", "", f"new CellSpeed({json.dumps(server)}, true).facts((n) => n.toFixed(1))", json.dumps(want, ensure_ascii=False), why)
         for name, server, want, why in FACTS]

PINS += [
    ("count_is_a_whole_number",
     "",
     "[" + ", ".join(js for js, count in COUNTS if count is not None) + "].map((v) => String(CellSpeed.count(v)))",
     json.dumps([str(count) for _js, count in COUNTS if count is not None]),
     "positive (the table COUNTS, shared with the program's TokenRates.count): a count is a whole number from 0 — 2, a measured 0, a hundred; 2.0 is 2"),
    ("count_is_not_anything_else",
     "",
     "[" + ", ".join(js for js, count in COUNTS if count is None) + "].map((v) => String(CellSpeed.count(v)))",
     json.dumps(["null"] * sum(1 for _js, count in COUNTS if count is None)),
     "negative: a float, a negative, text, a boolean, null, NaN, infinity, a list, an object are NOT told (null) — never a 0 (that would say "
     "'idle') and never a 1 (that would say 'working'); read as text, because JSON prints infinity as null and would not tell it from null"),
    ("not_told_is_not_idle_and_not_work",
     "",
     '[new CellSpeed({ genTps: 5 }, true), new CellSpeed({ genTps: 5, requestsProcessing: 0 }, true)].map((c) => [c.requests, c.working, c.held])',
     json.dumps([[None, False, True], [0, False, True]]),
     "a scout that says no count leaves requests null, and a measured 0 is 0: neither claims work, both hold the speed as the last one"),
    ("the_stage_an_answer_is_in",
     "",
     '[{ promptTps: 120, genTps: 45 }, { genTps: 45 }, { promptTps: 120 }, { promptTps: 0, genTps: 0 }, { promptTps: "x" }, {}, null]'
     '.map((s) => [CellSpeed.stageOf(s), new CellSpeed(s, true).stage, new CellSpeed(s, false).stage])',
     json.dumps([["prefill", "prefill", "prefill"], ["decode", "decode", "decode"], ["prefill", "prefill", "prefill"],
                 ["", "", ""], ["", "", ""], ["", "", ""], ["", "", ""]]),
     "the stage an answer is in (issue #182, the one rule of the block's drops and of the line under the row): prefill while the server reads "
     "the prompt, decode while it writes the answer, reading wins while both figures move; the stage is read off the report, so a cell that "
     "does not run has the stage its last report names — it is the rate of it that a stopped cell has not got"),
    ("the_rate_of_that_stage",
     "",
     '[{ promptTps: 8.4, genTps: 41.5 }, { genTps: 41.5 }, { requestsProcessing: 1, promptTps: 8.4 }, {}, { promptTps: "x", genTps: 41.5 }]'
     '.map((s) => [new CellSpeed(s, true).stageTps, new CellSpeed(s, false).stageTps])',
     json.dumps([[8.4, 0], [41.5, 0], [8.4, 0], [0, 0], [41.5, 0]]),
     "the rate the line may show is the rate of the stage the answer is in: the reading rate while it reads (issue #182 — the line knew only "
     "the writing one and went silent over a long prompt); negative: no stage, junk in place of a figure, a cell that does not run — 0, "
     "a held rate is no rate of now"),
    ("no_metrics_is_its_own_state",
     "",
     '[[{ noMetrics: true }, true], [{ noMetrics: true, metricsNext: true }, true], [{ noMetrics: "true", metricsNext: true }, true],'
     ' [{ noMetrics: true, metricsNext: true }, false], [{ metricsNext: true }, true], [{}, true]]'
     '.map(([s, r]) => { const c = new CellSpeed(s, r); return [c.unmeasured, c.measuredNext]; })',
     json.dumps([[True, False], [True, True], [False, False], [False, False], [False, False], [False, False]]),
     "a server that answered it keeps no metrics (scout 2.41) is unmeasured, and its next start brings them when the controller says so; "
     "negative: the word as text, a cell that does not run, a next start without the refusal, a server that says nothing — none is unmeasured"),
    ("speed_above_zero_on_a_running_cell",
     "",
     '[41.7, "41.7", 0.001].map((v) => new CellSpeed({ genTps: v, requestsProcessing: 1 }, true).speed)',
     "[41.7, 41.7, 0.001]",
     "positive: a number above 0 is the speed, and so is a numeric string — the old rule read it as a number too"),
    ("speed_junk_is_no_speed",
     "",
     '["x", -3, Infinity, NaN, null, undefined, 0, "", {}].map((v) => new CellSpeed({ genTps: v, requestsProcessing: 1 }, true).speed)',
     json.dumps([0] * 9),
     "negative: junk, a negative, infinity, null, zero are no speed — 0, never NaN; a cell with a request running and no speed still works"),
    ("working_without_speed_still_works",
     "",
     '[new CellSpeed({ genTps: "x", requestsProcessing: 1 }, true), new CellSpeed({ requestsProcessing: 3 }, true)].map((c) => [c.working, c.held, c.words(fmt)])',
     json.dumps([[True, False, ""], [True, False, ""]]),
     "work is the request, not the figure: it breathes with no figure, and there is nothing to say on the line"),
    ("words_use_the_number_handed_over",
     "",
     '[new CellSpeed({ genTps: 41.7, requestsProcessing: 1 }, true).words((n) => "N"), new CellSpeed({ genTps: 41.7, requestsProcessing: 0 }, true).words((n) => "N")]',
     json.dumps(["N\u00a0t/s", f"{LAST} N\u00a0t/s"]),
     "the board's formatter writes the number (the class does not import polling.js): a plain figure while working, `last` before it when held"),
    ("hint_only_for_a_held_speed",
     "",
     '[new CellSpeed({ genTps: 41.7, requestsProcessing: 1 }, true).hint(), new CellSpeed({ genTps: 41.7, requestsProcessing: 0 }, true).hint(), new CellSpeed({}, true).hint()]',
     json.dumps(["", HELP, ""]),
     "the hint explains only a held speed; a plain figure and no figure have nothing to explain (and no title at all, not an empty one)"),
    ("a_cell_that_does_not_run_has_nothing",
     "",
     '[false, 0, null, undefined, ""].map((r) => face({ genTps: 41.7, requestsProcessing: 2 }, r))',
     json.dumps([{"working": False, "held": False, "words": "", "hint": ""}] * 5),
     "negative: a cell that does not run has no speed and no work, whatever its last report said"),
    ("a_missing_server_is_no_crash",
     "",
     '[face(null, true), face(undefined, true), face({}, true)]',
     json.dumps([{"working": False, "held": False, "words": "", "hint": ""}] * 3),
     "no server record, or an empty one: nothing to say, and no crash"),
    ("held_and_working_never_together",
     "",
     '[0, 1, 2, null, undefined, "1"].map((n) => { const c = new CellSpeed({ genTps: 9, requestsProcessing: n }, true); return c.held && c.working; })',
     json.dumps([False] * 6),
     "a line breathes or holds a speed, never both: the ring and the word `last` would contradict each other"),
]

# i18n.js reaches the board's modules, which want a browser; the modules a card-rows snapshot stubs are stubbed here too.
STUBS = "command-preview,favorites,llama-edit,form,remote-cells,cloud,topology-render,polling"

ROOT = Path(__file__).resolve().parent.parent
#: The cases the table must keep: thin it and the three snapshots that read it go on passing without saying what they were written for.
KEPT = {"working", "working_no_speed_yet", "idle_holds_the_last_speed", "not_told_holds_the_last_speed", "a_count_that_is_text_is_not_told",
        "idle_no_speed", "not_running_says_nothing"}


def words_and_table():
    """What the pins above cannot see: the hint's words in every language, and that the table still holds its cases."""
    bad = []
    missing = KEPT - {c[0] for c in CASES}
    if missing:
        bad.append(f"the table of cases lost {sorted(missing)} — the snapshots would pass without them")
    hints = {}
    for path in sorted((ROOT / "static" / "js" / "i18n").glob("*.js")):
        m = re.search(r'^  tpsLastHelp: "((?:[^"\\]|\\.)*)",$', path.read_text(encoding="utf-8"), re.M)
        hints[path.stem] = m.group(1) if m else ""
    if len(hints) != 6 or [lang for lang, text in hints.items() if not text]:
        bad.append(f"the hint tpsLastHelp is missing or empty in {[lang for lang, text in hints.items() if not text] or 'a language file'}")
    named = sorted(lang for lang, text in hints.items() if "llama" in text.lower())
    if named:
        bad.append(f"the hint names llama.cpp in {named}: a held speed is shown for every server (Strata, vLLM), not only for llama.cpp")
    return bad


def main():
    code = run("js cell-speed", ".probe_cell_speed.tmp.mjs", PREAMBLE, PINS, STUBS)
    problems = words_and_table()
    print("the hint's words and the table:")
    for line in problems or ["  ok  the hint is in 20 languages and names no single server; the table keeps its cases"]:
        print(("  FAIL " + line) if problems else line)
    return 1 if (code or problems) else 0


if __name__ == "__main__":
    sys.exit(main())
