#!/usr/bin/env python3
"""The three columns of the main board at every width of the window, in a real Chrome (issue #787, Б1).

Until #787 the board kept 1148 px at any window wider than a phone's: from 721 to 1195 px its page scrolled sideways, and at 930 px the machines stood past the edge.
Now the columns give up their own width down to 901 px, and below that they stand one under another, as on a phone. Whether a name still has room only a browser knows.

The page is the real one over a made-up controller (`Full`): nine clients, one machine with two cards and speeds, one with a long name, an old scout and a hot card, one
silent and one that never reported, an account with two limits and one with a name longer than its line. `WINDOWS` are looked at in six languages and both themes:
  * the page is no wider than the window, and neither is its bar; no word of the board is cut, goes out of its card or stands on another; «GPU 0», the
    card's name, its figures and the entry's address are not broken in two while their row has a line for them;
  * from 901 px up the clients, Routing's card and the machines stand side by side, in that order and of one width, and the page itself does not scroll;
  * at 900 px and less they stand one under another in the same order, and only the page scrolls.
The same is read of a board with nothing in it, and of one whose first answer comes a second late: before it and after it.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_board_widths_chrome.py [--only full|bare|late] [--shots DIR]
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _page_in_chrome import LANGUAGES, PageController  # noqa: E402
from test_js_clients_chrome import Clients, Owner  # noqa: E402
from test_js_engine_moves_chrome import Walk, main  # noqa: E402

#: The narrowest window in which the three columns stand side by side.
ABREAST = 901
#: The widest window in which the columns give up their width: down from it whatever has no room on its line stands under it.
SHRUNK = 1195


class Bare(Clients):
    """A caravan with nothing in it yet: no client, no machine, no account."""

    MACHINES, ACCOUNTS, PROVIDERS = (), (), {}

    def __init__(self, wait=0):
        super().__init__()
        self.wait = wait
        self.rows = []

    def topology(self, _query=None):
        time.sleep(self.wait)
        self.wait = 0
        return {**super().topology(), "routers": [{"id": "router:default", "name": "Default", "outputs": []}], "nodes": list(self.MACHINES), "cloudAccounts": list(self.ACCOUNTS),
                "boardProviders": [{"kind": kind, "accounts": names} for kind, names in self.PROVIDERS.items()]}


class Full(Bare):
    """A caravan with everything a column may hold."""

    NOW = time.time()

    @staticmethod
    def card(index, name, total, used, heat="41"):
        return {"index": index, "uuid": f"GPU-{index}-{name}", "name": f"NVIDIA GeForce {name}", "vendor": "nvidia", "driverStatus": "ok", "memoryTotalMiB": str(total), "memoryUsedMiB": str(used),
                "memoryFreeMiB": str(total - used), "utilizationGpuPct": "97", "temperatureC": heat, "powerDrawW": "431.50", "outside": [], "history": [[Full.NOW - 4 * at, used, 97, 431] for at in range(40, 0, -1)]}

    @staticmethod
    def machine(name, **over):
        return {"id": name, "name": name, "role": "host", "online": True, "waiting": False, "ip": "192.0.2.41", "platform": "linux", "lastSeen": Full.NOW, "scoutVersion": "2.91.0", "engines": [], "entryModels": [], "servers": [], "gpus": [],
                "cpu": {"loadPct": 100.0, "ncpu": 32, "logicalCores": 32, "physicalCores": 16, "availableCores": 32, "ram": {"usedGb": 108.4, "totalGb": 125.6}}, **over}

    @staticmethod
    def cell(name, **over):
        return {"id": f"remote:{name}", "cellId": name, "port": 28601, "model": f"{name}.gguf", "phase": "running", "status": {"phase": "running"}, "isRemote": True, "gpuIndexes": [0], "gpuMem": {"0": 9000}, "promptTps": 12345.6, "genTps": 123.4, "requestsProcessing": 1, **over}

    @staticmethod
    def account(name, **over):
        return {"id": name, "type": "custom", "name": name, "baseUrl": "https://api.example.org/v1", "authMode": "apiKey", "accountType": "", "subscription": False, "hasCredential": True, "keyLast4": "0a1b", "usedIn": [], **over}

    MACHINES = property(lambda self: (
        self.machine("north", gpus=[self.card(0, "RTX 3090", 24576, 21197), self.card(1, "RTX 5090", 32607, 31216)], servers=[self.cell("coder")]),
        self.machine("render-box-in-the-hall-by-the-window", scoutVersion="", gpus=[self.card(0, "RTX 5090 Laptop GPU", 24576, 21197, "88")], servers=[self.cell("ear", phase="stopped")]),
        self.machine("cellar", online=False, lastSeen=self.NOW - 90000), self.machine("attic", online=False, waiting=True, cpu=None)))
    ACCOUNTS = property(lambda self: (
        self.account("Plan", accountType="openai-subscription", type="openai-subscription", subscription=True),
        self.account("North lab"), self.account("A laboratory of the house by the river, second key")))
    #: The last one has no account yet.
    PROVIDERS = {"openai-subscription": ["Plan"], "custom": ["North lab", "A laboratory of the house by the river, second key"], "openrouter": []}

    def __init__(self, wait=0):
        super().__init__(wait)
        self.rows = [self.row(at, name, mark) for at, (name, mark) in enumerate((*self.KEPT, ("Workshop assistant with a name that is long", None), ("workshop_assistant_whose_name_is_one_word", None)))]

    @property
    def said(self):
        limits = [{"windowSeconds": seconds, "remainingPct": left, "resetsAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(self.NOW + seconds))} for seconds, left in ((18000, 64), (604800, 38))]
        return {**super().said, "/api/cloud-accounts/subscription-usage": lambda _query: {"ok": True, "limits": limits}}


EYE = r"""
addEventListener("DOMContentLoaded", () => {
  const parts = eye.parts;
  // The words under a «?» are no words of the column: they open over the page.
  eye.parts = (home) => parts(home).filter((el) => !el.closest(".tooltip"));
  Object.assign(eye, {
    COLUMNS: ["#topologyClients", ".router-card", ".lane-servers > .board-scroll"],
    HOLDS: ".consumer-line, .consumer-acts, .node-head, .node-gpu-head, .node-gpu-meta, .node-cpu-row, .gpu-metric, .gpu-metric-card, .topology-card-head, .provider-group-head, .board-col-title, .topbar, .topbar .actions",
    // The heads of the columns, then what stands under them, and the bar.
    homes: () => [...eye.all(".board-col-title"), ...eye.COLUMNS.map((what) => document.querySelector(what)), document.querySelector(".topbar")].filter((el) => el.checkVisibility()),
    // Broken in two though its row has a line for it: a number under its «GPU», half of the entry's address under the other.
    broken: () => eye.all(".node-gpu-head > *, .cv-entry-url").filter((el) => {
      const words = document.createRange(); words.selectNodeContents(el);
      const lines = [...words.getClientRects()], long = lines.reduce((sum, line) => sum + line.width, 0), row = el.closest(".node-gpu-head, .cv-entry");
      return new Set(lines.map((line) => Math.round(line.top))).size > 1 && long <= row.clientWidth - 4;
    }).map((el) => `«${eye.said(el)}» is broken in two`),
    // `abreast`: the columns stand side by side. `whole`: every word is read whole — wider than that a long name and a machine's speed may end with an ellipsis, as they did.
    // The wide buttons lose 2 px of a word under their «＋» at any width: that is not of this test.
    board(abreast, whole) {
      const low = eye.all(".topology-head-add, .scout-find-open").map((el) => `«${eye.said(el)}» is cut below`);
      const bad = new Set(eye.homes().flatMap((home) => eye.place(home, eye.HOLDS)).filter((what) => !low.includes(what) && (whole || !what.includes("is cut: "))).concat(eye.broken()));
      const row = [document.querySelector(".topology-column"), document.querySelector(".router-card"), document.querySelector(".lane-servers")].map(eye.box), [clients, routing, machines] = row, page = document.documentElement;
      for (const head of eye.all(".machine-glance .node-head")) {
        const [dot, name] = [".node-dot", ".machine-name"].map((what) => eye.box(head.querySelector(what)));
        if (dot.bottom <= name.top || dot.right > name.left) bad.add(`the dot of «${eye.said(head)}» does not stand beside its name`);
      }
      const [wide, high] = [["left", "right"], ["top", "bottom"]].map((ends) => row.map((r) => ends.map((end) => Math.round(r[end])).join("–")));
      if (abreast) {
        if (!(clients.right < routing.left && routing.right < machines.left)) bad.add(`the columns do not stand side by side: ${wide}`);
        if (Math.max(...row.map((r) => r.width)) - Math.min(...row.map((r) => r.width)) > 5) bad.add(`the columns are not of one width: ${wide}`);
        if (page.scrollHeight > innerHeight) bad.add("the page of the three columns scrolls by itself");
      } else {
        if (!(clients.bottom <= routing.top && routing.bottom <= machines.top)) bad.add(`the columns do not stand one under another: ${high}`);
        for (const el of eye.all(".board-scroll")) if (el.scrollHeight > el.clientHeight + 1) bad.add(`${el.className} scrolls by itself`);
      }
      return [...bad];
    },
    held: () => [eye.names().length, eye.all('[data-t="machine-glance"]').length, eye.all('[data-t="provider-glance"]').length, eye.all(".sub-usage-bar").length],
  });
});
"""


class FullBoard(Walk):
    """Everything a column may hold, at every width."""

    WINDOWS = (1440, 1280, 1196, 1195, 1100, 1000, 930, ABREAST, ABREAST - 1, 800, 730, 721, 720, 660, 390, 340)
    THEMES, WORLD, HOLDS = ("dark", "llm"), Full, [11, 4, 3, 2]
    SAYS = f"the full board at {len(WINDOWS)} widths in {len(LANGUAGES)} languages and both themes"

    def run(self):
        self.world = self.WORLD()
        self.controller.said.update(self.world.said)
        person = Owner(self.chrome, self.controller)
        self.chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": EYE})
        for language in LANGUAGES:
            person.window(1440, 900)
            person.open(language)
            self.looked(person, language)
        return self.problems

    def looked(self, person, language):
        """The board at every width, the window changed under the open page."""
        person.wait(f"JSON.stringify(eye.held()) === {json.dumps(json.dumps(self.HOLDS, separators=(',', ':')))}")
        for theme in self.THEMES:
            person.theme(theme)
            for width in self.WINDOWS:
                person.window(width, 900)
                person.settle()
                self.expect(f"{language} {theme} {width}", self.board(person, width), [])
                self.shoot(person, "board", language, theme, width)

    @staticmethod
    def board(person, width):
        return person.read(f"eye.board({json.dumps(width >= ABREAST)}, {json.dumps(width <= SHRUNK)})")


class BareBoard(FullBoard):
    """A caravan with nothing in it."""

    THEMES, WORLD, HOLDS = ("dark",), Bare, [0, 0, 0, 0]
    SAYS = f"an empty board at {len(FullBoard.WINDOWS)} widths"


class LateBoard(FullBoard):
    """The first answer comes a second after the page: the window is changed before it, and the board that comes has its place."""

    THEMES = ("dark",)
    SAYS = "a board whose first answer is late, before it and after it"

    def run(self):
        person = Owner(self.chrome, self.controller)
        self.chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": EYE})
        for width in (ABREAST, ABREAST - 1, 1100):
            self.controller.said.update(Full(wait=1).said)
            person.window(1440, 900)
            drawn, person.drawn = person.drawn, "window.eye?.held && document.querySelector('.topology-board')"
            person.open("ru")
            person.window(width, 900)
            self.expect(f"{width}: nothing is on the board yet", person.read("eye.held()"), [0, 0, 0, 0])
            self.expect(f"{width}: the page before the answer", person.read("document.documentElement.scrollWidth - innerWidth"), 0)
            person.drawn = drawn
            person.wait(drawn)
            person.wait(f"eye.held()[0] === {self.HOLDS[0]} && eye.held()[3] === {self.HOLDS[3]}")
            person.settle()
            self.expect(f"{width}: the board of the late answer", self.board(person, width), [])
        return self.problems


if __name__ == "__main__":
    sys.exit(main("the widths of the main board in Chrome", {"full": FullBoard, "bare": BareBoard, "late": LateBoard}, lambda: PageController("board", {}, file="index.html")))
