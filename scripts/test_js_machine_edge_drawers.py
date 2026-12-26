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
  * a press on the tab pins the panel in the same place, and its close button closes it;
  * a press as quick as a hand's pins it too (#750). The panel slides out from under the tab for 150 ms, and it lay over the tab's left half
    meanwhile: the press met the panel, which did nothing, or began on the tab and ended on the panel, which closed it. So every part of the tab is
    pressed at several moments of the slide, held still there, and let go a few pixels off it; a finger pins and closes; text selected in a pinned
    panel and let go over its tab leaves it open; a press on the shade beside it closes it;
  * every language is met at the end of its row, even where the list opens over the first tab at 1440 px (#772).

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found». CI's images have none
(scripts/check_ci_coverage.py EXEMPT).

Run: python3 scripts/test_js_machine_edge_drawers.py
"""
import http.server
import json
import sys
import tempfile
import threading
import time
from pathlib import Path

from test_js_build_focus import BoardPage, Chrome, ROOT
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

    #: Where on the tab a press lands, as a share of its width, and how much of the slide has passed by then, in ms. At 390 px the page itself scrolls,
    #: and the browser's own scrollbar over the right end of the tab takes the presses there.
    SHARES, NARROW, MOMENTS = (.04, .3, .5, .9), (.04, .3, .5), (0, 40, 149)

    def mouse(self, kind, x, y, held=0):
        self.c.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "left", "buttons": held, "clickCount": 1})

    def state(self, tab):
        return self.c.eval(f"document.querySelector('#machine-edge-{tab}').dataset.open || ''")

    def come(self, away):
        """A hand that has touched nothing here yet: no keyboard on a tab (its panel would not slide), the pointer on the page and not on the shade of a
        panel closed a moment ago, which is the tab's own."""
        self.c.eval("document.activeElement?.blur()")
        self.move(away[0] + 9, away[1])
        self.c.eval("document.getAnimations().forEach((one) => one instanceof CSSTransition && one.finish())")

    def presses(self, tab):
        """The ways of a hand to the tab of a closed panel; every one ends with the pointer gone from it, where a panel only looked at would close."""
        c, name, away = self.c, f"#machine-edge-{tab}", (self.width / 2, 60)
        left, top, right, bottom = self.box(f"{name} .edge-label")
        y, missed, still = (top + bottom) / 2, [], []
        for moment in self.MOMENTS:
            for share in self.NARROW if self.width == 390 else self.SHARES:
                x = left + (right - left) * share
                self.come(away)
                self.move(x, y)
                still.append(c.eval(f"""(() => {{ const slides = document.querySelector('{name}-panel').getAnimations();
                  for (const slide of slides) {{ slide.pause(); slide.currentTime = {moment}; }}
                  return slides.length && document.querySelector('{name}-panel').getBoundingClientRect().right; }})()"""))
                self.mouse("mousePressed", x, y, 1)
                self.mouse("mouseReleased", x, y)
                self.move(*away)
                if self.state(tab) != "pinned":
                    missed.append(f"{share:.0%} of its width at {moment} ms: {self.state(tab) or 'closed'}")
                c.key("Escape", 27)
        self.expect(f"{tab}: the panel is held on its way, over the tab at first ({still}, the tab from {left})", all(still) and still[0] > left + 9 > still[-1])
        self.expect(f"{tab}: a quick press on any part of the tab pins its panel ({'; '.join(missed)})", not missed)
        self.come(away)
        self.move(left + 3, y)
        self.mouse("mousePressed", left + 3, y, 1)
        self.c.call("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": left - 4, "y": y, "button": "left", "buttons": 1})
        self.mouse("mouseReleased", left - 4, y)
        self.move(*away)
        self.expect(f"{tab}: a press begun on the tab and let go beside it pins the panel, not {self.state(tab) or 'closed'!r}", self.state(tab) == "pinned")
        head = self.box(f"{name}-panel .machine-panel-head")
        self.mouse("mousePressed", head[0] + 4, head[1] + 8, 1)
        self.c.call("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": left + 12, "y": y, "button": "left", "buttons": 1})
        self.mouse("mouseReleased", left + 12, y)
        self.expect(f"{tab}: text selected in the pinned panel and let go over the tab leaves it open", self.state(tab) == "pinned")
        shade = (4, 890)
        self.expect(f"{tab}: the shade lies beside the pinned panel", c.eval(f"document.elementFromPoint({shade[0]}, {shade[1]})?.id") == name[1:])
        self.mouse("mousePressed", *shade, 1)
        self.mouse("mouseReleased", *shade)
        self.expect(f"{tab}: a press on the shade closes the panel", not self.state(tab))
        self.move(*away)
        c.call("Emulation.setTouchEmulationEnabled", {"enabled": True})
        for want in ("pinned", ""):
            c.call("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": left + 6, "y": y}]})
            c.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
            time.sleep(.4)
            self.expect(f"{tab}: a finger on the tab {'pins' if want else 'closes'} the panel, not {self.state(tab)!r}", self.state(tab) == want)
        c.call("Emulation.setTouchEmulationEnabled", {"enabled": False})

    def come_up(self):
        self.c.call("Emulation.setDeviceMetricsOverride", dict(width=self.width, height=900, deviceScaleFactor=1, mobile=False))
        for _ in range(100):
            if self.c.eval("!!window.problem || !!window.draw"):
                break
            time.sleep(.1)
        assert self.c.eval("!!window.draw"), self.c.eval("window.problem")

    def languages(self):
        """Use the board itself: its monitor tab is a sibling of the bar, outside the machine's stacking context."""
        c, page = self.c, (ROOT / "static/index.html").read_text(encoding="utf-8")
        self.come_up()
        board = page[page.index('<header class="topbar"'):page.rindex("</aside>") + len("</aside>")].replace('src="/favicon.svg', 'src="/static/favicon.svg')
        expected = c.eval(f"""Promise.all([import('/static/js/i18n.js'), import('/static/js/i18n-data.js')]).then(([i18n, {{ LANGS }}]) => {{
          document.documentElement.dataset.boardView = "main";
          document.body.innerHTML = {json.dumps(board)};
          i18n.applyLanguage(); i18n.setupLangSelect();
          document.getElementById("langTrigger").scrollIntoView({{inline: "end", block: "nearest"}});
          return LANGS.map(item => item.code); }})""")
        c.click("#langTrigger")
        menu, tab = self.box("#langMenu"), self.box(".monitor-drawer .edge-label")
        # In narrower windows the list can end just short of the tab.
        if self.width == 1440:
            self.expect(f"the list of languages {menu} overlaps the first tab {tab}",
                        menu and tab and menu[2] > tab[0] + 2 and menu[3] > tab[1] + 2 and menu[0] < tab[2] and menu[1] < tab[3])
        met = c.eval("""[...document.querySelectorAll('#langMenu .lang-option')].map((row) => { const r = row.getBoundingClientRect();
          return document.elementFromPoint(r.right - 1, (r.top + r.bottom) / 2)?.closest('.lang-option')?.dataset.lang; })""")
        self.expect(f"every language is met at the end of its row: expected {expected}, got {met}", expected and met == expected)
        return self.problems

    def run(self, tab):
        c = self.c
        self.come_up()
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
        self.presses(tab)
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
        with tempfile.TemporaryDirectory() as directory, http.server.ThreadingHTTPServer(("127.0.0.1", 0), BoardPage) as server:
            server.harness = Path(directory, "page.html")
            server.harness.write_text('<!doctype html><html>' + "".join(links)
                                      + PAGE.replace("setState({models:[],artifacts:[]});", MODELS))
            server.daemon_threads = True
            threading.Thread(target=server.serve_forever, daemon=True).start()
            chrome = Chrome(binary)
            try:
                for width in (1440, 1024, 390):
                    for tab in ROWS:
                        chrome.open(BoardPage.machine_url(server))
                        problems += EdgeDrawerTest(chrome, width).run(tab)
                        chrome.call("Page.close")
                    chrome.open(BoardPage.machine_url(server))
                    problems += EdgeDrawerTest(chrome, width).languages()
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
              "stays open and in place while the pointer walks to a row and while the page scrolls, and a press on any part of the tab pins it; the languages lie over the tabs")
        return 0


if __name__ == "__main__":
    sys.exit(Runner().run())
