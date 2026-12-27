#!/usr/bin/env python3
"""The heads over the list of /models in a real Chrome: each stands whole in its column, and the numbers under it (issue #725).

In Russian «БИБЛИОТЕКА» asked 112 px of a column of 84 and «ВОЗРАСТ» 62 px of 44, and the two were printed on each other. Every row of the list
is a grid of its own, so a column cannot size itself to its head: the page measures the heads (static/js/model-heads.js), and every row takes
those widths. This test opens the page itself over made-up answers of the controller, in the page's six languages, with one size column and with
two, and reads what the browser laid out. The window is changed under the open page, from 720 px on, as a person drags its edge.

Pinned at every width from 721 px:
  * each head is whole in its column, on one line, and does not come near the next one; all of them stand, «Status» from 1201 px on, where it has
    a column, and «What for» in no window of 901 to 1120 px: the places and the filters stand beside the list there, and the column's room is
    the name's (issue #772);
  * every row, of a model, an author, a build and a file, has the columns of the heads, and its numbers and its jobs stand inside them;
  * the row ends inside the list;
  * the name of the model gives up no more than the heads ask over what their columns had; with two sizes, up to 1201 px, it gives up nothing where
    the jobs have a column: a box to tick, the folder's mark and the pencil have no room to spare there;
  * a model is known by its name: of «Ling-3.1-flash-1019-GGUF» no less than «Ling-3.1-fl…» is read at 901 px and «Ling-3.1-flash-1019…» at 960 px,
    and from 1024 to 1200 px the whole of it (issue #772); from 1201 px on the status has its column out of the name's room, and that is not
    judged here;
  * the page is no wider than its window.
At 720 px and less there are no heads. The same holds when the language is changed on the open page, with the widths of the language before it
still on the list.

Under one of those heads, «Status», a model's row names every engine ID the model is marked for, and a file's row has its buttons (issue #772). At
1440 px the third mark was cut in two, with no word that there was more. `StatusColumnTest` pins, from a phone's window to the widest, that every
mark, word and button stands whole inside its column, and that a row whose things fit on one line is as low as a row with nothing to say. A name
wider than the column goes on inside its mark: the name and the sign after it stand inside the mark's edge, its round corners too, a name that has
the room stays on one line, and the row is no taller than the mark asks.

On a phone a name has a line of its own (issue #787): beside the two sizes a file of «model / author / quant» kept two letters at 390 px and none at
340. `PhoneNamesTest` pins, from 320 to 720 px, on the disk's own rows, a file on its way here and one that only a library holds: up to 560 px
every name of a model, an author, a build and a file is read whole, from there on at least 12 letters of it; the sizes stand in the same columns
in every row; no button of a row goes over the edge or over the name. The same when the libraries answer after the disk, when nothing of the disk
is listed, and in the list of one place.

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
    WINDOWS = (720, 721, 900, 901, 960, 1024, 1120, 1121, 1200, 1201, 1280, 1440, 1880)
    #: The windows whose list has no column of jobs.
    JOBLESS = range(901, 1121)
    #: The name a person reads the list by, and how much of it is read from a window's width on, as measured where the least is: in Spanish, whose heads
    #: ask the most, beside a scrollbar that takes 15 px. At 901 px that is «Ling-3.1-fl…», 49.7 %: the model and its version. At 960 px it is
    #: «Ling-3.1-flash-1019…», 84.6 %: all but the format. Where the scrollbar takes nothing it is «Ling-3.1-flas…», 56 %, and «Ling-3.1-flash-1019-G…»,
    #: 91 %. With a column of jobs there, 15 % was read at both widths: a letter or two.
    NAME, READ = "Ling-3.1-flash-1019-GGUF", ((1201, 0), (1024, 1), (960, .84), (901, .49), (0, 0))

    #: The list as the browser paints it next: the heads and the rows, each cell's box and the ink of what it holds, in px of the window.
    LAID = """(async () => {
      await new Promise((painted) => requestAnimationFrame(() => setTimeout(painted)));
      const tree = document.getElementById("mdlTree"), box = tree.getBoundingClientRect();
      const read = (row) => [...row.children].map((cell) => { const range = document.createRange(), at = cell.getBoundingClientRect();
        range.selectNodeContents(cell); const ink = range.getBoundingClientRect(), look = getComputedStyle(cell);
        return { shown: look.display !== "none", below: look.gridRowStart === "2", left: at.left, right: at.right, text: cell.textContent.trim(), from: ink.left, to: ink.right, tall: ink.height,
                 parts: Math.max(at.left, ...[...cell.children].map((part) => part.getBoundingClientRect().right)) }; });
      const rows = [...tree.querySelectorAll(".mdl-row:not(.mdl-head)")].filter((row) => row.checkVisibility());
      const names = [...tree.querySelectorAll(".mdl-name")].map((name) => [name.textContent, name.clientWidth / name.scrollWidth]);
      return { left: box.left, right: box.right, heads: read(tree.querySelector(".mdl-head")), rows: rows.map(read), names, over: document.documentElement.scrollWidth - innerWidth,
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
        if set(columns) - set(heads) != ({"status"} if window <= 1200 else set()) | ({"job"} if window in self.JOBLESS else set()):
            wrong(f"the heads that stand are {', '.join(heads)}")
        if laid["over"] > 0:
            wrong(f"the page is {laid['over']} px wider than its window")
        read, least = next(part for name, part in laid["names"] if name == self.NAME), next(least for width, least in self.READ if window >= width)
        if read < least:
            wrong(f"«{self.NAME}» is read to {read:.0%} of its length")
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
        if has < had - (0 if "here" in heads and "job" in heads and window <= 1201 else asked) - self.NEAR:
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


class MarkedModels(DiskAndLibrary):
    """The same files with the most a row's «Status» holds: a model marked for three engine IDs with a note, two of them with names wider than the column;
    one marked for two with no names, and one for a long name alone; a file that an assembly runs, that the library has too, with a newer build on
    Hugging Face and the one before kept; and a file with the newer build alone."""

    BOTH, NEWER, LONE = DiskAndLibrary.FILES
    BIG, SMALL, TABLE = (path.split("/")[0] for path in (BOTH, LONE, "robots/someone/default"))
    #: The engine IDs and their names: none, one of 26 letters, and one as long as a name can be (engine-id-windows.js), with nowhere to break it.
    NAMES = {"E1": "", "E3": "Slate Runner v0.4.18-dev.2", "E33": "NightlyBasaltWithSpeculativeDecoding7c31", "E104": ""}

    @property
    def said(self):
        said = super().said
        for file in said["/api/models/unused"]["files"]:
            if file["path"] in (self.BOTH, self.NEWER):
                file.update(referenced=True, referencedBy=["box:c1", "gpu:c2", "legacy"], readBy=["box:c1", "legacy"])
        said["/api/models/unused"]["assemblies"] = {"box:c1": "For the day (Studio)", "gpu:c2": "For the night (Bay)"}
        worked, told = {"source": "auto", "at": 1766102400}, {"source": "manual", "at": None}
        said["/api/engine-ids"]["engineIds"] = [{"number": number, "engine": "llama-server", "name": name} for number, name in self.NAMES.items()]
        said["/api/model-fits"]["fits"] = {self.BIG: {"E1": worked, "E3": worked, "E33": told}, self.SMALL: {"E1": worked, "E104": told}, self.TABLE: {"E3": worked}}
        said["/api/models/freshness"] = {"ok": True, "checkedAt": 1786000000, "repos": {"r": {"files": {self.BOTH: {"state": "size"}, self.NEWER: {"state": "date"}}}},
                                         "prev": {self.BOTH: {"prev": "/models/before.prev", "prevSize": 271 * GIB}}, "watch": {}}
        said["/api/model-notes"] |= {"notes": {self.BIG: "For the day"}, "runners": [{"id": "llama-server", "icon": "🦙", "labelKey": "runnerLlama"}]}
        return said


class NamedModels(MarkedModels):
    """The same, a build that is on its way here, and two that only the library holds: one nobody checked, one with a name of 71 letters and nowhere to break it."""

    COMING = "Ling-3.1-flash-1019-GGUF/inclusionAI/UD-Q6_K_XL/ling-3.1-flash-1019-UD-Q6_K_XL.gguf"
    KEPT = "old/author/Q2_K/unchecked-Q2_K.gguf"
    LONG = "old/author/Q3_K/" + "a_name_of_one_word_that_goes_on_past_the_edge_of_any_phone_there_is.gguf"
    #: Every row of the open list: four branches of three levels, and what lies in them.
    ROWS = 23

    @property
    def said(self):
        said = super().said
        said["/api/hf/download/jobs"]["jobs"] = [{"jobId": "j1", "status": "running", "done": False, "filePaths": [self.COMING], "current_idx": 0, "file_bytes_done": 3 * GIB, "file_bytes_total": 90 * GIB}]
        said["/api/model-stores/files"]["libraries"][0]["files"] += [{"path": self.KEPT, "size": 9 * GIB, "ageDays": 3, "unchecked": "noheader"}, {"path": self.LONG, "size": 1312 * GIB, "ageDays": 1204}]
        return said


class PhoneNamesTest:
    """The names of the list and the buttons beside them, in the windows of a phone."""

    WINDOWS = (320, 340, 390, 430, 560, 561, 660, 720)
    #: Up to this width a name is read whole, and from here on so many letters of it.
    WHOLE, LETTERS = 560, 12

    NAMED = """(async () => {
      await new Promise((painted) => requestAnimationFrame(() => setTimeout(painted)));
      const tree = document.getElementById("mdlTree"), page = document.documentElement;
      const read = (el, dots) => { const box = el.getBoundingClientRect(), range = document.createRange(), node = el.firstChild;
        return [...node.data].filter((_, i) => { range.setStart(node, i); range.setEnd(node, i + 1); const at = range.getBoundingClientRect(); return at.right <= box.right - dots + .6 && at.bottom <= box.bottom + 1.5; }).length; };
      return { over: page.scrollWidth - innerWidth, one: tree.classList.contains("one"), rows: [...tree.querySelectorAll(".mdl-row:not(.mdl-head)")].filter((row) => row.checkVisibility()).map((row) => {
        const name = row.querySelector(".mdl-name, .mdl-c-name code"), cell = name.closest(".mdl-c-name").getBoundingClientRect(), edge = tree.getBoundingClientRect(), cut = name.scrollWidth > name.clientWidth + 1;
        const parts = [...name.closest(".mdl-c-name").children].filter((part) => part.getBoundingClientRect().width), boxes = parts.map((part) => part.getBoundingClientRect());
        const all = [...parts, ...row.querySelectorAll(".mdl-c-size, .mdl-c-go > *")], at = all.map((part) => part.getBoundingClientRect());
        const says = (part) => part.dataset.t || part.className || part.tagName;
        return { name: name.textContent, read: read(name, cut ? 12 : 0), title: name.title,
                 out: all.filter((part, i) => at[i].left < edge.left - .6 || at[i].right > edge.right + .6 || (parts.includes(part) && (at[i].left < cell.left - .6 || at[i].right > cell.right + .6))).map(says),
                 over: all.flatMap((part, i) => all.slice(i + 1).filter((_, k) => { const b = at[i + 1 + k]; return at[i].left < b.right - .6 && at[i].right > b.left + .6 && at[i].top < b.bottom - .6 && at[i].bottom > b.top + .6; }).map((other) => `${says(part)} and ${says(other)}`)),
                 sizes: [...row.querySelectorAll(".mdl-c-size")].map((size) => Math.round(size.getBoundingClientRect().right - edge.left)) }; }) };
    })()"""

    def __init__(self, page):
        self.page = page
        self.problems = []

    def run(self):
        for language in LANGUAGES:
            self.page.window(self.WINDOWS[0])
            self.page.open(language)
            for view in ("all", "local") if language == "ru" else ("all",):
                self.page.chrome.eval(f"document.querySelector('.mdl-place[data-scope={view}]').click(); for (const branch of document.querySelectorAll('#mdlTree details')) branch.open = true")
                self.look(f"{language}, {view}", NamedModels.ROWS if view == "all" else None)
        self.late()
        return self.problems

    def look(self, where, rows=None):
        for window in self.WINDOWS:
            self.page.window(window)
            self.weigh(f"{where}, window {window} px", window, self.page.chrome.eval(self.NAMED), rows)

    def weigh(self, where, window, laid, rows):
        assert laid["rows"] and (rows is None or len(laid["rows"]) == rows), (where, len(laid["rows"]), [row["name"] for row in laid["rows"]])
        if laid["over"] > 0:
            self.problems.append(f"{where}: the page is {laid['over']} px wider than its window")
        columns = laid["rows"][0]["sizes"]
        for row in laid["rows"]:
            least = len(row["name"]) if window <= self.WHOLE else min(len(row["name"]), self.LETTERS)
            if row["read"] < least:
                self.problems.append(f"{where}: {row['read']} letters of «{row['name']}» are read, of {least}")
            self.problems += [f"{where}: {what} of «{row['name']}» goes over the edge" for what in row["out"]]
            self.problems += [f"{where}: {what} of «{row['name']}» stand on each other" for what in row["over"]]
            if row["sizes"] != columns:
                self.problems.append(f"{where}: the sizes of «{row['name']}» end at {row['sizes']}, those of the first row at {columns}")

    def late(self):
        """The libraries answer after the disk, then a disk has nothing on it: the open list is written anew, with a column of sizes that was not there."""
        said = self.page.controller.said
        library, disk = said["/api/model-stores/files"], said["/api/models/unused"]
        said["/api/model-stores/files"] = {"ok": True, "libraries": [{**library["libraries"][0], "files": []}]}
        self.page.window(390)
        self.page.open("ru")
        for language, answers, rows in (("ru", {}, 16), ("en", {"/api/model-stores/files": library}, NamedModels.ROWS), ("de", {"/api/models/unused": {**disk, "files": [], "unusedCount": 0, "unusedGb": 0}}, 13)):
            said.update(answers)
            if answers:  # a page whose language is changed asks for its list again
                self.page.chrome.eval(f"document.getElementById('langTrigger').click(); document.querySelector('#langMenu [data-lang={language}]').click()")
            self.page.wait(f"[...document.querySelectorAll('#mdlTree .mdl-row:not(.mdl-head)')].length === {rows}")
            self.page.chrome.eval("for (const branch of document.querySelectorAll('#mdlTree details')) branch.open = true")
            self.look(f"{len(answers) and next(iter(answers)) or 'no library yet'}, {language}", rows)
        said["/api/models/unused"] = disk


class StatusColumnTest:
    """What the column «Status» holds, whole at every width: the page is the real one, the boxes are the browser's."""

    #: A phone's windows, both sides of the widths where the column gets a place of its own, and the windows people have.
    WINDOWS = (320, 340, 390, 720, 721, 1200, 1201, 1240, 1280, 1440, 1880)
    #: From this width on the column stands in the row. A row with nothing to say is this tall there, its line with it, and a mark on several lines has
    #: this much around it.
    IN_THE_ROW, LOW, AROUND = 1201, 36, 9
    #: The sign after a mark's words, whole.
    SIGN = 12
    NEAR = .6

    #: Each row's column and what stands in it, a mark by itself: how far each part comes over an edge of the column, and the lines they stand on. Of
    #: a mark, and of the one that says who needs the file, also the lines of its own words, how far they and its sign come over its edge, a round corner
    #: with it, and how large the sign is.
    HELD = """(async () => {
      await new Promise((painted) => requestAnimationFrame(() => setTimeout(painted)));
      const over = (box, edge, round = 0) => Math.max(...[box.left, box.right].flatMap((x) => [box.top, box.bottom].map((y) => {
        const far = Math.min(x - edge.left, edge.right - x), deep = Math.min(y - edge.top, edge.bottom - y);
        return Math.hypot(Math.max(0, round - far), Math.max(0, round - deep)) - round; })));
      const named = (mark) => { const edge = mark.getBoundingClientRect(), sign = mark.lastElementChild.getBoundingClientRect(), range = document.createRange();
        const words = [...mark.childNodes].filter((node) => node.nodeType === Node.TEXT_NODE);
        const lines = words.flatMap((node) => { range.selectNodeContents(node); return [...range.getClientRects()]; }).filter((line) => line.width);
        const round = Math.min(parseFloat(getComputedStyle(mark).borderTopLeftRadius), edge.width / 2, edge.height / 2);
        return { lines: new Set(lines.map((line) => Math.round(line.top))).size, out: Math.max(...[...lines, sign].map((box) => over(box, edge, round))),
                 sign: Math.min(sign.width, sign.height) }; };
      return [...document.querySelectorAll("#mdlTree .mdl-row:not(.mdl-head)")].filter((row) => row.checkVisibility()).map((row) => {
        const cell = row.querySelector(".mdl-c-status"), at = cell.getBoundingClientRect(), look = getComputedStyle(cell);
        const parts = [...cell.children].flatMap((part) => part.matches(".model-fits") ? [...part.children] : [part]).map((part) => {
          const box = part.getBoundingClientRect(), mark = part.matches(".fit-chip"), used = part.matches(".mdl-used");
          return { says: part.textContent.trim() || part.title, mark, used, button: part.matches("button"), middle: (box.top + box.bottom) / 2, wide: box.width, tall: box.height,
                   over: over(box, at), ...(mark || used ? named(part) : { lines: 1, out: 0 }) }; });
        return { name: row.querySelector(".mdl-name, code").textContent, tall: row.getBoundingClientRect().height, wide: at.width,
                 room: at.width - parseFloat(look.paddingLeft) - parseFloat(look.paddingRight), parts }; });
    })()"""

    def __init__(self, page):
        self.page = page
        self.problems = []

    def run(self):
        for language in LANGUAGES:
            self.page.window(self.WINDOWS[0])
            self.page.open(language)
            self.page.chrome.eval("for (const branch of document.querySelectorAll('#mdlTree details')) branch.open = true")
            for window in self.WINDOWS:
                self.page.window(window)
                self.weigh(f"{language}, window {window} px", window, self.page.chrome.eval(self.HELD))
        return self.problems

    def weigh(self, where, window, rows):
        held = tuple(sum(part[kind] for row in rows for part in row["parts"]) for kind in ("mark", "used", "button"))
        assert held == (6, 2, 3), (where, held, rows)
        for row in rows:
            for part in row["parts"]:
                if part["over"] > self.NEAR:
                    self.problems.append(f"{where}: «{part['says']}» of {row['name']} is cut by {part['over']:.0f} px of the column's {row['wide']:.0f}")
                if part["out"] > self.NEAR:
                    self.problems.append(f"{where}: what «{part['says']}» of {row['name']} says comes {part['out']:.0f} px over its own edge")
                if part["mark"] and part["sign"] < self.SIGN - self.NEAR:
                    self.problems.append(f"{where}: the sign of «{part['says']}» of {row['name']} is {part['sign']:.0f} px of {self.SIGN}")
                if part["lines"] > 1 and part["wide"] < row["room"] - self.NEAR:
                    self.problems.append(f"{where}: «{part['says']}» of {row['name']} stands on {part['lines']} lines and leaves {row['room'] - part['wide']:.0f} px beside it")
            lines = {round(part["middle"] / 8) for part in row["parts"]}
            low = max([self.LOW, *(part["tall"] + self.AROUND for part in row["parts"] if part["lines"] > 1)])
            if window >= self.IN_THE_ROW and len(lines) < 2 and row["tall"] > low + self.NEAR:
                self.problems.append(f"{where}: the row of {row['name']} is {row['tall']:.0f} px tall, and what it says beside each other asks {low:.0f}")


def main():
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        return 0
    controller, marked, named = (PageController("models", world().said) for world in (DiskAndLibrary, MarkedModels, NamedModels))
    chrome = Chrome(binary)
    try:
        problems = ModelHeadsTest(PageInChrome(chrome, controller, "!!document.querySelector('#mdlTree .mdl-head') && !!document.querySelector('.mdl-place[data-scope=local]')")).run()
        problems += StatusColumnTest(PageInChrome(chrome, marked, "document.querySelectorAll('#mdlTree .fit-chip').length > 4 && !!document.querySelector('#mdlTree .mdl-mini.prev')")).run()
        problems += PhoneNamesTest(PageInChrome(chrome, named, "document.querySelectorAll('#mdlTree .fit-chip').length > 4 && !!document.querySelector('#mdlTree .mdl-file-incoming')")).run()
    finally:
        chrome.close()
        controller.shutdown()
        marked.shutdown()
        named.shutdown()
    if problems:
        print(f"models heads in Chrome: FAILED ({len(problems)})", *problems, sep="\n  - ")
        return 1
    windows = ModelHeadsTest.WINDOWS
    print(f"models heads in Chrome OK: every head is whole in its column in {len(LANGUAGES)} languages, with one size and with two, at {len(windows) - 1} widths of the window from {windows[1]} to {windows[-1]} px; "
          f"under «Status» every mark, word and button is whole at {len(StatusColumnTest.WINDOWS)} widths from {StatusColumnTest.WINDOWS[0]} px; "
          f"on a phone every name is read, whole up to {PhoneNamesTest.WHOLE} px")
    return 0


if __name__ == "__main__":
    sys.exit(main())
