#!/usr/bin/env python3
"""llama.cpp's build on a machine, as its server's `--version` says it (static/js/llama-build.js LlamaBuild, issue #306), and the script a scout builds it by.

What is pinned, and why each matters:
- The version line. llama.cpp's servers from 0.8.0-dev on say «version: 0.8.0-dev (build 2744, commit 8642541b2)»; the old pattern read only
  «version: 9947 (abc1234)», so every machine with a new build lost its chip and its ⇪ on the board. Both lines read alike now, and a line in
  neither form is still no build (never a number made up).
- The board's chip reads the line through this one reader.
- The scout's update script refuses a tag that is not there instead of building master.

The panel of the build that stood on /engines went with the page's lower part (issue #760): nothing there asks for a build any more.

Run: python3 scripts/test_js_llama_build.py
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PREAMBLE = r"""
import { pathToFileURL } from "node:url";
const { LlamaBuild } = await import(pathToFileURL(process.env.JS_ROOT + "/llama-build.js").href);
const NEW = "version: 0.8.0-dev (build 2744, commit 8642541b2)", OLD = "version: 9947 (abc1234)";
const reset = () => {};
"""

PINS = [
    ("both_lines", "", "[LlamaBuild.of(NEW), LlamaBuild.of(OLD), LlamaBuild.tag(NEW), LlamaBuild.tag(OLD)]",
     '[{"build": 2744, "commit": "8642541b2", "release": "0.8.0-dev"}, {"build": 9947, "commit": "abc1234", "release": ""}, "b2744", "b9947"]',
     "Обе строки версии читаются одинаково: номер, коммит, слово выпуска, если оно есть"),
    ("old_pattern", "", "NEW.match(LlamaBuild.OLD)", "null", "Прежний образец новой строки не читает: из-за него пропали метка и её «⇪»"),
    ("no_build", "", '["version: unknown", "", null].map((line) => [LlamaBuild.of(line), LlamaBuild.tag(line)])', '[[null, ""], [null, ""], [null, ""]]',
     "Строка не этого вида и пустая — не сборка, номер не выдумывают"),
]


def wiring():
    """The board's chip reads the line through the one reader; the scout's update script refuses instead of building master (the controller's own
    install-llama.sh left with #428)."""
    problems = []
    if "return LlamaBuild.of(vstr);" not in (ROOT / "static" / "js" / "topology-nodes.js").read_text(encoding="utf-8"):
        problems.append("topology-nodes.js parseLlamaBuildVersion must read the line through LlamaBuild (one reader of the line)")
    script = "rust/crates/scout/scripts/update-llama.sh"
    text = (ROOT / script).read_text(encoding="utf-8")
    if re.search(r"checkout -f master", text) or re.search(r'LLAMA_TAG="master"', text):
        problems.append(f"{script} falls back to master again: a tag that is not there, or a release not read, must be refused")
    if "nothing was built" not in text:
        problems.append(f"{script} must refuse in words when the tag is not there or the newest release is not known")
    return problems


def main():
    problems = wiring()
    for line in problems:
        print("  FAIL " + line)
    return run("test_js_llama_build", ".probe_llama_build.tmp.mjs", PREAMBLE, PINS) or bool(problems)


if __name__ == "__main__":
    sys.exit(main())
