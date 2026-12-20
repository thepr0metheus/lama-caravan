#!/usr/bin/env python3
"""Value snapshot: the words of the build window and of the one-assembly question name the engine ID (issue #724).

The owner, 08.12.2026 (Papyrus caravan-decisions, epic #626, item 139): «Сборка выбирает айдишник движка, а не движок» — so two versions
of one engine run on one machine at once. A build is kept on an engine ID, and the rule of one assembly compares it
(contract/assembly.json). The words that tell the operator what to pick, and why a build is the one the machine keeps already, say
«engine ID» in each of the page's languages: the very term the build window's step is named by (`bvEngineId`), so a reader meets one
word for one thing (the issue's note 2, 2026-12-20).

Pinned, each with its negative:
  * every key of `EngineIdWords.KEYS`, in every language the page has, holds that language's `bvEngineId`, compared without case;
  * negative: the check refuses a value without the term — «engine» alone is no «engine ID» —, and a language whose term is unsaid.

The messages are loaded FOR REAL (static/js/i18n-data.js `allMessages`), as the page loads them.

Run: python3 scripts/test_engine_id_words.py
"""
import json
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_args, node_search_paths  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "static" / "js" / "i18n-data.js"

NODE_SNIPPET = """
import(process.argv[1]).then(async ({ LANGS, allMessages }) => {
  const messages = await allMessages();
  const out = {};
  for (const { code } of LANGS) out[code] = messages[code] || {};
""" + emit("out") + """
});
"""


class EngineIdWords:
    """Which words must name the engine ID, and what a language's messages say of them: one rule for the real messages and for the
    made-up ones of its negative."""

    #: The term each language names the engine ID by: the build window's step.
    TERM = "bvEngineId"
    #: The question «this assembly is here already» (its three forms: start it, stop others and start it, it runs), and the words of the
    #: build window that tell the operator to pick what a build is kept on.
    KEYS = (
        "machineBuildConfirmSame",
        "machineBuildConfirmSameEvict",
        "machineBuildSameRuns",
        "machineBuildNoEngine",
        "machineBuildEngineFirst",
        "pathSayEngine",
        "pathEngineNoteFirst",
        "launchSafetyMissing",
    )

    def __init__(self, messages):
        self.messages = messages

    def findings(self):
        """Each language and key whose words do not name its term, as a line; a language with no term said is one line of its own."""
        found = []
        for lang, strings in sorted(self.messages.items()):
            term = str(strings.get(self.TERM) or "").strip()
            if not term:
                found.append(f"{lang}: {self.TERM} is unsaid, and no word can be held to it")
                continue
            for key in self.KEYS:
                words = str(strings.get(key) or "")
                if term.casefold() not in words.casefold():
                    found.append(f"{lang}.{key}: «{words}» does not name «{term}»")
        return found


def main():
    node = find_node()
    if node is None:
        print("engine ID words: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0
    proc = subprocess.run(node_args(node, "--input-type=module", "-e", NODE_SNIPPET, DATA), capture_output=True, text=True,
                          timeout=90)
    if proc.returncode != 0:
        print(f"engine ID words: FAILED — i18n-data.js не загрузился: {proc.stderr.strip()[-2000:]}")
        return 1
    messages = json.loads(proc.stdout.strip().splitlines()[-1])
    failed = []
    if len(messages) != 6:
        failed.append(f"языков {len(messages)}, ждали 6: {sorted(messages)}")
    failed += EngineIdWords(messages).findings()
    # The negative: the check goes red on words that say «engine» and no «engine ID», and on a language that says no term at all.
    made_up = {"en": {"bvEngineId": "Engine ID", **{key: "Pick an engine first" for key in EngineIdWords.KEYS}}, "xx": {}}
    caught = EngineIdWords(made_up).findings()
    if len(caught) != len(EngineIdWords.KEYS) + 1:
        failed.append(f"negative: проверка не поймала слова без «Engine ID» и язык без термина (поймала {caught})")
    for line in failed:
        print(f"FAIL {line}")
    if failed:
        print(f"engine ID words: FAILED — {len(failed)}")
        return 1
    print(f"engine ID words: OK — {len(EngineIdWords.KEYS)} ключей × {len(messages)} языков называют айдишник движка")
    return 0


if __name__ == "__main__":
    sys.exit(main())
