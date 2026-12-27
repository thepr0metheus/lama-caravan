#!/usr/bin/env python3
"""The models nobody has identified yet on /benchmarks, in a real Chrome (#783): their line under an outside site's name, at four widths in six
languages; their names by the mouse and by the keys; the page that reads itself at the time the caravan named, and the tab nobody looks at.

Run it by hand after changes to nomination-unidentified.js, the page's timer or its words. What is said and when, value by value: test_js_nomination_unidentified.py.
"""
import time

from _page_in_chrome import LANGUAGES, PageController
from test_js_build_focus import Chrome
from test_js_nominations_chrome import Fleet, Person


class Waiting(Person):
    """A fleet with one more category, whose site has no number for anybody: three of its models are not identified yet."""

    LINE = "[data-t=nom-unidentified]"
    NAMES = f"{LINE} [data-do=whichModels]"
    LEAD = "[data-t-id=logic] .nm-head > span:nth-child(2)"
    PATH = "/api/nominations"
    # In how many seconds the caravan asks again: a page opens sooner, on a busy machine too.
    SOON = 5

    def __init__(self, chrome, server):
        super().__init__(chrome, server)
        self.fleet = Fleet()
        data = self.fleet.data
        data["nominations"]["logic"] = dict(id="logic", order=2, source="livebench_reasoning")
        data["scores"]["logic"] = dict(total=0, need=0, scored=[], fresh=0, scores=[], pairs=[])
        data["sources"]["livebench_reasoning"] = self.site = dict(source="livebench", at=1798200000, error=None, loading=False, numbers={}, order=[])
        for one, name in (("p0", "Otter-7B"), ("p2", "Heron-9B-with-a-name-of-its-very-own-that-goes-on-and-on"), ("p4", "Crane-1B")):
            data["participants"][one]["name"] = name
        server.said.update(self.fleet.said)

    def says(self, word, again=None):
        self.site["loading"] = word == "reading"
        self.fleet.data["unidentified"] = dict(participants={} if word is None else dict.fromkeys(("p0", "p2", "p4"), word), again=again)

    def text(self, selector):
        return self.chrome.eval(f"document.querySelector('{selector}')?.innerText ?? ''")

    def reads(self):
        return sum(path == self.PATH for _, _, path in self.controller.asked)

    def look(self):
        """Nothing sticks out and nothing is said in a key's name, whichever of its states the line is in."""
        for language in LANGUAGES:
            for word in ("no_answer", "reading", "no_page"):
                self.says(word, time.time() + 480 if word == "no_answer" else None)
                self.window(1440)
                self.open(language)
                self.click("[data-do=open][data-value=logic]")
                self.click(self.NAMES)
                for width in (340, 660, 930, 1440):
                    self.window(width)
                    self.fit()
                    assert "Heron-9B" in self.text(self.LINE), (language, word, width)
                assert ("3" in self.text(self.LINE)) == (word != "reading"), self.text(self.LINE)
            print("the line of the models nobody knows yet", language, "OK")

    def names(self):
        """A person opens the names by the mouse and puts them away by a key: the button keeps its place and the keys."""
        self.says("no_answer", time.time() + 480)
        self.window(1440)
        self.open("ru")
        assert self.text(self.LEAD) == "оценки ещё читаются", self.text(self.LEAD)
        self.click("[data-do=open][data-value=logic]")
        assert self.text(self.LINE).startswith("Ещё не узнали 3 модели: Hugging Face не ответил. Спросим снова в "), self.text(self.LINE)
        place = f"document.querySelector('{self.NAMES}').getBoundingClientRect().top"
        before = self.chrome.eval(place)
        self.click(self.NAMES)
        self.wait(f"document.querySelector('{self.LINE}').innerText.includes('Crane-1B')")
        assert self.chrome.eval(place) == before, "the button moved from under the mouse"
        assert self.chrome.eval("document.activeElement.dataset.do") == "whichModels"
        self.chrome.key(" ", 32)
        self.wait(f"!document.querySelector('{self.LINE}').innerText.includes('Crane-1B')")
        assert self.chrome.eval("document.activeElement.dataset.do") == "whichModels"
        print("the names by the mouse and by the keys OK")

    def itself(self):
        """The page asks once at the time the caravan named, with nobody's hand on it, and a hidden tab asks nothing until it is looked at."""
        self.says("no_answer", time.time() + self.SOON)
        self.open("ru")
        first = self.reads()
        assert self.text(self.LEAD) == "оценки ещё читаются"
        self.says(None)
        self.site.update(numbers={"p0": 81.6}, order=["p0"])
        self.wait(f"document.querySelector('{self.LEAD}').innerText.includes('82')")
        time.sleep(3)
        assert self.reads() == first + 1, "one reading at the time named, and none after the models are known"
        self.site.update(numbers={}, order=[])
        again = time.time() + self.SOON
        self.says("no_answer", again)
        self.open("ru")
        self.tab("minimized", "hidden")
        away = self.reads()
        time.sleep(max(0, again + 2 - time.time()))
        assert self.reads() == away, "a tab nobody looks at asked"
        self.tab("normal", "visible")
        for _ in range(100):
            if self.reads() > away:
                break
            time.sleep(.02)
        assert self.reads() == away + 1, "it is looked at again and reads at once"
        print("one reading at the time named, none while the tab is hidden OK")

    def tab(self, state, seen):
        """The window put away or brought back, as a person does it: the browser says which it is."""
        window = self.chrome.call("Browser.getWindowForTarget")["windowId"]
        self.chrome.call("Browser.setWindowBounds", {"windowId": window, "bounds": {"windowState": state}})
        self.wait(f"document.visibilityState === '{seen}'")


if __name__ == "__main__":
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        raise SystemExit(0)
    server = PageController("benchmarks", {})
    chrome = Chrome(binary)
    try:
        page = Waiting(chrome, server)
        for walk in (page.names, page.itself, page.look):
            walk()
    finally:
        chrome.close()
        server.leave()
