#!/usr/bin/env python3
"""The editor displays the controller's launch preview and has no shell builder.

The Settings step of a saved build shows the controller's line too, whole under the table and by its words in the rows (#651, #752, cell-lines.js
CellLines): the page builds no line of its own — the board's copy of the builder drew, after #651 step 1, a line no start runs. A flag of
llama.cpp written as a word of the board's modules or of the step's is that copy coming back.

The board's format vocabulary also stays aligned with the controller.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _rust_source import RustSource  # noqa: E402
from _board_source import BoardSource  # noqa: E402

EDITOR = ("static/js/llama-edit.js", "static/js/command-preview.js")
#: The Settings step: what stands in a row and in the command under the table are the words of the controller's answer.
STEP = tuple(f"static/js/{name}.js" for name in ("cell-lines", "cell-settings", "cell-settings-step", "settings-table", "settings-row", "settings-command",
                                                      "launch-settings", "launch-settings-step", "launch-rows", "launch-line", "launch-flags", "settings-set-tiles"))
SHELL_WORDS = re.compile(r"--host\b|VLLM_VENV|`exec\s|`export PORT=")
# A flag of a line, written as a word of the board: quoted, as a builder pushes it.
BOARD_FLAGS = re.compile(r"""["'`]--[a-z][a-z-]+["'`\s]""")


def main():
    errors = []
    for path in EDITOR:
        for number, line in enumerate((ROOT / path).read_text(encoding="utf-8").splitlines(), 1):
            if SHELL_WORDS.search(line):
                errors.append(f"{path}:{number}: the cell editor must display the controller's launch preview")

    for rel in (*BoardSource.FILES, *STEP):
        for number, line in enumerate((ROOT / rel).read_text(encoding="utf-8").splitlines(), 1):
            if BOARD_FLAGS.search(line):
                errors.append(f"{rel}:{number}: the page shows the controller's line (cell-lines.js CellLines), it writes no flag itself")

    # The safetensors format list is mirrored into the board's JS so a card can read <Model>/<author>/<FORMAT> without a round trip. It drifted: the mirror carried "ST",
    # which is the badge the program shows when it recognises NO format, never a directory. A folder named ST would have been stripped by the browser and kept by the
    # program, so the two disagreed about the model's own name.
    board = BoardSource.of("static/js/cell-name.js")
    js_hints = re.search(r"_ST_FMT\s*=\s*new Set\(\[([^\]]*)\]\)", board)
    program_set = set(RustSource.words("admin/src/models/checkpoints.rs", "FORMAT_HINTS"))
    if not js_hints:
        errors.append("не найден список форматов safetensors — проверьте этот шаблон")
    else:
        js_set = set(re.findall(r'"([^"]+)"', js_hints.group(1)))
        if program_set != js_set:
            only_program = sorted(program_set - js_set)
            only_js = sorted(js_set - program_set)
            errors.append(
                "списки форматов safetensors разошлись: "
                + (f"только в программе {only_program} " if only_program else "")
                + (f"только в JS {only_js}" if only_js else ""))

    if errors:
        print("command mirrors: FAILED", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1
    print("command mirrors OK: the cell editor and the board have no launch builder; board formats agree")
    return 0


if __name__ == "__main__":
    sys.exit(main())
