#!/usr/bin/env python3
"""The left column of /hf in a real Chrome: its words are read whole at every width the column has (issues #745, #727).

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

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_hf_page_chrome.py
"""
import contextlib
import datetime
import http.server
import json
import sys
import threading
import time
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_js_build_focus import Chrome, ROOT  # noqa: E402

LANGUAGES = ("ru", "en", "de", "es", "zh", "ar")
WIDTHS = (360, 400, 452)
KINDS = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml"}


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
                "/api/hf/files": self.listed, "/api/engine-ids": {"ok": True, "engineIds": engines},
                "/api/model-notes": {"ok": True, "ratings": {}, "comments": {}, "runners": [{"id": "llama-server", "icon": "🦙"}, {"id": "basalt", "icon": "⛰"}]}}


class HfController(http.server.ThreadingHTTPServer):
    """The controller /hf asks: the page's files from this tree, and its answers from `said` (path → answer). What `said` has no word for is
    refused, as a controller without that way would."""

    daemon_threads = True

    def __init__(self, models):
        self.models = models
        self.said = {"/api/hf/favorites": {"ok": True, "favorites": []}, "/api/hf/download/jobs": {"ok": True, "jobs": []},
                     "/api/hf/token": {"ok": True, "set": False}, "/health": {"ok": True, "version": "0"}, "/api/auth/me": {"enabled": False}, **models.said}
        super().__init__(("127.0.0.1", 0), HfAnswer)
        threading.Thread(target=self.serve_forever, daemon=True).start()

    @property
    def page(self):
        return f"http://127.0.0.1:{self.server_port}/hf"

    def answer(self, path, query):
        said = self.said.get(path)
        return said(query) if callable(said) else said


class HfAnswer(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked = urlsplit(self.path)
        if asked.path.startswith("/api/") or asked.path == "/health":
            answer = self.server.answer(asked.path, {key: values[0] for key, values in parse_qs(asked.query).items()})
            return self.give(200 if answer else 404, "application/json", json.dumps(answer or {"ok": False}).encode())
        static = ROOT / "static"
        file = (static / ("hf.html" if asked.path == "/hf" else asked.path.lstrip("/"))).resolve()
        if static not in file.parents or not file.is_file():
            return self.give(404, "text/plain", b"")
        return self.give(200, KINDS.get(file.suffix, "application/octet-stream"), file.read_bytes())

    def give(self, code, kind, body):
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        with contextlib.suppress(BrokenPipeError, ConnectionResetError):  # the page was left while its answer was held
            self.end_headers()
            self.wfile.write(body)

    def log_message(self, *args):
        pass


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

    def __init__(self, chrome, controller):
        self.chrome = chrome
        self.controller = controller
        self.problems = []
        self.visits = 0
        self.language = None

    def open(self, language):
        """The page anew in `language`, its words said."""
        c = self.chrome
        if self.language:
            c.call("Page.removeScriptToEvaluateOnNewDocument", {"identifier": self.language})
        source = f'localStorage.setItem("llamacppAdminLang", "{language}"); localStorage.setItem("caravanTourSeen:hf", "1");'
        self.language = c.call("Page.addScriptToEvaluateOnNewDocument", {"source": source})["identifier"]
        self.visits += 1
        c.call("Page.navigate", {"url": f"{self.controller.page}?visit={self.visits}"})
        self.wait(f"location.search === '?visit={self.visits}' && document.documentElement?.lang === '{language}' && !!document.querySelector('.hfp-list .hfp-empty')")

    def wait(self, what):
        for _ in range(500):
            if self.chrome.eval(f"!!({what})"):
                return
            time.sleep(.02)
        raise RuntimeError(f"the page never came to: {what}")

    def column(self, width):
        self.chrome.eval(f"document.querySelector('main.hfp').style.gridTemplateColumns = '{width}px minmax(0, 1fr)'")

    def hint(self, language):
        for width in (360, 452):
            self.column(width)
            hint = self.chrome.eval(self.HINT)
            if not hint["words"] or hint["takes"] > hint["has"]:
                self.problems.append(f"{language}, column {width} px: the hint «{hint['words']}» takes {hint['takes']} px of the {hint['has']} px the search box has")

    #: The moments of a list, in their order: what the test lets come, and what the page shows once it has.
    MOMENTS = {"drawn": "!document.querySelector('.hfp-icon[title^=mmproj]') && document.querySelectorAll('.model-fits').length === {marked}",
               "files": "document.querySelectorAll('.hfp-icon[title^=mmproj]').length === {rows} && document.querySelectorAll('.hfp-aa.is-pending').length === {rows}",
               "benchmarks": "!document.querySelector('.hfp-aa.is-pending')"}

    def come(self, moment):
        """The page brought to a moment of its list: the words sent and the rows drawn, their files known, their benchmarks read."""
        models = self.controller.models
        if moment == "drawn":
            models.files.clear()
            models.come.clear()
            self.chrome.eval("document.getElementById('hfSearchInput').value = 'gemma'; document.getElementById('hfSearchForm').requestSubmit()")
        else:
            {"files": models.files, "benchmarks": models.come}[moment].set()
        rows, marked = len(models.kinds), sum(1 for marks, _, _ in models.kinds.values() if marks)
        self.wait(f"document.querySelectorAll('.hfp-row').length === {rows} && {self.MOMENTS[moment].format(rows=rows, marked=marked)}")

    def rows(self, language):
        """Every row at every width at each moment of the list."""
        read = {}
        for moment in self.MOMENTS:
            self.come(moment)
            for width in WIDTHS:
                self.column(width)
                for row in self.chrome.eval(self.ROWS):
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
        self.chrome.open("about:blank")
        self.chrome.call("Emulation.setDeviceMetricsOverride", {"width": 1432, "height": 900, "deviceScaleFactor": 1, "mobile": False})
        for language in LANGUAGES:
            self.open(language)
            self.hint(language)
            self.rows(language)
        return self.problems


def main():
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        return 0
    models = HfModels()
    controller = HfController(models)
    chrome = Chrome(binary)
    try:
        problems = HfColumnTest(chrome, controller).run()
    finally:
        models.files.set()
        models.come.set()
        chrome.close()
        controller.shutdown()
    if problems:
        print(f"hf page in Chrome: FAILED ({len(problems)})", *problems, sep="\n  - ")
        return 1
    print(f"hf page in Chrome OK: the search hint and the facts of {len(models.kinds)} kinds of rows are read whole in {len(LANGUAGES)} languages at"
          f" {', '.join(map(str, WIDTHS))} px, and no row moves when its files and its benchmarks come")
    return 0


if __name__ == "__main__":
    sys.exit(main())
