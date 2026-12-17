#!/usr/bin/env python3
"""The machine page's three edge panels open beside their tabs and stay put while the pointer walks into them (#702).

#696 hung every panel under the map «Где что лежит» and moved it with every scroll of the page. The owner on 2026-12-16: the panel
opened low, ran from the mouse, and a row could not be hit at the first try; «Хочу, чтобы работало по старому». As up to v2.1.256
(`4725a4213`), a panel hangs at the top of its drawer, beside the tabs: the pointer goes from the tab straight into its panel,
never leaves the tab on its way, and the hover keeps the panel open.

Pinned, in a real Chrome over the real modules and stylesheets (the page of scripts/test_js_machine_rack.py), at 1440, 1024 and
390 px, in Russian, for «Модели», «Диск» and «Сборки»:
  * hovered, a tab opens its panel at the drawer's top, its right edge at the tab, its height beside the tab's own label;
  * the pointer walks in 20 steps from the tab to a row of the panel: the panel stays open and its box does not change;
  * the page scrolls under the open panel: the box does not change, and the row aimed at is under the pointer;
  * a press on the tab pins the panel in the same place, and its close button closes it.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found». CI's images have none
(scripts/check_ci_coverage.py EXEMPT).

Run: python3 scripts/test_js_machine_edge_drawers.py
"""
import http.server
import sys
import tempfile
import threading
import time
from pathlib import Path

from test_js_build_focus import Chrome, Quiet, ROOT
from test_js_machine_rack import PAGE

#: A row of each panel's list: what a person goes to the panel for. The page here has no group of assemblies: «Сборки» shows its note.
ROWS = {"models": "[data-machine-model]", "disk": ".mdisk-row", "builds": "[data-od-list-press], [data-t=on-demand-list-note]"}
MODELS = ("setState({models:Array.from({length:30},(_,i)=>({name:'Model-'+i+'.gguf',path:'Model-'+i+'/Q4/m.gguf',sizeGb:8,"
          "files:['Model-'+i+'/Q4/m.gguf']})),artifacts:[]});")


class EdgeDrawerTest:
    def __init__(self, chrome, width):
        self.c, self.width = chrome, width
        self.problems = []

    def expect(self, what, ok):
        if not ok:
            self.problems.append(f"{self.width} px: {what}")

    def box(self, selector):
        return self.c.eval(f"""(() => {{ const r = document.querySelector('{selector}')?.getBoundingClientRect();
          return r ? [r.left, r.top, r.right, r.bottom].map(Math.round) : null; }})()""")

    def move(self, x, y):
        self.c.call("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": x, "y": y})

    def run(self, tab):
        c = self.c
        c.call("Emulation.setDeviceMetricsOverride", dict(width=self.width, height=900, deviceScaleFactor=1, mobile=False))
        for _ in range(100):
            if c.eval("!!window.problem || !!window.draw"):
                break
            time.sleep(.1)
        assert c.eval("!!window.draw"), c.eval("window.problem")
        said = c.eval("setLang('ru').then(draw).then(() => document.querySelector('#machine-edge-models .edge-label').textContent)")
        self.expect(f"the page speaks Russian: the first tab says «Модели», not {said!r}", said == "Модели")
        name = f"#machine-edge-{tab}"
        label, drawer = self.box(f"{name} .edge-label"), self.box(".machine-drawer")
        start = ((label[0] + label[2]) / 2, (label[1] + label[3]) / 2)
        self.move(*start)
        time.sleep(.3)
        panel = self.box(f"{name}-panel")
        self.expect(f"{tab}: hover opens the panel", c.eval(f"document.querySelector('{name}').dataset.open") == "hover")
        self.expect(f"{tab}: the panel opens at the drawer's top {drawer[1]}, not at {panel[1]}", panel[1] == drawer[1])
        self.expect(f"{tab}: the panel stands against its tab ({panel[2]} → {label[0]})", abs(panel[2] - label[0]) <= 1)
        self.expect(f"{tab}: the panel {panel[1]}–{panel[3]} stands beside its tab {label[1]}–{label[3]}",
                    panel[1] <= label[1] and panel[3] >= min(label[3], 900 - 16))
        row = c.eval(f"""(() => {{ const el = [...document.querySelectorAll('{name}-panel :is({ROWS[tab]})')]
          .find(el => {{ const r = el.getBoundingClientRect(); return r.height && r.bottom < innerHeight; }});
          if (!el) return null; el.dataset.aimed = '1'; const r = el.getBoundingClientRect();
          return [r.left + Math.min(r.width / 2, 60), r.top + r.height / 2]; }})()""")
        self.expect(f"{tab}: the panel shows a row of its list", row is not None)
        if row is None:
            return self.problems
        closed, moved = [], []
        for step in range(1, 21):
            self.move(start[0] + (row[0] - start[0]) * step / 20, start[1] + (row[1] - start[1]) * step / 20)
            if not c.eval(f"document.querySelector('{name}').dataset.open"):
                closed.append(step)
            if self.box(f"{name}-panel") != panel:
                moved.append(step)
        self.expect(f"{tab}: the panel stays open on the way to the row (closed at steps {closed} of 20)", not closed)
        self.expect(f"{tab}: the panel stays where it opened on the way to the row (moved at steps {moved} of 20)", not moved)
        c.eval("""for (const el of [document.scrollingElement, ...document.querySelectorAll('.ui-win-body')]) el.scrollTop += 120;
          dispatchEvent(new Event('scroll'))""")
        time.sleep(.1)
        self.expect(f"{tab}: a scroll of the page leaves the open panel where it opened", self.box(f"{name}-panel") == panel)
        self.expect(f"{tab}: the row aimed at is under the pointer",
                    c.eval(f"!!document.elementFromPoint({row[0]}, {row[1]})?.closest('[data-aimed]')"))
        c.click(f"{name} .edge-label")
        self.expect(f"{tab}: a press on the tab pins its panel", c.eval(f"document.querySelector('{name}').dataset.open") == "pinned")
        self.expect(f"{tab}: the pinned panel stays where it opened", self.box(f"{name}-panel") == panel)
        c.click(f"{name}-panel [data-drawer-close]")
        self.expect(f"{tab}: the close button closes the panel", not c.eval(f"document.querySelector('{name}').dataset.open"))
        return self.problems


class Runner:
    def run(self):
        binary = Chrome.find()
        if not binary:
            print("SKIPPED: Chrome not found")
            return 0
        links = [line.replace('href="/css/', 'href="/static/css/') for line in
                 (ROOT / "static/index.html").read_text().splitlines() if 'href="/css/' in line]
        problems = []
        http.server.ThreadingHTTPServer.request_queue_size = 512
        with tempfile.TemporaryDirectory() as directory, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Quiet) as server:
            server.harness = Path(directory, "page.html")
            server.harness.write_text('<!doctype html><html data-board-view="machine">' + "".join(links)
                                      + PAGE.replace("setState({models:[],artifacts:[]});", MODELS))
            server.daemon_threads = True
            threading.Thread(target=server.serve_forever, daemon=True).start()
            chrome = Chrome(binary)
            try:
                for width in (1440, 1024, 390):
                    for tab in ROWS:
                        chrome.open(f"http://127.0.0.1:{server.server_port}/__harness__.html")
                        problems += EdgeDrawerTest(chrome, width).run(tab)
                        chrome.call("Page.close")
            except RuntimeError as error:
                problems.append(str(error))
            finally:
                chrome.close()
                server.shutdown()
        if problems:
            print("machine edge drawers FAILED:\n  - " + "\n  - ".join(problems))
            return 1
        print("machine edge drawers OK: at 1440, 1024 and 390 px each of the three panels opens beside its tab at the drawer's top, "
              "stays open and in place while the pointer walks to a row and while the page scrolls")
        return 0


if __name__ == "__main__":
    sys.exit(Runner().run())
