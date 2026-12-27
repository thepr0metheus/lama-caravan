#!/usr/bin/env python3
"""The step «Place» of a machine's page in a real Chrome (issue #753, the owner's choice of 2026-12-27, «места строками»): what only a browser knows.

What the step says and which presses it has is test_js_place_step.py's, in node. Here the same scenes stand on the page's own stylesheets, in the block of a machine's page, and are
looked at in six windows and six languages: nothing is wider than the step, no word is cut that has no «…» of its own, a press is whole and in its row, the plan is
before the eyes whatever is scrolled, and on a phone the places stand one under another. Nothing is pressed here: a press is the page's own, and node knows it.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_place_step_chrome.py [--shots DIR]
"""
import argparse
import base64
import http.server
import json
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_js_build_focus import BoardPage, Chrome  # noqa: E402
from test_js_place_step import Test  # noqa: E402

#: The page around the block, as machine-head.js draws it: the head of the window, the lanes, and the block that takes what is left of the window.
PAGE = """<body><main class="app-view topology-view active"><section class="topology-board"><div class="topology-column topology-server-column"><div class="topology-lanes nodes-on">
<section class="lane-servers board-col"><div class="board-col-body"><div class="machine-cards"><div id="topologyLlamaServers" class="topology-stack nodes-mode">
<section class="node-card machine-page online"><div class="ui-win ui-win--page"><div class="ui-win-head" style="height:51px;box-sizing:border-box"></div><div class="ui-win-body"><div class="machine-grid"><div class="machine-top">
<section class="machine-map" style="height:300px;box-sizing:border-box"></section><div id="block" style="display:contents"></div></div></div></div></div></section>
</div></div></div></section></div></div></section></main>
<script>
const at = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }; };
const all = (what, from = document) => [...from.querySelectorAll(what)].filter((el) => el.getClientRects().length);
const words = (el) => el.innerText.replace(/\\s+/g, " ").trim();
const inside = (a, b) => a.left >= b.left - .6 && a.right <= b.right + .6 && a.top >= b.top - .6 && a.bottom <= b.bottom + .6;
/** What is wrong with the step as it is drawn, in words; an empty list where nothing is. */
const wrongs = () => {
  const out = [], room = document.querySelector(".place-room"), stage = document.querySelector("[data-build-stage]"), list = room.querySelector("[data-stage-list]"), foot = room.querySelector(".place-plan");
  const say = (what, el) => out.push(`${what}: ${words(el).slice(0, 90) || el.className}`), narrow = stage.clientWidth <= 560;
  for (const el of [document.documentElement, stage, room, list]) if (el.scrollWidth > el.clientWidth + 1) say(`wider than its room by ${el.scrollWidth - el.clientWidth}`, el);
  // A name in a bar, the line of the parts and a cell of their table end with «…».
  for (const el of all(".place-room *")) if (el.scrollWidth > el.clientWidth + 1 && getComputedStyle(el).display !== "inline" && getComputedStyle(el).textOverflow !== "ellipsis" && !el.closest("svg, .place-bar")) say("a word is cut", el);
  for (const cell of all(".place-part > :is(.is-size, .is-where, .is-memory, .is-move)")) if (cell.scrollWidth > cell.clientWidth + 1) say("a cell of a part is cut", cell);
  for (const row of all(".place-row")) {
    for (const press of all(".ui-btn, .place-here", row)) if (!inside(at(press), at(row))) say("a press is out of its row", row);
    const [name, says, memory] = [".place-name", ".place-says", ".place-memory"].map((what) => at(row.querySelector(what)));
    if (narrow ? !(name.bottom <= says.top + .6 && says.bottom <= memory.top + .6) : says.left < name.right - .6) say("the row is laid another way", row);
  }
  const rows = all(".place-row").map(at);
  if (rows.some((row, i) => i && row.top < rows[i - 1].bottom - .6)) say("a row lies on another", list);
  if (foot) {
    // A place is chosen by its press there, so its row is before the eyes when the plan comes.
    for (const el of [room, list]) el.scrollTop = 0;
    room.querySelector(".is-planned")?.scrollIntoView({ block: "nearest" });
    const from = at(foot), seen = at(stage), low = Math.min(seen.bottom, innerHeight);
    if (from.bottom > low + .6 || from.top < seen.top - .6) say(`the plan is out of sight, ${Math.round(from.top)}–${Math.round(from.bottom)} of ${Math.round(seen.top)}–${Math.round(low)}`, foot);
  }
  return out;
};
const show = (html, theme) => { document.documentElement.dataset.theme = theme; document.getElementById("block").innerHTML = html; };
window.ready = true;
</script>"""


class Eyes:
    """The scenes on the page, in the windows of a desk, a small one and a phone."""

    #: Each window, whether a finger is on it, and whether a place is three lines there.
    WINDOWS = ((1440, 900, False), (1280, 900, False), (930, 900, False), (660, 900, False), (390, 844, True), (340, 740, True))
    THEMES = ("dark", "llm")

    def __init__(self, out, shots):
        # a page whose step is folded has nothing to look at here
        self.scenes = {lang: {name: html for name, html in scenes.items() if "place-room" in html} for lang, scenes in {"ru": out["drawn"], **out["tongues"]}.items()}
        self.shots = shots
        self.failures = []

    def look(self, chrome):
        for width, height, phone in self.WINDOWS:
            chrome.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": phone})
            for lang, scenes in self.scenes.items():
                for name, html in scenes.items():
                    said = chrome.eval(f"(show({json.dumps(html)}, 'dark'), wrongs())")
                    self.failures += [f"{width} {lang} {name}: {one}" for one in said]

    def shoot(self, chrome, names, windows, lang="ru", theme="dark"):
        """The block of each scene, as wide as the window. On a phone the page scrolls under the plan: its window is taken as tall as the page, so nothing hides a row."""
        for width, height, phone in windows:
            chrome.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 2400 if phone else height, "deviceScaleFactor": 1, "mobile": phone})
            for name in names:
                chrome.eval(f"show({json.dumps(self.scenes[lang][name])}, {json.dumps(theme)})")
                where = chrome.eval("(() => { const r = at(document.querySelector('.machine-build')); return { x: 0, y: r.top + scrollY, width: innerWidth, height: r.bottom - r.top, scale: 1 }; })()")
                picture = chrome.call("Page.captureScreenshot", {"format": "png", "clip": where, "captureBeyondViewport": True})["data"]
                (self.shots / f"{lang}-{theme}-{width}-{name.replace(' ', '-')}.png").write_bytes(base64.b64decode(picture))


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("--shots", type=Path)
    shots = asked.parse_args().shots
    binary, began = Chrome.find(), time.monotonic()
    if not binary:
        print("SKIPPED: Chrome not found")
        return 0
    out = Test.drawn(icons=True)
    if out is None:
        print("SKIPPED: no node")
        return 0
    eyes = Eyes(out, shots)
    with tempfile.TemporaryDirectory() as folder, http.server.ThreadingHTTPServer(("127.0.0.1", 0), BoardPage) as server:
        server.daemon_threads, server.harness = True, Path(folder, "page.html")
        server.harness.write_text('<!doctype html><html data-theme="dark" data-board-view="machine"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">' + BoardPage.links() + PAGE, encoding="utf-8")
        threading.Thread(target=server.serve_forever, daemon=True).start()
        chrome = Chrome(binary)
        try:
            chrome.open(BoardPage.machine_url(server))
            while not chrome.eval("!!window.ready && document.readyState === 'complete'"):
                time.sleep(.05)
            if shots:
                shots.mkdir(parents=True, exist_ok=True)
                eyes.shoot(chrome, list(eyes.scenes["ru"]), (Eyes.WINDOWS[1], Eyes.WINDOWS[4]))
                eyes.shoot(chrome, ("s1", "s7", "s1 GPU 0", "n3"), (Eyes.WINDOWS[0], *Eyes.WINDOWS[2:4], Eyes.WINDOWS[5]))
                eyes.shoot(chrome, ("s1", "s7", "s1 GPU 0", "n3"), (Eyes.WINDOWS[1], Eyes.WINDOWS[4]), theme="llm")
                eyes.shoot(chrome, ("s1", "s7", "s1 GPU 0", "n3"), (Eyes.WINDOWS[1], Eyes.WINDOWS[4]), lang="de")
            eyes.look(chrome)
        finally:
            chrome.close()
            server.shutdown()
    for one in eyes.failures[:200]:
        print(f"✗ {one}")
    scenes = sum(map(len, eyes.scenes.values())) * len(Eyes.WINDOWS)
    print(f"test_js_place_step_chrome: {'FAILED, ' + str(len(eyes.failures)) if eyes.failures else 'OK'} — {scenes} drawings, {time.monotonic() - began:.0f} s")
    return 1 if eyes.failures else 0


if __name__ == "__main__":
    sys.exit(main())
