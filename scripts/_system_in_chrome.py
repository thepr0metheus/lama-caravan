"""The page /system in a real headless Chrome over its made-up caravan (issue #768): what the tests that look at it and press it stand on.

The page and the caravan's answers are served by node (_js_system_serve.mjs), so a browser sees the caravan the pins of the rows check by values, and what a
press changes is read back from it. The clock of the page is the caravan's: «two minutes ago» is the same words on every day.
"""
import json
import subprocess
import urllib.request
from pathlib import Path

from _node import find_node, node_args
from _page_in_chrome import PageInChrome

HERE = Path(__file__).resolve().parent


class SystemServer:
    """node with the page and its caravan; `page` and `url` are what PageInChrome opens."""

    page = "system"

    def __init__(self):
        self.process = subprocess.Popen(node_args(find_node(), HERE / "_js_system_serve.mjs"), stdout=subprocess.PIPE, text=True)
        self.url = self.process.stdout.readline().strip()

    @property
    def asked(self):
        """What the page asked the caravan to change since it was opened: [door, body]."""
        with urllib.request.urlopen(self.url.replace("/system", "/asked")) as said:
            return json.load(said)

    def then(self, case):
        """What happens to the caravan of the open page: the state `case` of CASES comes over what it is."""
        with urllib.request.urlopen(self.url.replace("/system", f"/then?case={case}")):
            pass

    def shutdown(self):
        self.process.terminate()
        self.process.wait(5)


class SystemInChrome(PageInChrome):
    """The page of a SystemServer in the open Chrome, by the clock of its caravan."""

    #: The caravan's now (_js_system.mjs NOW): 25.12.2026, 08:00 UTC.
    NOW = 1798185600

    def __init__(self, chrome, server):
        super().__init__(chrome, server, "['ready', 'error'].includes(document.body.dataset.tState)")
        chrome.call("Emulation.setTimezoneOverride", {"timezoneId": "UTC"})
        chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": f"{{ const real = Date.now, from = real(); Date.now = () => {self.NOW}000 + real() - from; }}"})

    def visit(self, language="ru", case="", theme="dark", rows=(), hash_=""):
        """The page anew: a caravan in the state `case`, these rows opened; `hash_` — the row its address names."""
        self.open(language, f"&case={case}" if case else "", hash_)
        self.chrome.eval(f"document.documentElement.dataset.theme = '{theme}'")
        for row in rows:
            self.press("system-row-toggle", row)

    @staticmethod
    def at(hook, name=None):
        return f'[data-t="{hook}"]' + (f'[data-t-id="{name}"]' if name is not None else "")

    def press(self, hook, name=None):
        """A press by the page's own click, and its answers awaited."""
        self.chrome.eval(f"document.querySelector({json.dumps(self.at(hook, name))}).click()")
        self.settle()

    def settle(self):
        """Until what a press asked for is drawn: the answers come from this machine, two frames after the last."""
        self.chrome.eval("new Promise((done) => setTimeout(() => requestAnimationFrame(() => requestAnimationFrame(() => done(1))), 60))")
