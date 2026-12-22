#!/usr/bin/env python3
"""The heads over the list of /models in a real Chrome: each stands whole in its column, and the numbers under it (issue #725).

In Russian «БИБЛИОТЕКА» asked 112 px of a column of 84 and «ВОЗРАСТ» 62 px of 44, and the two were printed on each other. Every row of the list
is a grid of its own, so a column cannot size itself to its head: the page measures the heads (static/js/model-heads.js), and every row takes
those widths. This test opens the page itself over made-up answers of the controller, in the page's six languages, with one size column and with
two, and reads what the browser laid out. The window is changed under the open page, from 720 px on, as a person drags its edge.

Pinned at every width from 721 px:
  * each head is whole in its column, on one line, and does not come near the next one; all of them stand, «Status» from 1201 px on, where it has
    a column;
  * every row, of a model, an author, a build and a file, has the columns of the heads, and its numbers and its jobs stand inside them;
  * the row ends inside the list;
  * the name of the model gives up no more than the heads ask over what their columns had; with two sizes, up to 1201 px, it gives up nothing: a
    box to tick, the folder's mark and the pencil have no room to spare there.
At 720 px and less there are no heads. The same holds when the language is changed on the open page, with the widths of the language before it
still on the list.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_models_heads_chrome.py
"""
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _page_in_chrome import LANGUAGES, PageController, PageInChrome  # noqa: E402
from test_js_build_focus import Chrome  # noqa: E402

GIB = 2 ** 30


class DiskAndLibrary:
    """A disk and a library with the widest words the columns take: a build of over a thousand gigabytes, a file of over a thousand days, a model
    whose builds have two windows, a folder whose job is the longest of the vocabulary."""

    FILES = {"Ling-3.1-flash-1019-GGUF/inclusionAI/Q8_0/ling-3.1-flash-Q8_0.gguf": (271, 19, 262144),
             "Ling-3.1-flash-1019-GGUF/inclusionAI/Q4_K_M/ling-3.1-flash-Q4_K_M.gguf": (98.7, 365, 32768),
             "speech/someone/default/speech.gguf": (1.25, 1204, None)}
    LIBRARY = {"Ling-3.1-flash-1019-GGUF/inclusionAI/Q8_0/ling-3.1-flash-Q8_0.gguf": (271, 19), "old/author/Q2_K/old-Q2_K.gguf": (1312, 88)}

    @property
    def said(self):
        files = [{"path": path, "sizeBytes": int(size * GIB), "ageDays": age, "referenced": False} for path, (size, age, _) in self.FILES.items()]
        rows = [{"path": path, "kind": "model", "detectedFamily": "qwen3" if window else "embedding", "ggufMeta": {"contextLength": window} if window else {}}
                for path, (_, _, window) in self.FILES.items()]
        files.append({"path": "robots/someone/default", "kind": "table", "runner": "robot", "sizeBytes": 7 * GIB, "ageDays": 3, "referenced": False})
        held = [{"path": path, "size": size * GIB, "ageDays": age} for path, (size, age) in self.LIBRARY.items()]
        store = {"state": "ok", "detail": "", "checkedAt": 1, "free": 67 * GIB, "total": 7000 * GIB}
        stores = [{"id": "local", "name": "", "path": "/models", "role": "local", "builtin": True, **store}, {"id": "nas", "name": "NAS", "path": "/library", "role": "library", "builtin": False, **store}]
        return {"/api/models/unused": {"ok": True, "path": "/models", "files": files, "unusedCount": len(files), "unusedGb": 371}, "/api/models/rows": {"ok": True, "models": rows},
                "/api/model-stores": {"ok": True, "stores": stores}, "/api/model-stores/files": {"ok": True, "libraries": [{"id": "nas", "name": "NAS", "state": "ok", "more": 0, "files": held}]},
                "/api/hf/download/jobs": {"ok": True, "jobs": []}, "/api/engine-ids": {"ok": True, "engineIds": []}, "/api/model-fits": {"ok": True, "fits": {}},
                "/api/model-notes": {"ok": True, "notes": {}, "limit": 700, "root": "(root)", "ratings": {}, "comments": {}, "runners": [{"id": "robot", "jobs": ["robot-policy"]}]}}


class ModelHeadsTest:
    #: What each column was before #725, and the room between two: the name had the rest of the row.
    WAS = {"job": 132, "window": 120, "status": 180, "here": 84, "library": 84, "size": 90, "age": 44, "go": 28}
    GAP = 12
    #: The two views of the list by the place chosen: every place has a column for the disk and one for the library, one place has one.
    VIEWS = {"all": ("name", "job", "window", "status", "here", "library", "age", "go"), "local": ("name", "job", "window", "status", "size", "age", "go")}
    #: Both sides of every width the page changes at, and the windows people have.
    WINDOWS = (720, 721, 900, 901, 960, 1024, 1200, 1201, 1280, 1440, 1880)

    #: The list as the browser paints it next: the heads and the rows, each cell's box and the ink of what it holds, in px of the window.
    LAID = """(async () => {
      await new Promise((painted) => requestAnimationFrame(() => setTimeout(painted)));
      const tree = document.getElementById("mdlTree"), box = tree.getBoundingClientRect();
      const read = (row) => [...row.children].map((cell) => { const range = document.createRange(), at = cell.getBoundingClientRect();
        range.selectNodeContents(cell); const ink = range.getBoundingClientRect(), look = getComputedStyle(cell);
        return { shown: look.display !== "none", below: look.gridRowStart === "2", left: at.left, right: at.right, text: cell.textContent.trim(), from: ink.left, to: ink.right, tall: ink.height,
                 parts: Math.max(at.left, ...[...cell.children].map((part) => part.getBoundingClientRect().right)) }; });
      const rows = [...tree.querySelectorAll(".mdl-row:not(.mdl-head)")].filter((row) => row.checkVisibility());
      return { left: box.left, right: box.right, heads: read(tree.querySelector(".mdl-head")), rows: rows.map(read),
               gap: parseFloat(getComputedStyle(rows[0]).columnGap), one: tree.classList.contains("one") };
    })()"""
    NEAR = .6

    def __init__(self, page):
        self.page = page
        self.problems = []

    def run(self):
        for language in LANGUAGES:
            self.page.window(self.WINDOWS[0])
            self.page.open(language)
            for view in self.VIEWS:
                self.choose(view)
                for window in self.WINDOWS:
                    self.look(language, view, window)
        self.choose("all")
        for language in LANGUAGES:
            self.speak(language)
            for window in (901, 1201):
                self.look(f"{language} after another language", "all", window)
        return self.problems

    def choose(self, view):
        self.page.chrome.eval(f"document.querySelector('.mdl-place[data-scope={view}]').click(); for (const branch of document.querySelectorAll('#mdlTree details')) branch.open = true")

    def speak(self, language):
        """Another language of the open page, chosen in the menu of its header: the list is drawn in it, its heads anew."""
        self.page.chrome.eval("document.querySelector('.mdl-head').dataset.was = ''; document.getElementById('langTrigger').click();"
                              f"document.querySelector('#langMenu [data-lang={language}]').click()")
        self.page.wait("document.querySelector('.mdl-head:not([data-was])')")

    def look(self, language, view, window):
        self.page.window(window)
        self.weigh(f"{language}, {view}, window {window} px", window, self.VIEWS[view], self.page.chrome.eval(self.LAID))

    def weigh(self, where, window, columns, laid):
        def wrong(words):
            if f"{where}: {words}" not in self.problems:  # a branch and what is in it say one thing
                self.problems.append(f"{where}: {words}")
        assert laid["one"] == ("size" in columns) and len(laid["rows"]) >= 8 and len(laid["heads"]) == len(columns), (where, laid)
        heads = {name: cell for name, cell in zip(columns, laid["heads"]) if cell["shown"]}
        if window <= 720:
            if heads and laid["heads"][0]["right"] > laid["heads"][0]["left"]:
                wrong("heads where the list has none")
            return
        if set(columns) - set(heads) != ({"status"} if window <= 1200 else set()):
            wrong(f"the heads that stand are {', '.join(heads)}")
        said = [(name, head) for name, head in heads.items() if head["text"]]
        for name, head in said:
            if head["from"] < head["left"] - self.NEAR or head["to"] > head["right"] + self.NEAR:
                wrong(f"«{head['text']}» asks {head['to'] - head['from']:.1f} px and its column has {head['right'] - head['left']:.1f}")
            if head["tall"] > 24:
                wrong(f"«{head['text']}» stands on two lines")
        for (_, head), (_, after) in zip(said, said[1:]):
            if after["from"] - head["to"] < laid["gap"] / 2:
                wrong(f"«{head['text']}» comes to «{after['text']}» by {after['from'] - head['to']:.1f} px")
        others = [name for name in heads if name != "name"]
        had = heads["go"]["right"] - heads["name"]["left"] - self.GAP * len(others) - sum(self.WAS[name] for name in others)
        asked = sum(max(0, math.ceil(heads[name]["to"] - heads[name]["from"]) - self.WAS[name]) for name in others)
        has = heads["name"]["right"] - heads["name"]["left"]
        if has < had - (0 if "here" in heads and window <= 1201 else asked) - self.NEAR:
            wrong(f"the name has {has:.1f} px of the {had:.1f} it had, and the heads ask {asked}")
        for row in laid["rows"]:
            for name, cell in zip(columns, row):
                if not cell["shown"] or cell["below"]:
                    continue
                if abs(cell["left"] - heads[name]["left"]) > self.NEAR or abs(cell["right"] - heads[name]["right"]) > self.NEAR:
                    wrong(f"«{cell['text']}» does not stand under the head of «{name}»")
                if name in ("window", "here", "library", "size", "age") and cell["text"] and (cell["from"] < cell["left"] - self.NEAR or cell["to"] > cell["right"] + self.NEAR):
                    wrong(f"«{cell['text']}» does not fit the column of «{name}»")
                if name == "job" and cell["parts"] > cell["right"] + self.NEAR:
                    wrong(f"«{cell['text']}» does not fit the column of «{name}»")
            if row[-1]["right"] > laid["right"]:
                wrong(f"the row of «{row[0]['text']}» goes {row[-1]['right'] - laid['right']:.1f} px over the edge of the list")


def main():
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        return 0
    controller = PageController("models", DiskAndLibrary().said)
    chrome = Chrome(binary)
    try:
        problems = ModelHeadsTest(PageInChrome(chrome, controller, "!!document.querySelector('#mdlTree .mdl-head') && !!document.querySelector('.mdl-place[data-scope=local]')")).run()
    finally:
        chrome.close()
        controller.shutdown()
    if problems:
        print(f"models heads in Chrome: FAILED ({len(problems)})", *problems, sep="\n  - ")
        return 1
    windows = ModelHeadsTest.WINDOWS
    print(f"models heads in Chrome OK: every head is whole in its column in {len(LANGUAGES)} languages, with one size and with two, at {len(windows) - 1} widths of the window from {windows[1]} to {windows[-1]} px")
    return 0


if __name__ == "__main__":
    sys.exit(main())
