#!/usr/bin/env python3
"""The opened row of /benchmarks in Chrome (#784): its two parts, where the row stands on the screen while others open and shut, the keys, and the page that draws itself.

`--only hand` goes through it with the mouse and the keys, `--only eye` looks at it at five widths. They may run at once. `--shots DIR` keeps the pictures of the eye.

Run: python3 scripts/test_js_nomination_parts_chrome.py 3</dev/null 4</dev/null
"""
import argparse
import base64
import json
from pathlib import Path

from _page_in_chrome import LANGUAGES, PageController
from test_js_build_focus import Chrome
from test_js_nominations_chrome import Fleet, Person


class Shelf(Fleet):
    """Rows of every kind, counted as the controller counts them (`scores.rs`): two tall ones, one nobody was asked, one with an outside site and no tasks, one that is hidden,
    and enough short ones under them for the page to be scrolled."""

    def __init__(self, people=16, sizes=(("count", 11), ("logic", 9), ("code", 10), ("tale", 3), ("long", 2))):
        super().__init__(1, people)
        data = self.data
        data["tasks"] = {f"{id_}{n}": dict(id=f"{id_}{n}", nomination=id_, title=f"Task {n} of {id_}", text=f"Text {n} of {id_}. " * (60 if n == 1 else 4), answer="7", fresh=False, asked=0,
                                           solved=0, waiting=0, by=dict(user="Tester"), at=110000) for id_, size in sizes for n in range(size)}
        names = ["all", "count", "logic", "code", "tale", "front", "long", "boss", "review", "honest", "tools", "images"]
        data["nominations"] = {id_: dict(id=id_, order=n, source="arena_webdev" if id_ == "front" else None, hidden=id_ == "long", last=None,
                                         **(dict(name="Tales") if id_ == "tale" else {})) for n, id_ in enumerate(names)}
        # An undo of marks stands over the table of the one, an undo of tasks over the list of the other.
        by = dict(user="Tester")
        data["changes"] = [dict(id=1, action="results", by=by, at=100000, added=0, removed=0, participant="p1", count=5, categories=["count"]),
                           dict(id=2, action="undo", by=by, at=110000, added=0, removed=0, participant="p1", undone=1, categories=["count"]),
                           dict(id=3, action="tasks", by=by, at=120000, added=5, removed=12, categories=["code"]), dict(id=4, action="undo", by=by, at=130000, added=12, removed=5, undone=3, categories=["code"])]
        data["nominations"]["count"]["last"], data["nominations"]["code"]["last"] = data["changes"][1], data["changes"][3]
        data["sources"] = {"arena_webdev": dict(at=100000, numbers={"p0": 53, "p2": 41}, order=["p0", "p2"])}
        data["results"] = {person: {id_: dict(mark="yes" if (at * 7 + n * 3) % 5 else "no", seconds=2 + at, version="2")
                                    for n, (id_, task) in enumerate(data["tasks"].items()) if task["nomination"] not in ("tale",)}
                           for at, person in enumerate(data["participants"]) if at < people - 2}
        self.count()
        self.said.update({"POST /api/nominations/save": self.save, "POST /api/nominations/tasks": self.add})

    # ---- what a window writes
    def save(self, body):
        """A category made, or changed. One that is made gets the id `mine`."""
        id_ = body.get("id", "mine")
        self.data["nominations"].setdefault(id_, dict(id=id_, order=99, last=None)).update({key: body[key] for key in ("name", "hidden") if key in body})
        return self.saved(id_)

    def add(self, body):
        for n, task in enumerate(body["add"]):
            id_ = f"{body['nomination']}{n}"
            self.data["tasks"][id_] = dict(task, id=id_, nomination=body["nomination"], by=dict(user="Tester"), at=140000)
        return self.saved(body["nomination"])

    def saved(self, id_):
        self.count()
        self.data["revision"] += 1
        return 200, dict(ok=True, revision=self.data["revision"], change=dict(categories=[id_]))

    def count(self):
        """The scores and the tasks as the marks have them."""
        data = self.data
        data["scores"] = {id_: self.score(id_) for id_ in data["nominations"]}
        for id_, task in data["tasks"].items():
            marks = [own[id_]["mark"] for own in data["results"].values() if id_ in own]
            task.update(fresh=not marks, asked=len(marks), solved=marks.count("yes"))

    def score(self, id_):
        data = self.data
        live = [task["id"] for task in data["tasks"].values() if id_ in ("all", task["nomination"]) and not task.get("removed")]
        asked = [task for task in live if any(task in own for own in data["results"].values())]
        scores = []
        for person in data["participants"]:
            marks = [data["results"][person][task]["mark"] for task in asked if task in data["results"].get(person, {})]
            solved = marks.count("yes")
            scores.append(dict(participant=person, solved=solved, asked=len(marks), waiting=0, seconds=2.5 if marks else None, stale=False,
                               state="none" if not marks else "yes" if solved * 5 >= len(asked) * 4 else "no"))
        scores.sort(key=lambda one: -one["solved"])
        pairs = [dict(plain=f"p{n}", repeated=f"p{n + 1}", delta=n % 3 - 1, common=len(asked)) for n in range(0, len(scores) - 2, 2)] if asked else []
        return dict(total=len(asked), fresh=len(live) - len(asked), need=-(-len(asked) * 4 // 5), scored=asked, scores=scores, pairs=pairs)


class Reader(Person):
    """Whoever looks for the tasks: presses rows, their numbers and the two buttons, and minds where things stand on the screen."""
    #: What the coordinator's drawing asks for: the row in its place, to two points.
    STILL = 2

    def __init__(self, chrome, server, shelf, shots=None):
        super().__init__(chrome, server)
        self.shelf = shelf
        self.shots = shots
        self.problems = []

    def expect(self, what, got, want):
        if got != want:
            self.problems.append(f"{what}: {got!r}, expected {want!r}")
            print("  LOOKED AT", self.problems[-1])

    def near(self, what, got, want):
        if abs(got - want) > self.STILL:
            self.problems.append(f"{what}: at {got}, was at {want}")
            print("  LOOKED AT", self.problems[-1])

    # ---- what stands where
    def top(self, selector):
        return self.chrome.eval(f"document.querySelector('{selector}').getBoundingClientRect().top")

    def head(self, id_):
        return self.top(f'[data-t-id={id_}] > .nm-head')

    def bar(self):
        """Where the bar of the site ends on the screen."""
        return self.chrome.eval("Math.max(0,document.querySelector('.topbar').getBoundingClientRect().bottom)")

    def seen(self, selector):
        """Whether the thing is on the screen whole, under the bar of the site."""
        return self.chrome.eval(f"(()=>{{const r=document.querySelector('{selector}').getBoundingClientRect(),bar=document.querySelector('.topbar').getBoundingClientRect();"
                                "return r.top>=Math.max(0,bar.bottom)-1&&r.bottom<=innerHeight+1})()")

    def put(self, id_, y):
        """Row `id_` at the height `y` of the screen, by a scroll as a hand does it."""
        self.chrome.eval(f"(()=>{{const r=document.querySelector('[data-t-id={id_}] > .nm-head').getBoundingClientRect();scrollBy(0,r.top-{y})}})()")
        return self.head(id_)

    def press(self, selector, x=.5):
        """The mouse on the thing where it stands: nothing is scrolled first."""
        box = self.chrome.eval(f"(()=>{{const r=document.querySelector('{selector}').getBoundingClientRect();return [r.left+r.width*{x},r.top+r.height/2]}})()")
        for kind in ("mousePressed", "mouseReleased"):
            self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": box[0], "y": box[1], "button": "left", "clickCount": 1})

    def enter(self, selector=None):
        """Enter as a keyboard gives it, with its sign: a button is pressed by that. On what has the keyboard, or on `selector`."""
        if selector:
            self.chrome.eval(f"document.querySelector('{selector}').focus({{preventScroll:true}})")
        for kind, sign in (("keyDown", {"text": "\r"}), ("keyUp", {})):
            self.chrome.call("Input.dispatchKeyEvent", {"type": kind, "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, **sign})

    def now(self):
        """The open row, its part and its open task."""
        return self.chrome.eval("[document.querySelector('.nm-row:has(.nm-detail)')?.dataset.tId??'',document.querySelector('[data-do=part][aria-pressed=true]')?.dataset.value??'',"
                                "document.querySelector('[data-do=task][aria-expanded=true]')?.dataset.value??'']")

    @staticmethod
    def open_(id_):
        return f"[data-do=open][data-value={id_}]"

    @staticmethod
    def link(id_):
        return f"[data-do=tasks][data-value={id_}]"

    @staticmethod
    def part(name):
        return f"[data-do=part][data-value={name}]"

    # ---- the hand
    def hand(self):
        self.window(1280, 900)
        for walk in (self.stands, self.reveals, self.covers, self.keys, self.tasks_stand, self.reads_itself, self.reads_on, self.opened_by_a_window):
            walk()

    def stands(self):
        """Whatever shuts over the pressed row, it stays under the finger."""
        self.window(1280, 600)
        for press, name in ((lambda: self.press("[data-t-id=code] > .nm-head", .8), "a press on the row"), (lambda: self.enter(self.open_("code")), "Enter on the row"),
                            (lambda: self.press(self.link("code")), "a press on the number")):
            self.open("ru")
            self.press(self.open_("count"))
            self.expect("the tall row is open", self.now(), ["count", "results", ""])
            was = self.put("code", 300)
            press()
            self.near(name, self.head("code"), was)
            self.expect(name, self.now()[0], "code")
        was = self.put("code", 200)
        self.press("[data-t-id=code] > .nm-head", .8)
        self.near("the same row shut", self.head("code"), was)
        self.expect("the same row shut", self.now()[0], "")
        # Above the first row there is nothing to scroll to: the page stands at its top, and the row no lower than it was.
        self.window(1280, 900)
        self.open("ru")
        self.press(self.open_("all"))
        was = self.put("count", 800)
        self.press(self.open_("count"))
        self.expect("at the top of the page", [self.chrome.eval("scrollY"), self.head("count") <= was, self.seen("[data-t-id=count] > .nm-head")], [0, True, True])
        print("the pressed row stays where it is OK")

    def reveals(self):
        """The number of the tasks brings the beginning of their list."""
        self.open("ru")
        self.press(self.link("count"))
        self.expect("room under the row", [self.now(), self.chrome.eval("scrollY"), self.seen(".nm-question")], [["count", "tasks", ""], 0, True])
        self.press(self.part("results"))
        self.window(1280, 480)
        self.put("code", 420)
        self.press(self.link("code"))
        self.expect("no room under the row", [self.now(), self.seen("[data-t-id=code] > .nm-head"), self.seen(".nm-question")], [["code", "tasks", ""], True, True])
        self.near("the head goes up to the bar", self.head("code"), self.bar())
        self.window(1280, 900)
        # In an open row the number changes the part, and the row stays where the list has room.
        self.press(self.part("results"))
        was = self.put("code", 200)
        self.press(self.link("code"))
        self.near("the number in the open row", self.head("code"), was)
        self.press(self.link("code"))
        self.expect("a second press shuts nothing", self.now(), ["code", "tasks", ""])
        # On a phone the bar goes up with the page: the head stands at the edge of the window.
        self.window(390, 844)
        self.open("ru")
        self.put("logic", 780)
        self.press(self.link("logic"))
        self.expect("a phone", [self.now()[:2], self.seen(".nm-question")], [["logic", "tasks"], True])
        self.near("a phone: the head at the edge of the window", self.head("logic"), 0)
        self.window(1280, 900)
        print("the number of the tasks brings their list OK")

    def covers(self):
        """One button lies over the whole head, the number and the words with a hint over it."""
        self.open("ru")
        what = self.chrome.eval("""(()=>{const head=document.querySelector('[data-t-id=count] > .nm-head'),r=head.getBoundingClientRect();
          return [[.02,.1],[.3,.1],[.3,.9],[.6,.1],[.6,.9],[.99,.1],[.99,.9]].map(([x,y])=>document.elementFromPoint(r.left+r.width*x,r.top+r.height*y).dataset.do)})()""")
        self.expect("the button lies over the head", set(what), {"open"})
        self.expect("the head is as low as it was when it was one button", self.chrome.eval("document.querySelector('[data-t-id=count] > .nm-head').offsetHeight<=62"), True)
        self.expect("no button in a button", self.chrome.eval("document.querySelectorAll('button button,button a').length"), 0)
        hint = "[data-t-id=count] .nm-more[title]"
        self.expect("the hint of a word is seen", self.chrome.eval(f"(()=>{{const e=document.querySelector('{hint}'),r=e.getBoundingClientRect();return document.elementFromPoint(r.left+r.width/2,r.top+r.height/2)===e}})()"), True)
        self.press(hint)
        self.expect("a press on it opens the row", self.now()[0], "count")
        print("the head of a row OK")

    def keys(self):
        """The emoji (#792), the row, the number and the two buttons are pressed apart, by Tab and Enter alone."""
        self.open("ru")
        self.chrome.eval(f"document.querySelector('{self.open_('all')}').focus()")
        def tab():
            self.chrome.key("Tab", 9)
            return self.chrome.eval("[document.activeElement.dataset.do,document.activeElement.dataset.value]")
        self.expect("Tab from row to row", [tab() for _ in range(4)], [["tasks", "all"], ["emoji", "count"], ["open", "count"], ["tasks", "count"]])
        self.enter()
        self.expect("Enter on the number", [self.now(), self.chrome.eval("document.activeElement.dataset.do")], [["count", "tasks", ""], "tasks"])
        stops = [tab() for _ in range(5)]
        self.expect("the two buttons are on the way", [stop for stop in stops if stop[0] == "part"], [["part", "results"], ["part", "tasks"]])
        self.enter(self.part("results"))
        self.expect("Enter on the first button", [self.now(), self.chrome.eval("document.activeElement.dataset.value")], [["count", "results", ""], "results"])
        self.enter(self.part("tasks"))
        self.expect("Enter on the second", self.now()[1], "tasks")
        self.enter(self.open_("count"))
        self.expect("Enter on the row shuts it", [self.now()[0], self.chrome.eval("document.activeElement.dataset.do")], ["", "open"])
        ring = self.chrome.eval(f"getComputedStyle(document.querySelector('{self.open_('count')}'),'::after').outlineStyle")
        self.expect("the ring of the keyboard is round the whole row", ring, "solid")
        print("Tab and Enter OK")

    def tasks_stand(self):
        """A long task that shuts over the pressed one leaves it in its place too."""
        self.open("ru")
        self.press(self.link("count"))
        self.press("[data-do=task][data-value=count1]")
        self.chrome.eval("document.querySelector('[data-do=task][data-value=count6]').scrollIntoView({block:'center'})")
        was = self.top("[data-do=task][data-value=count6]")
        self.press("[data-do=task][data-value=count6]")
        self.near("a task under a long one", self.top("[data-do=task][data-value=count6]"), was)
        self.expect("the task is open", self.now()[2], "count6")
        print("the pressed task stays where it is OK")

    def reads_itself(self):
        """The page draws itself in the middle of a check: the part, the task, the keyboard and the place on the screen stay, though the strip over them goes."""
        data = self.shelf.data
        check = self.shelf.check("running", done=1, total=4, participant="p1", task="code2", nomination="code", step=dict(at=2, of=4),
                                 offers={person: dict(seconds=15, newCount=0) for person in data["participants"]})
        self.open("ru")
        self.press(self.link("count"))
        self.press("[data-do=task][data-value=count1]")
        self.put("count", 90)
        was, asked = self.top("[data-do=task][data-value=count1]"), self.chrome.eval("document.querySelector('.nm-progress').offsetHeight")
        check.update(state="idle", done=4)
        self.wait("!document.querySelector('.nm-progress')")
        self.expect("the strip was there", asked > 40, True)
        self.near("the open task while the strip goes", self.top("[data-do=task][data-value=count1]"), was)
        self.expect("what is open stays", [self.now(), self.chrome.eval("document.activeElement.dataset.value")], [["count", "tasks", "count1"], "count1"])
        # Nothing is open, and the page is scrolled: the rows stand still all the same.
        check.update(state="running", done=2)
        self.open("ru")
        self.put("logic", 100)
        was = self.head("logic")
        check.update(state="idle", done=4)
        self.wait("!document.querySelector('.nm-progress')")
        self.near("shut rows while the strip goes", self.head("logic"), was)
        del data["check"]
        print("the page that draws itself moves nothing OK")

    def next(self, there):
        """The caravan says what the shelf holds now: the page reads it, and `there` is true of what it has drawn."""
        self.shelf.count()
        self.chrome.eval("document.dispatchEvent(new Event('visibilitychange'))")
        self.wait(there)

    def moved(self, line, was):
        """How far the line is from its place, to a whole point: a browser scrolls by those."""
        return round(abs(self.top(line) - was) - .2)

    LINES = "[...document.querySelectorAll('.nm-question')].map(e=>[e.querySelector('span').textContent,e.querySelector('button').dataset.value,Math.round(e.getBoundingClientRect().top)])"

    def reads_on(self):
        """Somebody reads a task or an answer while the page draws itself. The list of the tasks stands still, each line in its place and with its number, and so does the participant whose
        answer is open. Once what is read is out of sight, or no more there, the head of the row stands."""
        data = self.shelf.data
        task, new = "[data-do=task][data-value={}]".format, dict(title="A new one", text="Read it well. " * 40, answer="7", by=dict(user="Agent"), at=140000)
        # A check goes through ten tasks nobody was asked, and the page is at its very top: nothing can be scrolled above. The fifth is read, and every frame is looked at.
        tale = [f"tale{n}" for n in range(10)]
        data["tasks"].update({one: dict(new, id=one, nomination="tale") for one in tale[3:]})
        self.shelf.count()
        check = self.shelf.check("running", done=0, total=10, participant="p1", task="tale0", nomination="tale", step=dict(at=1, of=10), offers={person: dict(seconds=15, newCount=0) for person in data["participants"]})
        self.open("ru")
        self.press(self.link("tale"))
        self.press(task("tale4"))
        self.chrome.eval(f"(()=>{{window.frames=new Set();window.watched=true;(function look(){{if(!watched)return;frames.add(JSON.stringify([scrollY,{self.LINES}]));requestAnimationFrame(look)}})()}})()")
        for n, one in enumerate(tale):
            data["results"]["p1"][one] = dict(mark="yes", seconds=3, version="2")
            check.update(done=n + 1)
            self.next(f"document.querySelector('{task(one)} small').innerText.includes('решил')")
        check.update(state="idle")
        self.next("!document.querySelector('.nm-progress')")
        frames = [json.loads(one) for one in self.chrome.eval("new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>{watched=false;done([...frames])})))")]
        lines = [[top for _, _, top in seen] for _, seen in frames]
        self.expect("the page at its very top while a check goes through all of them", {y for y, _ in frames}, {0})
        self.expect("the order and the numbers", {str([line[:2] for line in seen]) for _, seen in frames}, {str([[str(n + 1), one] for n, one in enumerate(tale)])})
        self.expect("how far a line went in any frame", [max(tops) - min(tops) for tops in zip(*lines)], [0] * 10)
        # What has gone from over them is left blank there. No press takes it away, and neither does the page as it draws itself once all is shut: the rows stand where the hand is.
        blank, said = "parseFloat(document.getElementById('nominations').style.paddingTop)||0", f"document.querySelector('{self.link('tale')}').innerText.startsWith('{{}}')".format
        left, gone = self.chrome.eval(blank), []
        for line in (task("tale4"), task("tale4"), self.open_("tale")):
            was = self.top(line)
            self.press(line)
            gone.append(self.moved(line, was))
        for number, removed in (("9", True), ("10", False)):
            data["tasks"]["tale9"]["removed"] = removed
            self.next(said(number))
            gone.append(self.moved(self.open_("tale"), was))
        self.expect("presses and readings under what is left blank", [left > 40, gone, self.chrome.eval(blank) == left, self.now()[0]], [True, [0] * 5, True, ""])
        self.press(self.link("tale"))
        self.press(task("tale4"))
        # What an agent adds meanwhile is the last, and one that is taken off over the open task moves nothing under it.
        self.window(1280, 700)
        self.put("tale", 90)
        was = self.top(task("tale4"))
        data["tasks"].update({one: dict(new, id=one, nomination="tale") for one in ("add0", "add1")})
        self.next(f"document.querySelector('{task('add1')}')")
        self.expect("two tasks of an agent", [line[:2] for line in self.chrome.eval(self.LINES)][-3:], [["10", "tale9"], ["11", "add0"], ["12", "add1"]])
        data["tasks"]["tale1"]["removed"] = True
        self.next(f"!document.querySelector('{task('tale1')}')")
        self.expect("the open task and its number under one that was taken off", [self.moved(task("tale4"), was), self.chrome.eval(self.LINES)[3][:2]], [0, ["4", "tale4"]])
        # The task is shut, and the new ones are the first again.
        was = self.top(task("tale4"))
        self.press(task("tale4"))
        self.expect("the usual order, and the pressed line in its place", [[line[1] for line in self.chrome.eval(self.LINES)], self.moved(task("tale4"), was)], [["add0", "add1", "tale0", *tale[2:]], 0])
        # The open one is taken off, and the line of the check goes from over the row: the head stands.
        self.press(task("tale4"))
        check.update(state="running")
        self.next("document.querySelector('.nm-progress')")
        was = self.put("tale", 90)
        data["tasks"]["tale4"]["removed"] = True
        check.update(state="idle")
        self.next("!document.querySelector('.nm-progress')")
        self.expect("the head over a task that was taken off", [self.moved("[data-t-id=tale] > .nm-head", was), self.chrome.eval(f"document.querySelector('{task('tale4')}')")], [0, None])
        for one in tale:
            del data["results"]["p1"][one]
        for one in (*tale[3:], "add0", "add1"):
            del data["tasks"][one]
        del data["tasks"]["tale1"]["removed"], data["check"]
        self.shelf.count()
        # The answer under a participant is open, and it goes over whoever was before it.
        order, line = "[...document.querySelectorAll('[data-t=nom-score]')].map(e=>e.dataset.tId)", "[data-t=nom-score][data-t-id={}]".format
        self.open("ru")
        self.press(self.open_("logic"))
        people = self.chrome.eval(order)
        last = people[-1]
        self.click(f"[data-do=mark][data-value=\"{last}/logic4\"]")
        was, kept = self.top(line(last)), dict(data["results"][last])
        for n in range(9):
            data["results"][last][f"logic{n}"] = dict(mark="yes", seconds=1, version="2")
        self.next(f"{order}[0]==='{last}'")
        self.expect("a participant who has gone over the others with an answer open", [self.moved(line(last), was), self.chrome.eval("!!document.querySelector('[data-t=nom-mark-detail]')")], [0, True])
        # The answer is scrolled away: the head of the row stands again.
        self.chrome.eval("scrollBy(0,document.querySelector('[data-t=nom-mark-detail]').getBoundingClientRect().bottom-20)")
        was, data["results"][last] = self.head("logic"), kept
        self.next(f"{order}[0]!=='{last}'")
        self.expect("the head while the open answer is out of sight", self.moved("[data-t-id=logic] > .nm-head", was), 0)
        self.window(1280, 900)
        print("what is read stays under the eyes OK")

    def opened_by_a_window(self):
        """A row the window opens is on the screen with its beginning and has the keyboard: a category that was just made, with a task typed into the window or with none, and a hidden one
        that is shown again. What is on the screen already stays where it is."""
        data, window = self.shelf.data, "#nomWindow"
        stands = lambda first: [self.now()[:2], self.seen("[data-t-id={}] > .nm-head".format(self.now()[0])), self.seen(first), self.chrome.eval("[document.activeElement.dataset.do,document.activeElement.dataset.value]")]
        for typed, part, first in ((True, "tasks", ".nm-question"), (False, "", ".nm-detail")):
            self.window(1280, 600)
            self.open("ru")
            self.click("main [data-do=create]")
            self.wait(f"document.querySelector('{window}[open]')")
            self.click(f"{window} [data-do=author][data-value=manual]")
            for name, words in (("name", "Riddles"), *((("text", "What has keys and opens nothing?"), ("answer", "A piano")) if typed else ())):
                self.chrome.eval(f"document.querySelector('{window} [name={name}]').focus()")
                self.chrome.call("Input.insertText", {"text": words})
            self.click(f"{window} [data-do=save]")
            self.wait(f"!document.querySelector('{window}').childElementCount")
            self.expect(f"a category just made, with a task: {typed}", stands(first), [["mine", part], True, True, ["open", "mine"]])
            self.expect("its tasks", self.chrome.eval("[...document.querySelectorAll('[data-t-id=mine] .nm-question')].map(e=>e.innerText.includes('What has keys'))"), [True] * typed)
            del data["nominations"]["mine"]
            data["tasks"].pop("mine0", None)
            self.shelf.count()
        # The button is under all the rows, the row it brings back over them; in a tall window it is seen from there.
        for height, moves in ((420, True), (1000, False)):
            data["nominations"]["long"]["hidden"] = True
            self.window(1280, height)
            self.open("ru")
            self.click("[data-do=show][data-value=long]")
            self.wait("document.querySelector('[data-t-id=long] .nm-detail')")
            self.expect(f"a hidden one shown again, {height} px", stands(".nm-score:not(.nm-label)"), [["long", "results"], True, True, ["open", "long"]])
            if moves:
                self.near("its head goes up to the bar", self.head("long"), self.bar())
            else:
                self.expect("what is on the screen is not scrolled", self.head("long") > self.bar() + 100, True)
        data["nominations"]["long"]["hidden"] = True
        self.window(1280, 900)
        print("a row the window opens OK")

    # ---- the eye
    WIDTHS = ((340, 740), (421, 900), (930, 900), (1280, 900), (1440, 900))

    def eye(self, languages):
        for language in languages:
            for width, height in self.WIDTHS:
                self.window(width, height)
                self.open(language)
                for name, press in (("tasks", self.link("count")), ("results", self.part("results")), ("overall", self.link("all")), ("undone", self.link("code")), ("nobody", self.open_("tale")), ("none", self.open_("front")),
                                    ("pairs", "[data-do=filter][data-value=pairs]")):
                    self.click(press)
                    if name == "pairs":
                        self.click(self.open_("count"))
                    self.look(f"{name}-{language}-{width}")
            print("the parts of a row", language, "OK" if not self.problems else "LOOKED AT")

    def look(self, name):
        try:
            self.fit()
        except AssertionError as said:
            self.expect(name, str(said), "")
        self.expect(f"{name}: the page goes sideways", self.chrome.eval("document.documentElement.scrollWidth<=innerWidth"), True)
        cut = "[...document.querySelectorAll('.nm-head button,.nm-parts button')].filter(b=>b.scrollWidth>b.clientWidth+1||b.scrollHeight>b.clientHeight+1).map(b=>b.textContent)"
        self.expect(f"{name}: words that are cut", self.chrome.eval(cut), [])
        if self.shots:
            self.shots.joinpath(f"{name}.png").write_bytes(base64.b64decode(self.chrome.call("Page.captureScreenshot")["data"]))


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
        reader = Reader(chrome, server, shelf, asked.shots)
        if asked.only != "eye":
            reader.hand()
        if asked.only != "hand":
            reader.eye(asked.languages)
    finally:
        chrome.close()
        server.shutdown()
        server.server_close()
    if reader.problems:
        print(f"the parts of a row in Chrome: FAILED ({len(reader.problems)})", *reader.problems, sep="\n  - ")
        raise SystemExit(1)
    print("the parts of a row in Chrome OK")
