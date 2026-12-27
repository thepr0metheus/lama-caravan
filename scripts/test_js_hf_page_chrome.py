#!/usr/bin/env python3
"""The left column of /hf in a real Chrome: its words are read whole at every width the column has (issues #745, #727). And the table of a repository's files in every window,
and the keys of the page's question (#787).

What fits in the column only a browser knows: the width of a word is its font's. So this test opens the page itself, static/hf.html with its
modules and its stylesheets from this tree, in a headless Chrome, over made-up answers of the controller, in the page's six languages. The
column runs from 360 px to 452 px (`main.hfp`, static/css/hf-page.css), and the test holds it to a width by the same property.

Pinned, each by what the browser measures, in all six languages:
  * the search box's hint takes no more room than the box has for words, with the column at 360 px and at 452 px;
  * a model's facts in the list — downloads, likes, size, age — are read whole when the row is drawn, when its files are known and when its
    benchmarks have come: an index, «no data», an index with two more scores; with none, one and three marks of engines, and with files on
    the disk, on a machine and in a library; at 360, 400 and 452 px;
  * nothing moves when the files or the benchmarks come: neither the height of the row nor the place of the facts;
  * what stands beside the facts keeps to the row: a score is there whole or not at all — the index is there wherever no file lies here, and at
    452 px always —, no count and no mark is cut.

The files of the repository opened, a row of every kind, at both sides of every width where the table takes other columns, in all six languages: only a file's name is cut,
to twelve letters or more, and its hover has it whole; the heads, a quant, what lies on the disk, its button and a date are read whole; the bin stands in the table and under the
mouse, and the columns of every row and of the heads are the same. In a window under 541 px a name has a line of its own and is whole (#787: beside the list the date and the bin
went over the edge up to 1022 px, a phone cut the words «On disk», and «fetch new» gave its place to «…» in Russian at any width).

And the question /hf asks before it deletes a file, by the keys of a real browser: Tab and Shift+Tab go round in it and never come to the page under it, a held Enter answers it
once and does not ask again, and the answer gives the keyboard back to the bin (#787: Tab went to the language and the search box, unseen under the window).

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_hf_page_chrome.py
"""
import datetime
import sys
import threading
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _page_in_chrome import LANGUAGES, PageController, PageInChrome  # noqa: E402
from test_js_build_focus import Chrome  # noqa: E402

WIDTHS = (360, 400, 452)


class HfModels:
    """The models the search finds, one of each kind of row: its marks of engines, what of it lies here and what its benchmarks say. The facts are
    as wide as they come: a count of six signs, likes of five, eleven months."""

    MARKS = {"none": (), "one": ("E32",), "three": ("E32", "E6", "E7")}
    AA = {"aa_intelligence": 48.5}
    SCORES = {"index": AA, "nothing": {}, "three-scores": {"arena_elo": 1301, "open_llm_avg": 45.2, **AA}}
    NAMES = {"aa_intelligence": "AA Intelligence", "arena_elo": "Arena Elo", "open_llm_avg": "Open LLM Avg"}

    def __init__(self):
        self.kinds = {f"unsloth/gemma-4-235B-it-{marks}-{scores}-GGUF": (self.MARKS[marks], self.SCORES[scores], 0)
                      for marks in self.MARKS for scores in self.SCORES}
        self.kinds["unsloth/gemma-4-235B-it-here-GGUF"] = ((), self.AA, 12)
        self.kinds["someone/gemma-4-235B-other-format"] = ((), self.AA, 0)
        #: The lists of files, and then the benchmarks, are held until the test lets them come.
        self.files, self.come = threading.Event(), threading.Event()

    def search(self, _query):
        born = (datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(days=335)).strftime("%Y-%m-%dT00:00:00.000Z")
        return {"ok": True, "repos": [{"id": name, "downloads": 999_900 - place, "likes": 88_800, "createdAt": born, "tags": ["gguf"] if "GGUF" in name else []}
                                      for place, name in enumerate(self.kinds)]}

    def marks(self, _query):
        return {"ok": True, "fits": {name.split("/")[1]: {number: {"source": "auto" if number == "E32" else "manual", "at": None} for number in marks}
                                     for name, (marks, _, _) in self.kinds.items() if marks}}

    def listed(self, _query):
        """A list of files: a projector in it gives the row one more icon."""
        self.files.wait(30)
        return {"ok": True, "files": [{"kind": "mmproj", "quant": "", "size": 1, "name": "mmproj.gguf", "path": "mmproj.gguf", "date": ""}]}

    def here(self, query):
        self.files.wait(30)
        files = [f"m-Q{place}_0.gguf" for place in range(self.kinds[query["repo"]][2])]
        copy = [{"store": {"id": "a", "name": "library"}, "size": 1, "mtime": 1}]
        shelf = [{"hostId": "box", "host": "a-machine-with-a-long-name", "shelf": "cache", "dir": "/shelf", "name": "m", "size": 1}]
        return {"ok": True, "localNames": files, "localFiles": {name: {"alsoOn": shelf} for name in files}, "libraryFiles": {name: copy for name in files}}

    def benchmarks(self, query):
        self.come.wait(30)
        scores = self.kinds[query["repo"]][1]
        return {"ok": True, "scores": scores, "inline": list(scores), "groups": [], "meta": {key: [self.NAMES[key], "", "", "", ""] for key in scores}}

    @property
    def said(self):
        engines = [{"number": number, "engine": engine, "name": ""} for number, engine in (("E6", "llama-server"), ("E7", "llama-server"), ("E32", "basalt"))]
        return {"/api/hf/search": self.search, "/api/model-fits": self.marks, "/api/hf/local-check": self.here, "/api/hf/benchmarks": self.benchmarks,
                "/api/hf/files": self.listed, "/api/engine-ids": {"ok": True, "engineIds": engines}, "/api/hf/favorites": {"ok": True, "favorites": []},
                "/api/hf/download/jobs": {"ok": True, "jobs": []}, "/api/hf/token": {"ok": True, "set": False},
                "/api/model-notes": {"ok": True, "ratings": {}, "comments": {}, "runners": [{"id": "llama-server", "icon": "🦙"}, {"id": "basalt", "icon": "⛰"}]}}


class HfColumnTest:
    #: What the hint takes and what the box has for it: the box without its padding, the words in the box's own font.
    HINT = """(() => {
      const box = document.getElementById("hfSearchInput"), look = getComputedStyle(box), pen = document.createElement("canvas").getContext("2d");
      pen.font = look.font;
      return { words: box.placeholder, takes: Math.ceil(pen.measureText(box.placeholder).width),
               has: Math.floor(box.clientWidth - parseFloat(look.paddingLeft) - parseFloat(look.paddingRight)) };
    })()"""

    #: Each row of the list: what its facts need and have, their place and the row's height, whether its index is seen, and what is seen in part or
    #: not at all where it has to be seen whole.
    ROWS = """[...document.querySelectorAll(".hfp-row")].map((row) => {
      const facts = row.querySelector(".hfp-meta"), box = row.getBoundingClientRect(), at = facts.getBoundingClientRect(), look = getComputedStyle(row);
      const left = box.left + parseFloat(look.paddingLeft), right = box.right - parseFloat(look.paddingRight), out = [];
      const shown = (el) => { let see = { left, right, top: box.top, bottom: box.bottom };
        for (let up = el.parentElement; up && up !== row; up = up.parentElement) if (getComputedStyle(up).overflow !== "visible") { const r = up.getBoundingClientRect();
          see = { left: Math.max(see.left, r.left), right: Math.min(see.right, r.right), top: Math.max(see.top, r.top), bottom: Math.min(see.bottom, r.bottom) }; }
        const r = el.getBoundingClientRect(), near = 0.6;
        if (r.left >= see.left - near && r.right <= see.right + near && r.top >= see.top - near && r.bottom <= see.bottom + near) return "whole";
        return r.top >= see.bottom - near || r.left >= see.right - near ? "none" : "part"; };
      for (const el of row.querySelectorAll(".fit-chip, .hfp-local, .hfp-lib")) if (shown(el) !== "whole") out.push(`${el.textContent.trim()} ${shown(el)}`);
      for (const el of row.querySelectorAll(".hfp-aa-k, .hfp-aa b, .hfp-aa.is-none, .hfp-bchip")) if (shown(el) === "part") out.push(`${el.textContent.trim()} part`);
      const index = row.querySelector(".hfp-aa b, .hfp-aa.is-none");
      return { model: row.dataset.repo.split("-235B-")[1].replace("-GGUF", ""), needs: facts.scrollWidth, has: facts.clientWidth, height: box.height, x: at.left - box.left, y: at.top - box.top,
               index: index ? shown(index) : "", local: !!row.querySelector(".hfp-local"), out };
    })"""

    def __init__(self, page, models):
        self.page = page
        self.models = models
        self.problems = []

    def column(self, width):
        self.page.chrome.eval(f"document.querySelector('main.hfp').style.gridTemplateColumns = '{width}px minmax(0, 1fr)'")

    def hint(self, language):
        for width in (360, 452):
            self.column(width)
            hint = self.page.chrome.eval(self.HINT)
            if not hint["words"] or hint["takes"] > hint["has"]:
                self.problems.append(f"{language}, column {width} px: the hint «{hint['words']}» takes {hint['takes']} px of the {hint['has']} px the search box has")

    #: The moments of a list, in their order: what the test lets come, and what the page shows once it has.
    MOMENTS = {"drawn": "!document.querySelector('.hfp-icon[title^=mmproj]') && document.querySelectorAll('.model-fits').length === {marked}",
               "files": "document.querySelectorAll('.hfp-icon[title^=mmproj]').length === {rows} && document.querySelectorAll('.hfp-aa.is-pending').length === {rows}",
               "benchmarks": "!document.querySelector('.hfp-aa.is-pending')"}

    def come(self, moment):
        """The page brought to a moment of its list: the words sent and the rows drawn, their files known, their benchmarks read."""
        models = self.models
        if moment == "drawn":
            models.files.clear()
            models.come.clear()
            self.page.chrome.eval("document.getElementById('hfSearchInput').value = 'gemma'; document.getElementById('hfSearchForm').requestSubmit()")
        else:
            {"files": models.files, "benchmarks": models.come}[moment].set()
        rows, marked = len(models.kinds), sum(1 for marks, _, _ in models.kinds.values() if marks)
        self.page.wait(f"document.querySelectorAll('.hfp-row').length === {rows} && {self.MOMENTS[moment].format(rows=rows, marked=marked)}")

    def rows(self, language):
        """Every row at every width at each moment of the list."""
        read = {}
        for moment in self.MOMENTS:
            self.come(moment)
            for width in WIDTHS:
                self.column(width)
                for row in self.page.chrome.eval(self.ROWS):
                    read[width, row["model"], moment] = row
        for (width, model, moment), row in read.items():
            where = f"{language}, column {width} px, {model}, {moment}"
            if row["needs"] > row["has"]:
                self.problems.append(f"{where}: the facts have {row['has']} px of the {row['needs']} px they need")
            if row["out"]:
                self.problems.append(f"{where}: not whole in the row: {'; '.join(row['out'])}")
            if moment == "benchmarks" and row["index"] != "whole" and (width == WIDTHS[-1] or not row["local"]):
                self.problems.append(f"{where}: the index is not seen: {row['index']}")
            first = read[width, model, "drawn"]
            moved = [f"{name} {first[key]:.1f} → {row[key]:.1f}" for name, key in (("height", "height"), ("facts across", "x"), ("facts down", "y"))
                     if abs(first[key] - row[key]) > .05]
            if moved:
                self.problems.append(f"{where}: the row has moved since it was drawn: {', '.join(moved)}")

    def run(self):
        self.page.window(1432)
        for language in LANGUAGES:
            self.page.open(language)
            self.hint(language)
            self.rows(language)
        return self.problems


class HfFilesTest:
    """The files of the repository opened, in every window: what the table says is read, and what it offers is within reach (#787)."""

    REPO, NAME = "made-up/gemma-4-12B-it-GGUF", "gemma-4-12B-it"
    #: Both sides of every width where the table takes other columns, and the windows people have.
    WINDOWS = (1440, 1280, 1248, 1247, 1100, 1022, 930, 901, 900, 796, 795, 660, 541, 540, 430, 390, 340, 320)
    #: What is left of a name, and from which window on it stands in its row with a date: a narrower one gives it a line of its own, whole.
    LETTERS, IN_THE_ROW = 12, 541
    #: From this window on no row but the one of two files of one quant takes a second line, and that line is this tall in any window.
    WIDE, LOW, TWIN = 1248, 36, 18
    #: From this window on a mark of the disk stands on one line with the first of its words.
    TOGETHER = 340
    GB = 1 << 30

    #: Each row of the tables: how much of its file's name is read, what of the rest is not whole, where its columns begin, and what is wrong with its place.
    LAID = """(async () => {
      await new Promise((painted) => requestAnimationFrame(() => setTimeout(painted)));
      const repo = document.getElementById("hfRepo"), place = repo.querySelector(".hfp-repo-body"), look = getComputedStyle(place), range = document.createRange(), near = .6;
      const at = (el) => el.getBoundingClientRect(), says = (el) => (el.textContent.trim() || el.dataset?.t || el.tagName).replace(/\\s+/g, " ");
      const inside = (box, edge) => box.left >= edge.left - near && box.right <= edge.right + near && box.top >= edge.top - near && box.bottom <= edge.bottom + near;
      const edge = { left: at(place).left + parseFloat(look.paddingLeft), right: at(place).right - parseFloat(look.paddingRight), top: -1e9, bottom: 1e9 };
      const letters = (cell) => { const box = at(cell), dots = cell.scrollWidth > cell.clientWidth ? 7 + parseFloat(getComputedStyle(cell).paddingRight) : 0, node = cell.firstChild;
        return [...node.data].filter((_, i) => { range.setStart(node, i); range.setEnd(node, i + 1); return inside(range.getBoundingClientRect(), { left: box.left, right: box.right - dots, top: box.top, bottom: box.bottom }); }).length; };
      const words = (cell) => { const walk = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT), lines = [];
        for (let node; (node = walk.nextNode());) if (!node.parentElement.closest(".hfp-twin")) { range.selectNodeContents(node); lines.push(...range.getClientRects()); }
        return lines; };
      // A cell that ends in dots drops a button whole and leaves its place as it was: only the cell's own width says so.
      const whole = (cell) => { const nodes = [...cell.querySelectorAll("*")].filter((el) => !el.closest("svg, .hfp-twin"));
        return inside(at(cell), edge) && nodes.every((el) => inside(at(el), at(cell)) && el.getClientRects().length === 1) && words(cell).every((line) => inside(line, at(cell)))
          && (getComputedStyle(cell).textOverflow !== "ellipsis" || cell.scrollWidth <= cell.clientWidth); };
      const reached = (button) => { button.scrollIntoView({ block: "center" }); const box = at(button); return button.contains(document.elementFromPoint((box.left + box.right) / 2, (box.top + box.bottom) / 2)); };
      // The sign of a mark stands before the first of its words, on their line.
      const apart = (mark) => { const sign = mark.querySelector("svg"); range.selectNodeContents(mark.lastChild); return sign && at(mark).width && range.getClientRects()[0].top > at(sign).bottom - 4; };
      // A word whose letters stand on two lines. A sign of Chinese is a word of its own, and a hyphen lets a word go on.
      const torn = (cell) => { const walk = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT), found = [];
        for (let node; (node = walk.nextNode());) for (const word of node.data.matchAll(/[^\\s\\-\\u2e80-\\u9fff]+/g)) {
          range.setStart(node, word.index); range.setEnd(node, word.index + word[0].length);
          const lines = [...range.getClientRects()]; if (lines.length > 1 && lines.at(-1).top > lines[0].top + 4) found.push(word[0]); }
        return found; };
      const astray = (cell) => { let line = null; return [...cell.children].filter((el) => { const first = !line || at(el).top >= line.bottom - 4; if (first) line = at(el); return first && Math.abs(at(el).left - at(cell.firstElementChild).left) > near; }); };
      return { over: Math.max(document.documentElement.scrollWidth - innerWidth, repo.scrollWidth - repo.clientWidth),
        bar: [...document.querySelectorAll(".hfp-dock-bar > *")].filter((one) => at(one).left < -near || at(one).right > document.documentElement.clientWidth + near).map(says),
        groups: [...repo.querySelectorAll(".hfp-bits")].filter((row) => Math.abs(at(row.cells[0]).width - (edge.right - edge.left)) > 1).map(says), rows: [...repo.querySelectorAll(".hfp-files tr:not(.hfp-bits)")].map((row) => {
        const cells = [...row.cells].filter((cell) => cell.getClientRects().length), name = row.querySelector(".fn"), rest = cells.filter((cell) => cell !== name);
        return { says: row.dataset.tId || "the heads", seven: row.cells.length === 7, dated: !!row.cells[5]?.getClientRects().length, tall: at(row).height, twin: Math.round(row.querySelector(".hfp-twin")?.offsetHeight ?? 0),
                 name: name && { text: name.textContent, read: letters(name), title: name.title }, columns: cells.filter((cell) => cell !== (row.cells.length === 7 ? row.cells[2] : name)).map((cell) => Math.round(at(cell).left)),
                 cut: rest.filter((cell) => !whole(cell)).map(says), torn: rest.flatMap(torn), out: [...row.querySelectorAll("button, input")].filter((button) => !reached(button)).map(says),
                 astray: row.dataset.tId && row.cells[4] ? astray(row.cells[4]).map(says) : [], apart: [...row.querySelectorAll(".hfp-fresh:not(.hfp-in-lib)")].filter(apart).map(says), lines: cells.filter((cell) => parseFloat(getComputedStyle(cell).borderBottomWidth) && at(cell).bottom < at(row).bottom - 1).length }; }) };
    })()"""

    def __init__(self, page):
        self.page, self.chrome, self.said = page, page.chrome, page.controller.said
        self.problems = []

    @classmethod
    def answers(cls):
        """A row of every kind. On this disk: a build that matches, in twelve files and in a library too, another build, one with no date to compare, one file of two and a companion;
        in a library alone: a build that matches and another one. Two files of one quant, a file with neither a quant nor a date, a companion for the build ticked, and weights the caravan does not read."""
        day = datetime.datetime.now(datetime.timezone.utc).replace(hour=12, minute=0, second=0, microsecond=0) - datetime.timedelta(days=335)
        at = int(day.timestamp())

        def file(quant, size, name=None, kind="model", date=day.strftime("%Y-%m-%dT10:00:00.000Z")):
            path = name or f"{cls.NAME}-{quant}.gguf"
            return {"kind": kind, "quant": quant, "size": int(size * cls.GB), "name": path.split("/")[-1], "path": path, "date": date}

        def copy(name, size, mtime=at):
            return {"path": f"m/{name}", "size": int(size * cls.GB), "mtime": mtime}

        parts = [file("UD-Q5_K_XL", 1.1, f"{cls.NAME}-UD-Q5_K_XL-{part:05d}-of-00012.gguf") for part in range(1, 13)]
        halves = [file("Q6_K", 5, f"{cls.NAME}-Q6_K-{part:05d}-of-00002.gguf") for part in (1, 2)]
        files = [file("BF16", 123.7), file("Q8_0", 12.6), *halves, *parts, file("Q5_K_M", 8.4), file("Q5_K_S", 8.2), file("Q4_K_M", 7.3), file("Q4_K_M", 7.4, f"made-with-an-importance-matrix/{cls.NAME}-Q4_K_M.gguf"),
                 file("", 6, "a-build-whose-name-says-no-quant.gguf", date=""), file("F16", .85, "mmproj-F16.gguf", "mmproj"), file("BF16", .85, "mmproj-BF16.gguf", "mmproj")]
        here = {one["name"]: copy(one["name"], 1.1) for one in parts}
        here |= {f"{cls.NAME}-Q5_K_M.gguf": copy("a", 8.1), f"{cls.NAME}-Q5_K_S.gguf": copy("b", 8.2, 0), halves[0]["name"]: copy("c", 5), "mmproj-F16.gguf": copy("d", .85)}
        library = {**{one["name"]: 1.1 for one in parts}, f"{cls.NAME}-Q8_0.gguf": 12.6, f"{cls.NAME}-BF16.gguf": 100}
        weights = [{"name": "model-that-nobody-reads.onnx_data", "path": "onnx/model-that-nobody-reads.onnx_data", "size": 2 * cls.GB}]
        return {**HfQuestionTest.said(), "/api/hf/files": {"ok": True, "files": files, "otherWeights": weights},
                "/api/hf/local-check": {"ok": True, "localNames": list(here), "localFiles": {name: {**one, "copies": [one]} for name, one in here.items()},
                                        "libraryFiles": {name: [{"store": {"id": "a", "name": "library"}, **copy(name, size)}] for name, size in library.items()}}}

    ROWS = 13

    def open(self, language):
        self.page.window(1440)
        self.page.open(language)
        self.chrome.eval("document.getElementById('hfSearchInput').value = 'gemma'; document.getElementById('hfSearchForm').requestSubmit()")
        self.page.wait("document.querySelector('.hfp-row')")
        self.come()
        self.chrome.eval("document.querySelector('#hfRepo [data-act=pick]').click()")
        self.page.wait("document.querySelector('#hfRepo .hfp-rec')")

    def come(self, bins=5):
        """The repository opened, or pressed once more: the page asks the disk again and keeps the table it has until the answer comes."""
        self.chrome.eval("document.querySelector('.hfp-row').click()")
        self.page.wait(f"document.querySelectorAll('#hfRepo .hfp-files tr:not(.hfp-bits)').length === {self.ROWS} && document.querySelectorAll('#hfRepo [data-act=delete]').length === {bins}")

    def look(self, where):
        for window in self.WINDOWS:
            self.page.window(window)
            self.weigh(f"{where}, window {window} px", window, self.chrome.eval(self.LAID))

    def weigh(self, where, window, laid):
        if laid["over"] > 0:
            self.problems.append(f"{where}: the files go {laid['over']} px over the edge")
        self.problems += [f"{where}: the head of a group, «{one}», is not as wide as the table" for one in laid["groups"]]
        self.problems += [f"{where}: «{one}» of the bar goes over the window's edge" for one in laid["bar"]]
        columns = {row["seven"]: row["columns"] for row in reversed(laid["rows"])}
        for row in laid["rows"]:
            at, name = f"{where}, {row['says']}", row["name"]
            if name and name["read"] < (len(name["text"]) if window < self.IN_THE_ROW else min(len(name["text"]), self.LETTERS)):
                self.problems.append(f"{at}: {name['read']} letters of «{name['text']}» are read")
            if name and name["text"].split("/")[-1] not in name["title"]:
                self.problems.append(f"{at}: the hover of the name says «{name['title']}»")
            for what, kind in (("is not read whole", "cut"), ("is torn in two", "torn"), ("is not under the mouse", "out"), ("begins its line away from the others", "astray")):
                self.problems += [f"{at}: «{one}» {what}" for one in row[kind]]
            if window >= self.TOGETHER:
                self.problems += [f"{at}: the sign of «{one}» is left on a line of its own" for one in row["apart"]]
            if row["twin"] > self.TWIN:
                self.problems.append(f"{at}: what tells it from the other file of its quant is {row['twin']} px tall")
            if row["columns"] != columns[row["seven"]]:
                self.problems.append(f"{at}: its columns begin at {row['columns']}, those of the heads at {columns[row['seven']]}")
            if row["seven"] and row["dated"] != (window >= self.IN_THE_ROW):
                self.problems.append(f"{at}: the date {'stands' if row['dated'] else 'does not stand'} in the row")
            if row["lines"]:
                self.problems.append(f"{at}: a line is drawn in the middle of the row")
            if window >= self.WIDE and not row["twin"] and row["tall"] > self.LOW:
                self.problems.append(f"{at}: the row takes a second line, {row['tall']:.0f} px")

    def late(self):
        """The disk has not answered when the table is drawn, then its answer comes; then nothing is left there."""
        whole = self.said["/api/hf/local-check"]
        self.said["/api/hf/local-check"] = None
        self.page.window(1440)
        self.page.open("ru")
        self.chrome.eval("document.getElementById('hfSearchInput').value = 'gemma'; document.getElementById('hfSearchForm').requestSubmit()")
        self.page.wait("document.querySelector('.hfp-row')")
        for where, answer, bins in (("the disk has not answered", None, 0), ("its answer came", whole, 5), ("nothing is left there", {"ok": True, "localNames": [], "localFiles": {}, "libraryFiles": {}}, 0)):
            self.said["/api/hf/local-check"] = answer
            self.come(bins)
            self.look(where)
        self.said["/api/hf/local-check"] = whole

    def run(self):
        for language in LANGUAGES:
            self.open(language)
            self.look(language)
        self.late()
        return self.problems


class HfQuestionTest:
    """A file of the repository opened is deleted: the question over the page, and where its keys go."""

    REPO = "made-up/gemma-4-12B-it-GGUF"
    FILES = {"m-Q4_K_M.gguf": "Q4_K_M", "m-Q8_0.gguf": "Q8_0"}
    #: What has the keyboard, and whether it stands in the question.
    AT = "[document.activeElement.dataset.t || document.activeElement.dataset.act || document.activeElement.tagName, !!document.activeElement.closest('.hf-confirm-overlay')]"
    STANDS = "document.querySelectorAll('.hf-confirm-overlay').length"

    def __init__(self, page):
        self.page, self.chrome = page, page.chrome
        self.problems = []

    @classmethod
    def said(cls):
        """The one repository the search finds, its two files, both on the disk."""
        files = [{"kind": "model", "quant": quant, "size": 7 << 30, "name": name, "path": name, "date": ""} for name, quant in cls.FILES.items()]
        return {**HfModels().said, "/api/model-fits": {"ok": True, "fits": {}}, "/api/hf/benchmarks": {"ok": True, "scores": {}, "inline": [], "groups": [], "meta": {}},
                "/api/hf/search": {"ok": True, "repos": [{"id": cls.REPO, "downloads": 10, "likes": 1, "createdAt": "2026-08-10T00:00:00.000Z", "tags": ["gguf"]}]},
                "/api/hf/files": {"ok": True, "files": files}, "/api/hf/local-check": {"ok": True, "localNames": list(cls.FILES), "localFiles": {name: {"sizeBytes": 7 << 30, "copies": [{"path": f"m/{name}", "sizeBytes": 7 << 30, "referencedBy": [], "readBy": []}]} for name in cls.FILES}}}

    def key(self, key, code, text="", held=0, shift=False):
        said = {"key": key, "code": key, "windowsVirtualKeyCode": code, "modifiers": 8 if shift else 0}
        for repeat in (False, *[True] * held):
            self.chrome.call("Input.dispatchKeyEvent", {"type": "keyDown", "autoRepeat": repeat, **said, **({"text": text} if text else {})})
        self.chrome.call("Input.dispatchKeyEvent", {"type": "keyUp", **said})
        return self.chrome.eval(self.AT)

    def expect(self, what, got, want):
        if got != want:
            self.problems.append(f"{what}: {got!r}, expected {want!r}")

    def run(self):
        self.page.window(1432)
        self.page.open("ru")
        self.chrome.eval("document.getElementById('hfSearchInput').value = 'gemma'; document.getElementById('hfSearchForm').requestSubmit()")
        self.page.wait("document.querySelector('.hfp-row')")
        self.chrome.eval("document.querySelector('.hfp-row').click()")
        self.page.wait("document.querySelectorAll('#hfRepo [data-act=delete]').length === 2")
        self.chrome.eval("document.querySelector('#hfRepo [data-act=delete]').focus()")
        self.key("Enter", 13, "\r", held=6)
        self.page.wait(self.STANDS)
        no, yes = ["hf-confirm-cancel", True], ["hf-confirm-ok", True]
        self.expect("Enter held on the bin asks once, the keyboard is on «Cancel»", [self.chrome.eval(self.STANDS), self.chrome.eval(self.AT)], [1, no])
        self.expect("Tab goes round in the question", [self.key("Tab", 9) for _ in range(4)], [yes, no, yes, no])
        self.expect("and Shift+Tab the other way", [self.key("Tab", 9, shift=True) for _ in range(3)], [yes, no, yes])
        self.key("Tab", 9)
        self.key("Enter", 13, "\r", held=6)
        self.expect("Enter held on «Cancel» answers once: no new question, the keyboard is on the bin", [self.chrome.eval(self.STANDS), self.chrome.eval(self.AT)], [0, ["hf-file-delete", False]])
        return self.problems


def main():
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        return 0
    models = HfModels()
    controller, house, shelf = PageController("hf", models.said), PageController("hf", HfQuestionTest.said()), PageController("hf", HfFilesTest.answers())
    chrome, drawn = Chrome(binary), "!!document.querySelector('.hfp-list .hfp-empty')"
    try:
        problems = HfFilesTest(PageInChrome(chrome, shelf, drawn)).run() + HfQuestionTest(PageInChrome(chrome, house, drawn)).run() + HfColumnTest(PageInChrome(chrome, controller, drawn), models).run()
    finally:
        models.files.set()
        models.come.set()
        chrome.close()
        controller.shutdown()
        house.shutdown()
        shelf.shutdown()
    if problems:
        print(f"hf page in Chrome: FAILED ({len(problems)})", *problems, sep="\n  - ")
        return 1
    print(f"hf page in Chrome OK: the search hint and the facts of {len(models.kinds)} kinds of rows are read whole in {len(LANGUAGES)} languages at"
          f" {', '.join(map(str, WIDTHS))} px, no row moves when its files and its benchmarks come, the files of a repository are read and within reach in {len(HfFilesTest.WINDOWS)} windows,"
          " and the question of a deletion keeps the keys")
    return 0


if __name__ == "__main__":
    sys.exit(main())
