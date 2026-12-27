#!/usr/bin/env python3
"""The emoji before the names of /benchmarks in Chrome (#792): the choice a press on one opens, where it stands, and what the mouse, the keys and a finger do with it.

`--only hand` goes through it, `--only eye` looks at it at six widths in six languages and both themes. They may run at once. `--shots DIR` keeps the pictures of the eye.

Run: python3 scripts/test_js_nomination_emoji_chrome.py 3</dev/null 4</dev/null
"""
import argparse
import re
from pathlib import Path

from _page_in_chrome import LANGUAGES, STATIC, PageController
from _winners import Winners
from test_js_build_focus import Chrome
from test_js_nomination_parts_chrome import Reader


class Shelf(Winners):
    """The caravan with the town in it: it takes an emoji and refuses one as the controller does (`Emojis`), by a list of what is an emoji here: the ready ones, two more, and none."""
    KNOWN = re.search(r"READY = \[(.*?)\]", (STATIC / "js/nomination-emoji.js").read_text(encoding="utf-8"), re.S)[1].replace('"', "").replace(",", "").split() + ["🪡", "👨‍👩‍👧", ""]

    def __init__(self):
        super().__init__()
        self.me = dict(enabled=True, authenticated=True, user="Tester", role="admin")
        self.saved, self.revision = [], 0
        self.said = {"/api/auth/me": self.me, "/api/engine-catalog": {"engines": [{"id": "river", "name": "River"}]}, "/api/nominations": lambda _: self.page() | dict(revision=self.revision), "POST /api/nominations/save": self.save}

    def save(self, body):
        self.saved.append((body["id"], body["emoji"]))
        whose = next((id_ for id_, one in self.nominations.items() if body["emoji"] and one["emoji"] == body["emoji"] and id_ != body["id"]), None)
        if body["revision"] != self.revision:
            return 409, dict(error="Read the current revision first", key="nominationStale", params={})
        if body["emoji"] not in self.KNOWN:
            return 400, dict(error="Send one emoji, without words", key="nominationEmoji", params={})
        if whose:
            return 400, dict(error="taken", key="nominationEmojiTaken", params=dict(nomination=whose))
        self.nominations[body["id"]]["emoji"] = body["emoji"]
        self.revision += 1
        return 200, dict(ok=True, revision=self.revision, change=dict(categories=[body["id"]]))


class Chooser(Reader):
    CHOICE = ".nm-emoji-choice"
    LOOKED = "document.dispatchEvent(new Event('visibilitychange'))"

    @staticmethod
    def emoji(id_):
        return f"[data-do=emoji][data-value={id_}]"

    def ready(self, emoji):
        return f'{self.CHOICE} [data-emoji="{emoji}"]'

    def shown(self):
        """The category whose choice is open, "" where none is."""
        return self.chrome.eval(f"document.querySelector('{self.CHOICE}')?.dataset.tId??''")

    def face(self, id_):
        return self.chrome.eval(f"document.querySelector('{self.emoji(id_)}').textContent")

    def said_(self):
        return self.chrome.eval(f"document.querySelector('{self.CHOICE} [role=alert]')?.textContent??''")

    def keyboard(self):
        return self.chrome.eval("(e=>e.dataset.emoji??[e.dataset.do??e.tagName,e.dataset.value??''].join(' ').trim())(document.activeElement)")

    def stands(self, id_):
        """How the choice stands to its button: from how far under it (over it), and whether it is whole on the screen."""
        return self.chrome.eval(f"(()=>{{const b=document.querySelector('{self.emoji(id_)}').getBoundingClientRect(),c=document.querySelector('{self.CHOICE}').getBoundingClientRect(),up=c.top<b.top;"
                                "return [up?'over':'under',Math.round(up?b.top-c.bottom:c.top-b.bottom),c.left>=0&&c.right<=innerWidth&&c.top>=0&&c.bottom<=innerHeight]})()")

    def turned(self, id_):
        """The way the arrow of the row looks."""
        return self.chrome.eval(f"getComputedStyle(document.querySelector('[data-t-id={id_}] .nm-head .nm-arrow')).transform")

    def type(self, text):
        self.press(f"{self.CHOICE} input")
        self.chrome.call("Input.insertText", {"text": text})

    def rest(self):
        """What was asked is answered and drawn."""
        self.chrome.eval("new Promise(done=>setTimeout(done,120))")

    def tap(self, selector):
        x, y = self.chrome.eval(f"(()=>{{const r=document.querySelector('{selector}').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]}})()")
        self.chrome.call("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
        self.chrome.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
        self.rest()

    # ---- the hand
    def hand(self):
        for walk in (self.opens, self.chooses, self.types, self.by_keys, self.stays, self.at_the_edges, self.by_a_finger, self.looks_only):
            self.shelf.__init__()
            self.controller.said.update(self.shelf.said)
            self.window(1280, 900)
            self.open("ru")
            walk()

    def opens(self):
        still = self.turned("code")
        self.press(self.emoji("code"))
        self.expect("a press on the emoji", [self.shown(), self.now()[0], self.stands("code"), self.keyboard()], ["code", "", ["under", 6, True], "💻"])
        self.expect("the arrow of the row does not turn", self.turned("code"), still)
        self.expect("its words", self.chrome.eval(f"document.querySelector('{self.CHOICE} > b').textContent"), "Код: эмодзи")
        self.press(self.emoji("code"))
        self.expect("a second press", [self.shown(), self.keyboard()], ["", "emoji code"])
        self.press(self.emoji("code"))
        self.press(self.emoji("all"))
        self.expect("a press on another one", self.shown(), "all")
        self.press("[data-t-id=logic] > .nm-head", .8)
        self.expect("a press on a row shuts the choice and opens the row", [self.shown(), self.now()[0]], ["", "logic"])
        self.press(self.emoji("logic"))
        self.expect("in an open row the arrow stays turned", [self.shown(), self.now()[0], self.turned("logic") != still], ["logic", "logic", True])
        print("the choice opens and shuts OK")

    def chooses(self):
        self.press(self.emoji("logic"))
        self.press(self.ready("💻"))
        self.expect("a pale one", [self.shown(), self.said_(), self.shelf.saved], ["logic", "Занят: Код", []])
        self.press(self.ready("🚀"))
        self.wait(f"document.querySelector('{self.emoji('logic')}').textContent==='🚀'")
        self.rest()
        self.expect("a free one", [self.shown(), self.shelf.saved, self.keyboard()], ["", [("logic", "🚀")], "emoji logic"])
        self.open("ru")
        self.press(self.emoji("code"))
        said = self.chrome.eval(f"(e=>[e.title,e.getAttribute('aria-disabled'),getComputedStyle(e.firstChild).opacity])(document.querySelector('{self.ready('🚀')}'))")
        self.expect("it stays after a reload, and is pale for another", [self.face("logic"), said], ["🚀", ["Занят: Логика", "true", "0.28"]])
        self.press(f"{self.CHOICE} .nm-emoji-own button")
        self.wait(f"document.querySelector('{self.emoji('code')} .nm-emoji-none')")
        self.press(self.emoji("code"))
        self.expect("none is left: nothing to remove, and nothing is pressed",
                    self.chrome.eval(f"[document.querySelector('{self.CHOICE} .nm-emoji-own button').disabled,document.querySelectorAll('{self.CHOICE} [aria-pressed=true]').length]"), [True, 0])
        print("a ready one, a pale one and none OK")

    def types(self):
        self.press(self.emoji("code"))
        for words in ("ракета", "🚀🔥"):
            self.type(words)
            self.enter()
            self.rest()
            self.expect(f"{words}: is refused", [self.shown(), self.said_(), self.face("code")], ["code", "Введите одно эмодзи, без слов.", "💻"])
            self.chrome.eval(f"document.querySelector('{self.CHOICE} input').value=''")
        self.expect("the words of a refusal are in the choice, and it is on the screen", self.stands("code"), ["under", 6, True])
        self.type("🪡")
        self.press("[data-t=nom-summary]", .99)
        self.rest()
        self.expect("a press beside the field saves what was typed", [self.shown(), self.face("code"), self.shelf.saved[-1]], ["", "🪡", ("code", "🪡")])
        self.press(self.emoji("code"))
        self.type("👨‍👩‍👧")
        self.press(self.ready("🔥"))
        self.rest()
        self.expect("a press on a ready one leaves what was typed", [self.shown(), self.face("code"), self.shelf.saved[-1]], ["", "🔥", ("code", "🔥")])
        print("one's own OK")

    def by_keys(self):
        self.chrome.eval(f"document.querySelector('{self.open_('count')}').focus()")
        self.chrome.key("Tab", 9)
        self.chrome.key("Tab", 9)
        self.expect("Tab goes from the tasks of a row to the emoji of the next", self.keyboard(), "emoji logic")
        self.enter()
        self.expect("Enter opens the choice", [self.shown(), self.keyboard()], ["logic", "🧩"])
        for key, code in (("ArrowDown", 40), ("ArrowRight", 39), ("ArrowUp", 38)):
            self.chrome.key(key, code)
        self.expect("the arrows go over the ready ones", [self.keyboard(), self.chrome.eval("scrollY")], ["💻", 0])
        self.enter()
        self.expect("Enter on a pale one says whose it is", self.said_(), "Занят: Код")
        self.chrome.key("Tab", 9)
        self.expect("Tab goes to the field", self.keyboard(), "INPUT")
        self.chrome.key("Escape", 27)
        self.expect("Escape shuts it", [self.shown(), self.keyboard(), self.shelf.saved], ["", "emoji logic", []])
        self.enter()
        for _ in range(3):
            self.chrome.key("ArrowDown", 40)
        self.enter()
        self.wait(f"document.querySelector('{self.emoji('logic')}').textContent!=='🧩'")
        self.rest()
        self.expect("Enter on a free one", [self.shown(), self.keyboard(), self.shelf.saved], ["", "emoji logic", [("logic", "🗣️")]])
        print("the keys OK")

    def stays(self):
        """The page draws itself while somebody chooses, and is scrolled under it."""
        self.press(self.emoji("code"))
        self.type("🪡")
        self.shelf.nominations["mine"]["emoji"], self.shelf.nominations["all"]["name"] = "🏆", "The cleverest of them all, whatever it is asked"
        self.chrome.eval(self.LOOKED)
        self.wait(f"document.querySelector('{self.emoji('mine')}').textContent==='🏆'")
        said = self.chrome.eval(f"[document.querySelector('{self.CHOICE} input').value,document.querySelector('{self.ready('🏆')}').title,document.querySelector('{self.emoji('code')}').getAttribute('aria-expanded')]")
        self.expect("the page drew itself", [self.shown(), self.keyboard(), said, self.stands("code")], ["code", "INPUT", ["🪡", "Занят: Sewing", "true"], ["under", 6, True]])
        self.window(1280, 500)
        self.chrome.eval("scrollBy(0,140)")
        self.rest()
        self.expect("the page is scrolled", [self.shown(), self.stands("code")[:2]], ["code", ["under", 6]])
        self.shelf.nominations["code"]["hidden"] = True
        self.chrome.eval(self.LOOKED)
        self.wait(f"!document.querySelector('{self.CHOICE}')")
        print("the page draws itself under the choice OK")

    def at_the_edges(self):
        self.window(1280, 700)
        self.chrome.eval("scrollTo(0,document.documentElement.scrollHeight)")
        self.press(self.emoji("mine"))
        self.expect("at the bottom of the window it opens upwards", self.stands("mine"), ["over", 6, True])
        self.press(self.ready("💻"))
        self.expect("with the words of a refusal it does not lie on its button", self.stands("mine"), ["over", 6, True])
        self.window(340, 740)
        self.open("ru")
        self.click(self.emoji("code"))
        self.expect("in a narrow window", self.stands("code")[2], True)
        print("at the edges of a window OK")

    def by_a_finger(self):
        self.chrome.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 844, "deviceScaleFactor": 1, "mobile": True})
        self.chrome.call("Emulation.setTouchEmulationEnabled", {"enabled": True})
        self.open("ru")
        self.tap(self.emoji("code"))
        self.expect("a finger on the emoji", [self.shown(), self.now()[0], self.stands("code")[2]], ["code", "", True])
        self.tap(self.ready("🚀"))
        self.expect("a finger on a ready one", [self.shown(), self.face("code")], ["", "🚀"])
        self.tap(self.emoji("code"))
        self.tap(".topbar")
        self.expect("a finger beside it", [self.shown(), self.shelf.saved], ["", [("code", "🚀")]])
        self.chrome.call("Emulation.setTouchEmulationEnabled", {"enabled": False})
        print("a finger OK")

    def looks_only(self):
        self.shelf.me["role"] = "viewer"
        self.open("ru")
        shown = self.chrome.eval("[document.querySelectorAll('[data-do=emoji]').length,[...document.querySelectorAll('.nm-emoji')].map(e=>e.textContent).join(' ')]")
        self.expect("who may only read", shown, [0, "🧠 🧮 🧩 💻 🎨 ⚙️ 👔 🐞 👆 🏁 😇 📚 "])
        self.press("[data-t-id=code] .nm-emoji")
        self.expect("a press on it opens the row as beside it", [self.shown(), self.now()[0]], ["", "code"])
        print("who looks only OK")

    # ---- the eye
    WIDTHS = ((340, 740), (390, 844), (660, 900), (930, 900), (1280, 900), (1440, 900))

    def eye(self, languages):
        self.open(languages[0])   # the theme is remembered by the site, so its page is to be there first
        for language in languages:
            for theme in ("dark", "llm") if language in ("ru", "de") else ("dark",):
                for width, height in self.WIDTHS:
                    self.window(width, height)
                    self.chrome.eval(f"localStorage.setItem('llamacppAdminTheme','{theme}')")
                    self.open(language)
                    name = f"{language}-{theme}-{width}"
                    self.look(f"rows-{name}")
                    self.names(f"rows-{name}")
                    self.click(self.emoji("code"))
                    self.click(self.ready("🧩"))
                    self.whole(f"choice-{name}")
                    self.chrome.key("Escape", 27)
                    self.click(self.emoji("mine"))
                    self.whole(f"none-{name}")
                    self.chrome.key("Escape", 27)
                    self.click(self.open_("count"))
                    self.digits(f"digits-{name}")
            print("the emoji and the choice", language, "OK" if not self.problems else "LOOKED AT")

    def names(self, name):
        """The emoji takes no room from the words of a name: each of them stands in one line whole."""
        broken = self.chrome.eval("""[...document.querySelectorAll('.nm-name [data-do=open]')].flatMap(({firstChild:name})=>{
          const word=document.createRange(), lines=({index,0:{length}})=>{word.setStart(name,index);word.setEnd(name,index+length);return new Set([...word.getClientRects()].map(r=>Math.round(r.top))).size};
          return [...name.data.matchAll(/\\S+/g)].filter(one=>lines(one)>1).map(one=>one[0])})""")
        self.expect(f"{name}: words broken between two lines", broken, [])

    def digits(self, name):
        """The digits 1–3 before the names in an opened row: a name begins at one place in every line of it, with a digit and without, and no digit lies on a name."""
        self.look(name)
        said = self.chrome.eval("""(()=>{
          const lines=e=>{const r=document.createRange();r.selectNodeContents(e);return [...r.getClientRects()]}, people=[...document.querySelectorAll('.nm-score > .nm-person')];
          const own=people.map(p=>({at:p.getBoundingClientRect(),place:p.querySelector('.nm-place'),name:lines(p.querySelector('b:not(.nm-place)')),under:lines(p.querySelector('small'))}));
          return {digits:own.map(o=>o.place.textContent).join(''), edges:[...new Set(own.flatMap(o=>[...o.name,...o.under].map(r=>Math.round(r.left-o.at.left))))], lines:Math.max(...own.map(o=>o.name.length)),
                  over:own.filter(o=>{const d=o.place.getBoundingClientRect();return d.left<o.at.left-.5||[...o.name,...o.under].some(r=>r.left<d.right&&d.left<r.right&&r.top<d.bottom&&d.top<r.bottom)}).length}})()""")
        self.expect(f"{name}: the digits and the names", [said["digits"], said["edges"], said["over"]], ["123", [29], 0])
        if self.chrome.eval("innerWidth") < 700:
            self.expect(f"{name}: a long name takes a second line", said["lines"] > 1, True)

    def whole(self, name):
        """The choice is in the window whole, with every word of it and nothing over another."""
        self.look(name)
        self.expect(f"{name}: the choice in the window", self.chrome.eval(f"(r=>r.left>=0&&r.right<=innerWidth&&r.top>=0&&r.bottom<=innerHeight)(document.querySelector('{self.CHOICE}').getBoundingClientRect())"), True)
        self.expect(f"{name}: words that go out of it", self.chrome.eval(f"[...document.querySelectorAll('{self.CHOICE}, {self.CHOICE} *')].filter(e=>e.tagName!=='INPUT'&&e.scrollWidth>e.clientWidth+1&&getComputedStyle(e).display!=='inline').map(e=>e.className||e.tagName)"), [])


if __name__ == "__main__":
    asked = argparse.ArgumentParser()
    asked.add_argument("--only", choices=("eye", "hand"))
    asked.add_argument("--shots", type=Path)
    asked.add_argument("--languages", nargs="+", choices=LANGUAGES, default=LANGUAGES)
    asked = asked.parse_args()
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        raise SystemExit(0)
    if asked.shots:
        asked.shots.mkdir(parents=True, exist_ok=True)
    shelf = Shelf()
    server = PageController("benchmarks", shelf.said)
    chrome = Chrome(binary)
    try:
        chooser = Chooser(chrome, server, shelf, asked.shots)
        if asked.only != "eye":
            chooser.hand()
        if asked.only != "hand":
            shelf.__init__()
            server.said.update(shelf.said)
            shelf.participants["fir"]["name"] = "Fir Flash Next with a name as long as somebody cares to give it"
            chooser.eye(asked.languages)
    finally:
        chrome.close()
        server.leave()
    if chooser.problems:
        raise SystemExit("\n".join(["the emoji of the categories: LOOKED AT", *chooser.problems]))
    print("the emoji of the categories OK")
