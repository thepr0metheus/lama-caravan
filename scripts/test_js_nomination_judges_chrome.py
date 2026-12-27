#!/usr/bin/env python3
"""The blind judges of /benchmarks in a real Chrome (#779): who scores the answers, a text for each agent, the owner's own scores, and the names once all are done.

The caravan is made up (`Court`), and so are the names and the texts; the scores are those of the trial of 2026-12-25. What the controller keeps shut is held in the Rust tests: here is
what a person sees and presses.

`--only eye`: every state and every window, 340, 660, 930 and 1440 px wide, and the rows of the open names at 421 px too, in six languages: nothing stands out of the screen or out of its
  row, no name of a key is seen, a phrase of an Arabic page is read its own way.
`--only hand`: one owner's way by the mouse and by the keys, from the first text to the second judge, the rows that go by the judges' mean, a round that ends without the rest, a page
  that is older than what the judges did, and what a viewer sees of it.

Needs Google Chrome: without one it prints «SKIPPED: Chrome not found». Run: python3 scripts/test_js_nomination_judges_chrome.py [--only eye|hand] [--shots DIR]"""
import argparse
import base64
import json
import math
import threading
import time
from pathlib import Path

from _page_in_chrome import LANGUAGES, PageController
from test_js_build_focus import Chrome
from test_js_nominations_chrome import Fleet, Owner, Vault

#: The participants of the trial and what its three judges gave each.
PEOPLE = {"amber": ("Zorblax Uncensored", (8, 9, 9)), "birch": ("Mirwen-Tokka 40B", (8, 8, 8)), "cedar": ("Velmora3.8-27B", (8, 8, 8)), "dune": ("Quillon Air", (7, 7, 7)),
          "ember": ("Brindex VarPulse", (9, 5, 5)), "fjord": ("Tavolin 2 Mini", (5, 4, 5)), "grove": ("Brindex VarPulse 9B", (3, 3, 3)), "heath": ("Ossifer-Kodo", (1, 1, 1))}
#: How long each answer took. Whoever has a lower mean is often the faster one: by the time alone the best would be dune.
SECONDS = {"amber": 5.5, "birch": 19, "cedar": 8, "dune": 2.2, "ember": 3.7, "fjord": 3, "grove": 1.6, "heath": 19}
#: The answers spoiled on purpose, what the agent that wrote each said of it, and their scores. The second came without a word of what was done to it.
SPOILED = (("A tale of a lamp: two words of another tale.", "Two words of <another> tale are put in", (4, 4, 4)), ("A tale of a lamp: a paragraph is missing.", None, (2, 2, 2)))
JUDGES = (("Ada", "Star 6"), ("Ben", "Number 5"), ("Cyd", "Tale 5"))
WHY = "The lamp is lit in the last paragraph, as it was asked, and <b>nothing</b> is told twice."
DAY = 24 * 60 * 60


class Court(Vault):
    """The controller's side of the judges: one category «Tales» with one task, and what each press makes of it."""
    TASK, NOW = "t1-1", 1_766_700_000

    def __init__(self):
        self.fleet = Fleet(1, 1)
        self.fleet.data.update(nominations=dict(all=dict(id="all", order=0), tale=dict(id="tale", order=1, name="Tales", meaning="Tells a tale whole.", check="judges")),
                               models={}, sources={}, builds={}, tasks={self.TASK: dict(id=self.TASK, nomination="tale", text="Tell the tale of the lamp.", by=dict(user="Tester"), at=self.NOW,
                                                                                         rule="Five paragraphs, and the lamp is lit in the last one.")},
                               participants={person: dict(id=person, name=name, cell=f"c-{person}", engine="river", file=f"{name}/{name}-Q4_K_M.gguf", passes=0, passChoices=[2],
                                                          thinking=None, version="7") for person, (name, _) in PEOPLE.items()})
        super().__init__(self.fleet)
        for op in ("give", "finish", "revoke", "names", "mine", "score"):
            self.fleet.said[f"POST /api/nominations/judges/{op}"] = getattr(self, op)
        self.fleet.said["POST /api/nominations/undo"] = self.undo
        self.begin()

    # ---- what has come to be
    def begin(self, lost=0, password="the right words"):
        self.shut(password)
        self.given, self.round, self.said, self.lost, self.stripped = [], None, {person: [] for person in PEOPLE}, lost, 0
        self.marked = {}
        self.data["nominations"]["tale"].pop("last", None)
        self.tell()

    def shut(self, password):
        said = super().shut(password)
        self.data["answers"].update(kept={person: [self.TASK] for person in PEOPLE} if password else {}, texts=len(PEOPLE) if password else 0)
        return said

    @property
    def of(self):
        return len(PEOPLE) + len(SPOILED)

    def seat(self, name):
        return next(judge for judge in self.round["judges"] if judge["name"] == name)

    def agents(self, *scored):
        """Each judge of the round has said who it is and scored as many answers as `scored` says."""
        for judge, (_, model), count in zip(self.round["judges"], JUDGES, scored):
            judge.update(scored=count, done=count == self.of)
            if not judge.get("own"):
                judge["model"] = model
        self.tell()

    def given_to(self, *names, kind="waiting", own=False):
        self.round = dict(kind=kind, until=self.NOW + DAY, judges=[dict(name=name, scored=0, done=False) for name in names])
        if own:
            self.round["judges"].append(dict(name="Tester", own=True, scored=0, done=False))
        self.tell()

    def opened(self, *judges):
        """Judges `judges` of the trial have scored everything, and the names are open."""
        for person, (_, scores) in PEOPLE.items():
            self.said[person] = [dict(agent=JUDGES[at][0], model=JUDGES[at][1], score=scores[at], round=1) for at in judges]
        self.round = None
        self.tell()

    def marks(self, **marks):
        """Somebody has put these marks in the middle of a round, by the participant. The last row of the history tells of it: whose they are, or how many of them and of the tasks."""
        self.marked = marks
        whose = dict(participant=next(iter(marks))) if len(marks) == 1 else dict(people=len(marks), tasks=1)
        self.data["nominations"]["tale"]["last"] = dict(id=7, action="results", count=len(marks), by=dict(user="Tester"), at=self.NOW, **whose)
        self.tell()

    @staticmethod
    def shown(mean):
        """A mean as the controller rounds it for its rows (contract/judges_mean.json)."""
        return math.floor(mean * 10 + 1e-9 + .5) / 10

    @staticmethod
    def sum(scores):
        mean = sum(scores) / len(scores)
        return dict(mean=mean if mean % 1 else int(mean), mark="yes" if mean >= 7 else "no", apart=max(scores) - min(scores) >= 4)

    def tell(self):
        """The page as the controller tells it of what has come to be."""
        data, shut = self.data, self.round and self.round["kind"] == "again"
        named = any(self.said.values()) and not shut
        results = {person: {self.TASK: dict(mark="pending", seconds=None, version="7")} for person in PEOPLE}
        scores = []
        for person, lines in self.said.items():
            if named:
                results[person][self.TASK].update(seconds=SECONDS[person], said=[dict(line, counts=True) for line in lines], **self.sum([line["score"] for line in lines]))
            solved = results[person][self.TASK]["mark"] == "yes"
            hand = self.marked.get(person)
            if hand:
                results[person][self.TASK].update(mark=hand, seconds=60)
            asked = named or bool(hand)
            scores.append(dict(participant=person, solved=int(solved), asked=int(asked), waiting=int(not asked), stale=False, seconds=60 if hand else SECONDS[person] if named else None,
                               state="wait" if not asked else "yes" if solved else "no"))
        # As `scores.rs` tells them: the rows of the category have the judges' mean and go by it, the overall one has none.
        told = lambda one: self.shown(mean) if (mean := results[one["participant"]][self.TASK].get("mean")) is not None else None
        judged = [one if told(one) is None else dict(one, mean=told(one)) for one in scores]
        rows = {category: sorted(some, key=lambda one: (-one["solved"], -one.get("mean", -1), one["seconds"] or math.inf)) for category, some in (("all", scores), ("tale", judged))}
        data.update(revision=data["revision"] + 1, results=results,
                    scores={category: dict(total=1, need=1, scored=[self.TASK], fresh=0, scores=some, pairs=[]) for category, some in rows.items()})
        data["tasks"][self.TASK].update(asked=len(PEOPLE) * named, solved=4 * named, waiting=0 if named else len(PEOPLE))
        deal = dict(answers=len(PEOPLE) - self.lost, spoiled=len(SPOILED))
        again = dict(deal, stripped=self.stripped) if self.stripped else deal
        told = dict(deals=dict(again=again, more=deal) if named else dict(waiting=deal))
        told.update({} if named else dict(waiting=len(PEOPLE) - self.lost), **(dict(lost=self.lost) if self.lost else {}), **(dict(opened=True) if any(self.said.values()) else {}))
        if self.round:
            judges = self.round["judges"]
            told["round"] = dict(state=self.state, kind=self.round["kind"], judges=judges, done=sum(judge["done"] for judge in judges), until=self.round["until"], of=self.of)
        data["judging"] = dict(of=dict(tale=told))
        if self.round and self.state != "void" and self.round["kind"] != "more":
            data["judging"]["closed"] = [self.TASK]

    def viewer(self):
        """The same page for somebody who may only look: neither who judges nor what each kind of round would deal."""
        told = self.data["judging"]["of"]["tale"]
        told.pop("deals", None)
        if "round" in told:
            told["round"] = dict(state=told["round"]["state"], kind=told["round"]["kind"], judges=len(told["round"]["judges"]), done=told["round"]["done"])
        self.data.pop("answers", None)
        self.data["judging"].pop("closed", None)

    # ---- the presses
    def open(self, body):
        if refused := self.refused(body):
            return refused
        people = [body["participant"]] if "participant" in body else PEOPLE
        waits = lambda person: self.data["results"][person][self.TASK]["mark"] == "pending"
        return 200, dict(ok=True, answers={person: dict(pending=True) if waits(person) else dict(text=self.TEXT) for person in people})

    def undo(self, body):
        """The controller's words where a mark of the round is to be put back; the round alone is under test here."""
        state = self.data["judging"]["of"]["tale"].get("round", {}).get("state")
        return self.no(409, "judgesWorking" if state == "on" else "judgesDone", nomination="tale") if state in ("on", "ended") else (200, dict(ok=True, revision=self.data["revision"]))

    def refused(self, body):
        return self.no(403, "answersWrong") if body["password"] != self.password else None

    def give(self, body):
        if refused := self.refused(body):
            return refused
        self.given.append(body)
        self.given_to(*body["judges"], kind=body["kind"], own=body["own"])
        texts = [dict(name=name, text=f"You are the judge «{name}» of a blind trial.\n\nAuthorization: Bearer judge-made-up-{at}") for at, name in enumerate(body["judges"])]
        return 200, dict(ok=True, of=self.of, until=self.round["until"], texts=texts)

    @property
    def done(self):
        """How many judges of the round are done, none where there is no round."""
        return self.round and sum(judge["done"] for judge in self.round["judges"])

    @property
    def state(self):
        """As the caravan has it (`Round::state`): a round is over once its keys are, and before its next sweep writes who was not done."""
        judges = self.round["judges"]
        over = self.round["until"] <= self.NOW or all(judge["done"] or judge.get("out") for judge in judges)
        return "on" if not over else "ended" if any(judge["done"] for judge in judges) else "void"

    def finish(self, body):
        if self.round is None or self.state != "on":
            return self.no(409, "judgesSeat")
        if self.round["until"] != body["until"]:
            return self.no(409, "judgesAnew")
        if self.done > body["done"]:
            return self.no(409, "judgesSince", n=self.done)
        for judge in self.round["judges"]:
            if not judge["done"]:
                judge["out"] = True
        self.tell()
        return 200, dict(ok=True)

    def revoke(self, body):
        if self.round is None:
            return self.no(409, "judgesSeat")
        if self.round["until"] != body["until"]:
            return self.no(409, "judgesAnew")
        if self.done > body["done"]:
            return self.no(409, "judgesSince", n=self.done)
        self.round = None
        self.tell()
        return 200, dict(ok=True)

    def names(self, body):
        if refused := self.refused(body):
            return refused
        if self.round:
            self.opened(*(at for at, judge in enumerate(self.round["judges"]) if judge["done"] and judge["name"] not in self.broken))
        read = [at for at, (name, _) in enumerate(JUDGES) if name in {line["agent"] for line in self.said["amber"]}]
        said = {person: dict(answer=dict(text=f"{PEOPLE[person][0]} tells of a lamp.\n\nIt is lit."), said=[dict(line, counts=True, why=WHY) for line in lines]) for person, lines in self.said.items()}
        spoiled = [dict(answer=dict(text=text, **(dict(what=what) if what else {})), said=[dict(agent=JUDGES[at][0], model=JUDGES[at][1], score=scores[at], why="A part of it is of another tale.") for at in read],
                        **self.sum([scores[at] for at in read])) for text, what, scores in SPOILED]
        return 200, dict(ok=True, tasks={self.TASK: dict(answers=said, spoiled=spoiled)}, broken=self.broken)

    #: The judges whose lines somebody changed in the file: their scores are not read, and the answer names them.
    broken = ()

    def mine(self, body):
        if refused := self.refused(body):
            return refused
        scores = self.seat("Tester").setdefault("scores", {})
        answers = [dict(no=no, text=f"The {no}th way to tell of a lamp.\n\n" + "It is lit at last. " * (40 if no == 2 else 3), score=scores.get(no)) for no in range(1, self.of + 1)]
        answers[2].update(tail="The end.", cut=1204)
        return 200, dict(ok=True, of=self.of, tasks=[dict(task="Tell the tale of the lamp.", rule=self.data["tasks"][self.TASK]["rule"], answers=answers)])

    def score(self, body):
        seat = self.seat("Tester")
        seat.setdefault("scores", {})[body["no"]] = body["score"]
        seat.update(scored=len(seat["scores"]), done=len(seat["scores"]) == self.of)
        self.tell()
        return 200, dict(ok=True, scored=seat["scored"], left=self.of - seat["scored"])


#: What the test reads off the page. `out` — what stands out of its place, in words; `turned` — Arabic phrases read from the left: their full stop then
#: stands before them.
EYE = r"""window.eye = {
  said: (el) => (el.getAttribute("aria-label") || el.innerText || el.placeholder || "").replace(/\s+/g, " ").trim().slice(0, 50),
  seen: (home) => [...document.querySelectorAll(`${home}, ${home} *`)].filter((el) => el.checkVisibility() && el.getBoundingClientRect().width),
  out(home) {
    const bad = [], box = (el) => el.getBoundingClientRect(), edge = box(document.querySelector(home));
    if (document.documentElement.scrollWidth > innerWidth) bad.push("the page is wider than the window");
    for (const el of eye.seen(home)) {
      const r = box(el);
      if (r.left < Math.max(edge.left, 0) - 1 || r.right > Math.min(edge.right, innerWidth) + 1) bad.push(`«${eye.said(el)}» goes out of the ${home} by ${Math.round(Math.max(edge.left - r.left, r.right - edge.right))} px`);
      if (el.clientWidth && el.scrollWidth > el.clientWidth + 2 && !el.matches("input, textarea, select")) bad.push(`the words of «${eye.said(el)}» go out of it`);
    }
    for (const line of eye.seen(home).filter((el) => el.matches(".nm-flex, .nm-court, .nm-jury, .nm-between, .nm-verdict > button, .nm-points, .nm-texts > div"))) {
      const parts = [...line.children].filter((el) => el.checkVisibility() && el.getBoundingClientRect().width);
      parts.forEach((one, at) => parts.slice(at + 1).forEach((other) => { const a = box(one), b = box(other);
        if (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1) bad.push(`«${eye.said(one)}» stands on «${eye.said(other)}»`); }));
    }
    return [...new Set(bad)];
  },
  /** Whether the words of `el` stand in one line. An Arabic phrase with a number has a box for each of the two there. */
  inOneLine: (el) => { const boxes = [...el.getClientRects()]; return Math.max(...boxes.map((one) => one.top)) < Math.min(...boxes.map((one) => one.bottom)); },
  raw: () => document.body.innerText.match(/\bnom[A-Z]\w+|\bjudges[A-Z]\w+|\{\w+[},]|undefined|NaN|\[object/g) ?? [],
  /** The judges' numbers whose figures changed places, or that stand on the name before them: the first figure of an Arabic number is its rightmost, wherever the
   *  line itself begins. */
  mixed: () => [...document.querySelectorAll(".nm-jury > span")].filter((one) => {
    const far = [...one.querySelectorAll("b")].at(-1), name = one.querySelector(".nm-muted") ?? one.querySelector("b"), figures = [...(far?.innerText ?? "").matchAll(/[\d\u0660-\u0669]+/g)];
    if (!figures.length || far === one.querySelector("b")) return false;
    const text = document.createTreeWalker(far, NodeFilter.SHOW_TEXT).nextNode();
    const at = ({ index, 0: figure }) => { const range = document.createRange(); range.setStart(text, index); range.setEnd(text, index + figure.length); return range.getBoundingClientRect(); };
    const [first, last] = [at(figures[0]), at(figures.at(-1))], box = name.getBoundingClientRect();
    return first.left < last.left - 1 || (Math.abs(first.top - box.top) < 6 && last.left < box.right - 1 && first.right > box.left + 1);
  }).map(eye.said),
  turned: (home) => eye.seen(home).filter((el) => [...el.childNodes].some((one) => one.nodeType === 3 && /[\u0600-\u06ff][^]*\.\s*$/.test(one.data)) && getComputedStyle(el).direction !== "rtl").map(eye.said),
};
window.copied = [];
Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (text) => { copied.push(text); } } });"""


class Umpire(Owner):
    """The owner of the category, with the mouse and the keys."""
    WINDOW = "#nomWindow"

    def __init__(self, chrome, server, court, shots):
        super().__init__(chrome, server, court)
        self.court, self.shots, self.problems = court, shots, []
        chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": EYE})

    def expect(self, what, got, want):
        if got != want:
            self.problems.append(f"{what}: {got!r}, expected {want!r}")

    def do(self, action, value=None, home=WINDOW):
        """A press with the mouse on the button of `action`."""
        self.click(f"{home} [data-do={action}]" + ("" if value is None else f'[data-value="{value}"]'))

    def key(self, key, code):
        text = {"text": {"Enter": "\r", " ": " "}[key]} if key in ("Enter", " ") else {}
        for kind in ("keyDown", "keyUp"):
            self.chrome.call("Input.dispatchKeyEvent", {"type": kind, "key": key, "code": "Space" if key == " " else key, "windowsVirtualKeyCode": code, **(text if kind == "keyDown" else {})})

    def shown(self, open_=True):
        self.wait(f"{'' if open_ else '!'}document.querySelector('{self.WINDOW}[open]')")

    def gone(self):
        """The window is closed, and what stood in it is away: the page clears it a moment later."""
        self.shown(False)
        self.wait(f"!document.querySelector('{self.WINDOW}').childElementCount")

    def shut_by_force(self):
        """The second Esc in a row shuts a window without asking the page. The password's one catches the key itself, and stands until its answer comes (#794)."""
        for _ in range(2):
            self.key("Escape", 27)

    def slow(self, way, silent=False):
        """The controller thinks over its next answer at `way`, and gives none there where it is `silent`: (it has the request, let it answer)."""
        usual, came, go = self.controller.said[way], threading.Event(), threading.Event()

        def thinks(asked):
            self.controller.said[way] = usual
            came.set()
            go.wait(20)
            return None if silent else usual(asked) if callable(usual) else usual

        self.controller.said[way] = thinks
        return came, go

    def leaves(self):
        """Whether the page goes when it is read anew. Chrome's own question comes up a moment later where it does not, and is answered with «stay»."""
        most, before = time.monotonic() + 10, self.read()
        self.chrome.call("Page.reload")
        while self.read() == before:
            assert time.monotonic() < most, "the page neither goes nor asks"
            try:
                self.chrome.call("Page.handleJavaScriptDialog", {"accept": False})
                return False
            except RuntimeError:
                time.sleep(.01)
        return True

    def asked_to_stay(self):
        """Whether Chrome asks before a page goes by itself, in a second. It is answered with «go»: nothing is read off a page this question stands over."""
        most = time.monotonic() + 1
        while time.monotonic() < most:
            try:
                self.chrome.call("Page.handleJavaScriptDialog", {"accept": True})
                return True
            except RuntimeError:
                time.sleep(.02)
        return False

    def says(self, words, home=WINDOW):
        """Until `words` are read in `home`: a press asks the controller first."""
        self.wait(f"document.querySelector('{home}')?.innerText.replace(/\\s+/g,' ').includes({json.dumps(words)})")

    def unlock(self):
        self.window_is(True)
        self.type("password", self.WORDS)
        self.click(f"{self.BOX} [data-do=unlock]")
        self.window_is(False)

    def write(self, name, words):
        """`words` typed into the field `name` of the window by the keyboard."""
        self.chrome.eval(f"document.querySelector('{self.WINDOW} [name={name}]').focus()")
        self.chrome.call("Input.insertText", {"text": words})

    def disabled(self, action):
        return self.chrome.eval(f"document.querySelector('{self.WINDOW} [data-do={action}]').disabled")

    def row(self):
        self.click("[data-do=open][data-value=tale]")
        self.wait("document.querySelector('.nm-detail')")

    def lines(self, selector):
        return self.chrome.eval(f"[...document.querySelectorAll('{selector}')].map(one=>one.innerText.replace(/\\s+/g,' ').trim())")

    # ---- the eye
    WIDTHS = ((340, 700), (660, 800), (930, 900), (1440, 900))

    def eye(self, languages=LANGUAGES):
        for language in languages:
            self.language_ = language
            for self.width, height in self.WIDTHS:
                self.window(self.width, height)
                self.states()
            self.width = 421
            self.window(self.width, 800)
            self.court.begin()
            self.court.opened(0, 1, 2)
            self.points()
            print("the judges' panel and windows", language, "OK" if not self.problems else "LOOKED AT")

    def look(self, name, home="main"):
        """What is wrong with what stands on the screen now, and its picture."""
        where = f"{self.language_}, {self.width} px, {name}"
        self.expect(where, self.chrome.eval(f"eye.out({json.dumps(home)})"), [])
        self.expect(f"{where}: names of keys and holes", self.chrome.eval("eye.raw()"), [])
        # The toast of every page is read from the left: it is no part of this one.
        if self.language_ == "ar" and home != "#toast":
            self.expect(f"{where}: read from the left", self.chrome.eval(f"eye.turned({json.dumps('.nm-court' if home == 'main' else home)})"), [])
            self.expect(f"{where}: a number whose figures changed places", self.chrome.eval("eye.mixed()"), [])
        if self.shots:
            self.shots.joinpath(f"{name}-{self.language_}-{self.width}.png").write_bytes(base64.b64decode(self.chrome.call("Page.captureScreenshot")["data"]))

    def visit(self):
        self.open(self.language_)
        self.row()

    def points(self):
        """The rows of a category whose names are open: the judges' mean under the name of the best one, in the row that is shut, and in the column «Solved»."""
        self.open(self.language_)
        self.look("8-shut")
        self.row()
        self.look("8-open")
        self.expect(f"{self.language_}, {self.width} px: a number of points and its word stand in one line, and no wider than their place", self.chrome.eval(
            "[...document.querySelectorAll('.nm-lead bdi[title], .nm-score b bdi')].filter(one=>!eye.inOneLine(one)||one.parentElement.closest('span').scrollWidth>one.parentElement.closest('span').clientWidth+1).map(eye.said)"), [])

    def states(self):
        court, window = self.court, self.WINDOW
        court.begin(lost=2)
        self.visit()
        self.look("1-waiting")
        court.begin()
        self.visit()
        self.do("judge", home="main")
        self.shown()
        for name in ("Green", "Amber"):
            self.do("seat", name)
        self.do("own")
        self.write("other", "An agent with a name of its own")
        self.look("2-who", window)
        self.click(f"{window} [data-do=deal]")
        self.unlock()
        self.wait(f"document.querySelector('{window} [name=judgeText]')")
        self.look("3-texts", window)
        self.do("close")
        self.wait(f"document.querySelector('{window} [data-do=leave]')")
        self.look("3-texts-left", window)
        self.do("leave")
        self.shown(False)
        court.given_to("Ada", "Ben", own=True)
        court.agents(10, 3, 0)
        self.visit()
        self.look("4-at-work")
        self.do("revoke", home="main")
        self.wait(f"document.querySelector('{window} [data-do=revoke]')")
        self.look("4-revoke", window)
        self.do("close")
        self.do("finish", home="main")
        self.wait(f"document.querySelector('{window} [data-do=finish]')")
        self.look("4-finish", window)
        self.do("close")
        self.do("seat", home="main")
        self.unlock()
        self.wait(f"document.querySelector('{window} [data-do=point]')")
        for no in range(2):
            self.do("point", 8)
            self.wait(f"document.querySelector('{window} [data-t=nom-seat-at]').innerText.match(/\\d+|[٠-٩]+/g)?.length")
        self.look("5-mine", window)
        self.do("close")
        court.given_to("Ada", "Ben", "Cyd")
        court.agents(10, 3, 0)
        court.marks(birch="timeout")
        self.closed("5-closed", "judgesWorking")
        court.agents(10, 10, 10)
        self.closed("6-closed", "judgesDone")
        court.marked = {}
        court.tell()
        self.visit()
        self.look("6-done")
        court.broken = ("Ben",)
        self.do("names", home="main")
        self.unlock()
        self.wait(f"document.querySelector('{window} [data-do=peek]')")
        self.click(f"{window} .nm-verdict:nth-child(5) [data-do=peek]")
        self.look("7-names", window)
        court.broken = ()
        self.do("close")
        self.shown(False)
        # Four answers lose their scores where everything is judged anew: the window that offers it says so.
        court.stripped = 4
        court.tell()
        self.points()
        self.click(".nm-score .nm-active button")
        self.look("8-open-mark")
        self.turn("tasks")
        self.click(f"main [data-do=task][data-value={court.TASK}]")
        self.look("8-open-task")
        for action in ("rejudge", "addjudge"):
            self.click(f"[data-do={action}]")
            self.shown()
            self.look(f"9-{action}", window)
            self.do("close")
        court.given_to("Cyd", kind="again")
        self.visit()
        self.look("10-anew")
        court.opened(0, 1)
        court.given_to("Cyd", kind="more")
        self.visit()
        self.look("11-one-more")

    def closed(self, name, key):
        """A mark put in the middle of a round, its task and the refusal of an undo."""
        self.visit()
        self.click(".nm-score .nm-active button")
        self.look(name)
        self.turn("tasks")
        self.click(f"main [data-do=task][data-value={self.court.TASK}]")
        self.look(f"{name}-task")
        self.turn("results")
        self.do("undo", home="main")
        self.wait("document.querySelector('#toast.show')")
        self.look(f"{name}-undo", "#toast")
        said = self.text("#toast")
        self.expect(f"{self.language_}, {self.width} px, {key}: the category is named", "Tales" in said and key not in said, True)

    # ---- the hand
    def hand(self):
        self.language_ = "ru"
        self.window(1440)
        for walk in (self.choose, self.texts, self.seat, self.late, self.behind, self.another, self.older, self.without, self.forgotten, self.by_itself, self.both_at_work, self.in_the_middle, self.names_open,
                     self.by_the_mean, self.once_more, self.look_on):
            walk()

    def choose(self):
        court = self.court
        court.begin(password=None)
        self.open("ru")
        self.expect("the row that waits", self.text("[data-t-id=tale] .nm-head [data-t=nom-waits]"), "8 ответов ждут судей")
        self.expect("under the heading", self.lines("[data-t=nom-judges-summary]"), ["Tales · 8 ответов ждут судей Выбрать судей…"])
        # The list of the agents does not come: no names would read as no agents, so the window says it.
        known = self.controller.said.pop("/api/auth/agents")
        self.do("judge", home="[data-t=nom-judges-summary]")
        self.wait("document.querySelector('.nm-agents')?.innerText")
        self.expect("without the list", self.lines(".nm-seats button"), ["Я сам"])
        self.controller.said["/api/auth/agents"] = known
        self.do("close")
        self.gone()
        self.do("judge", home="[data-t=nom-judges-summary]")
        self.shown()
        self.expect("nobody is chosen", (self.text(".nm-chosen"), self.disabled("deal")), ("никто не выбран", True))
        # The window stands before the list of the agents has come.
        self.says("Green", home=".nm-seats")
        self.expect("the agents the caravan knows", self.lines(".nm-seats button"), ["Green", "Amber", "Grey", "Я сам"])
        self.do("seat", "Green")
        self.do("seat", "Amber")
        self.do("seat", "Amber")
        self.write("other", "Ada")
        self.key("Enter", 13)
        self.wait("document.querySelector('.nm-chosen').innerText==='2'")
        self.write("other", "Ada")
        self.key("Enter", 13)
        self.wait("document.querySelector('.nm-chosen').innerText==='3'")
        self.do("own")
        self.expect("who judges", self.chrome.eval("[...document.querySelectorAll('.nm-seats [aria-pressed=true]')].map(one=>one.innerText)"), ["Green", "Ada × 2", "Я сам"])
        self.expect("the press", self.text(f"{self.WINDOW} [data-do=deal]"), "Сделать тексты")
        self.do("deal")
        # No password yet: it is made up first, and the choice stays.
        self.window_is(True)
        self.type("one", self.WORDS)
        self.type("two", self.WORDS)
        self.click(f"{self.BOX} [data-do=save]")
        self.wait(f"document.querySelector('{self.WINDOW} [name=judgeText]')")
        self.expect("what was ordered", court.given, [dict(nomination="tale", kind="waiting", judges=["Green", "Ada", "Ada"], own=True, language="ru", password=self.WORDS)])
        print("judges are chosen by the mouse and by name OK")

    def texts(self):
        self.expect("a text for each", self.lines(".nm-texts b"), ["Green", "Ada · 1", "Ada · 2"])
        self.do("copyText", 1)
        self.wait("copied.length===1")
        self.expect("the text of the second", self.chrome.eval("[copied[0].endsWith('judge-made-up-1'), document.querySelector('[name=judgeText]').value===copied[0]]"), [True, True])
        for time_ in ("the first time", "once more"):
            self.shut_by_force()
            self.wait(f"document.querySelector('{self.WINDOW} [data-do=stay]')")
            self.expect(f"the window stands against two Esc in a row, {time_}", self.chrome.eval(f"!!document.querySelector('{self.WINDOW}[open] [name=judgeText]')"), True)
        self.expect("the page asks before it is read anew", self.leaves(), False)
        self.expect("which are not copied", self.text(".nm-foot [role=status]"), "Не скопированы тексты: Green, Ada · 2. Второй раз страница их не покажет.")
        self.expect("the keyboard stands on the way back", self.chrome.eval("document.activeElement.dataset.do"), "stay")
        self.key("Enter", 13)
        for at in (0, 2):
            self.do("copyText", at)
        self.wait("copied.length===3")
        self.key("Escape", 27)
        self.gone()
        self.expect("the key is nowhere on the page", self.chrome.eval("document.documentElement.outerHTML.includes('judge-made-up')||JSON.stringify([{...localStorage},{...sessionStorage}]).includes('judge-made-up')"), False)
        self.expect("a page that holds no key asks nothing", self.leaves(), True)
        print("each text is copied, and one that was not is asked about, whatever shuts the window OK")

    def another(self):
        """A window that asks before it goes does not keep the page once another account looks at it."""
        court, who = self.court, "/api/auth/me"
        court.begin()
        self.open("ru")
        self.row()
        self.do("judge", home="main")
        self.says("Green", home=".nm-seats")
        self.do("seat", "Green")
        self.do("deal")
        self.unlock()
        self.wait(f"document.querySelector('{self.WINDOW}[open] [name=judgeText]')")
        me = self.controller.said[who]
        self.controller.said[who] = {**me, "user": "Another"}
        self.back()
        self.expect("nobody is asked to stay", self.asked_to_stay(), False)
        self.anew("document.body.dataset.tState==='ready' && document.getElementById('userChipName').textContent==='Another'")
        self.expect("nothing of the first account's is left", self.chrome.eval("document.documentElement.outerHTML.includes('judge-made-up')"), False)
        self.controller.said[who] = me
        print("no window keeps the page of another account OK")

    def seat(self):
        court = self.court
        court.agents(10, 4, 0)
        self.open("ru")
        self.row()
        self.expect("how far they are", self.lines("[data-t=nom-judges] .nm-jury > span"), ["Green Star 6 10 из 10", "Ada Number 5 4 из 10", "Ada Tale 5 0 из 10", "Я сам 0 из 10"])
        self.says("Судьи работают, закончили 1 из 4. Имена и оценки закрыты, пока не закончат все.", "[data-t=nom-judges]")
        self.expect("no name can be opened yet", self.chrome.eval("!!document.querySelector('main [data-do=names]')"), False)
        self.do("seat", home="main")
        self.window_is(True)
        self.click(f"{self.BOX} [data-do=forgot]")
        self.says("Пропадут тексты 8 ответов. Отметки и счёт останутся. Для новых ответов придумаете другой пароль. Оценки судей, которые ещё не открыли, пропадут. "
                  "Ответы, которые ждут судей, модели дадут заново.", self.BOX)
        self.click(f"{self.BOX} [data-do=close]")
        self.window_is(False)
        self.do("seat", home="main")
        self.unlock()
        self.says("Ответ 1 из 10.")
        self.expect("the eleven points", self.lines(".nm-point"), [str(n) for n in range(11)])
        self.do("point", 7)
        self.says("Ответ 2 из 10.")
        self.chrome.eval(f"document.querySelector('{self.WINDOW} [data-do=point][data-value=\"3\"]').focus()")
        self.key("Enter", 13)
        self.says("Ответ 3 из 10.")
        self.says("пропущено 1 204 знака")
        self.do("prev")
        self.says("Ответ 2 из 10.")
        self.expect("the score given is marked", self.lines(".nm-point[aria-pressed=true]"), ["3"])
        self.do("close")
        self.gone()
        self.says("Я сам 2 из 10", "[data-t=nom-judges]")
        self.open("ru")
        self.row()
        self.do("seat", home="main")
        self.unlock()
        self.says("Ответ 3 из 10.")
        for no in range(3, court.of + 1):
            self.do("point", 5)
            if no < court.of:
                self.says(f"Ответ {no + 1} из 10.")
        self.shown(False)
        self.expect("the owner is done", self.lines("[data-t=nom-judges] .nm-jury > span")[3], "Я сам 10 из 10")
        self.expect("and has no turn any more", self.chrome.eval("!!document.querySelector('main [data-do=seat]')"), False)
        print("the owner scores, stops and goes on OK")

    def late(self):
        """A window is shut while its request is on the way. The keys are told in that answer alone, so the texts come all the same, with their buttons and their question. The password's window
        is not shut by it. A score is kept, and no window comes back for it."""
        court = self.court
        court.begin()
        self.open("ru")
        self.row()
        # The first window that waits is the password's. It stands, so the tab remembers the password, and the windows that wait then are the judges' own.
        for count, (agent, asked, shut) in enumerate((("Green", True, True), ("Amber", False, False), ("Grey", False, True)), 1):
            self.do("judge", home="main")
            self.says(agent, home=".nm-seats")
            self.do("seat", agent)
            came, go = self.slow("POST /api/nominations/judges/give")
            self.do("deal")
            if asked:
                self.window_is(True)
                self.type("password", self.WORDS)
                self.key("Enter", 13)
            assert came.wait(20), "no texts were asked for"
            if shut:
                self.shut_by_force()
                if asked:
                    self.chrome.eval("new Promise(done=>setTimeout(()=>requestAnimationFrame(()=>done(true)),50))")
                    self.expect("the password's window stands", self.chrome.eval(f"!!document.querySelector('{self.BOX}[open] input')"), True)
                else:
                    self.gone()
            go.set()
            self.wait(f"document.querySelector('{self.WINDOW}[open] [name=judgeText]')")
            self.do("close")
            self.do("stay")
            self.do("copyText", 0)
            self.wait(f"copied.length==={count}")
            self.do("close")
            self.gone()
            self.do("revoke", home="main")
            self.wait("document.querySelector('main [data-do=judge]')")
        court.given_to("Ada", own=True)
        self.open("ru")
        self.row()
        self.do("seat", home="main")
        self.unlock()
        self.says("Ответ 1 из 10.")
        came, go = self.slow("POST /api/nominations/judges/score")
        self.do("point", 7)
        assert came.wait(20), "no score was sent"
        self.shut_by_force()
        self.gone()
        go.set()
        self.says("Я сам 1 из 10", "[data-t=nom-judges]")
        self.expect("a window that was shut stays shut", self.chrome.eval(f"!!document.querySelector('{self.WINDOW}[open]')"), False)
        print("the texts come though their window was shut, and a score brings none back OK")

    def behind(self):
        """The page reads itself behind the texts, however long that takes. The window takes every press meanwhile, is the same once the page has read itself, and stands where it could not."""
        court, asks = self.court, f"document.querySelector('{self.WINDOW} [data-do=leave]')"
        for silent in (False, True):
            court.begin()
            self.open("ru")
            self.row()
            self.do("judge", home="main")
            self.says("Green", home=".nm-seats")
            for name in ("Green", "Amber"):
                self.do("seat", name)
            came, go = self.slow("/api/nominations", silent)
            self.do("deal")
            self.unlock()
            self.wait(f"document.querySelector('{self.WINDOW}[open] [name=judgeText]')")
            assert came.wait(20), "the page does not read itself"
            self.do("close")
            self.wait(asks)
            self.do("stay")
            self.do("copyText", 1)
            self.wait("copied.length===1")
            stood = self.chrome.eval(f"document.querySelector('{self.WINDOW}').innerHTML")
            go.set()
            if silent:
                self.wait("document.querySelector('#toast.show')")
            else:
                self.says("Судьи работают, закончили 0 из 2.", "[data-t=nom-judges]")
            self.expect("the window is as it was", self.chrome.eval(f"document.querySelector('{self.WINDOW}[open]')?.innerHTML") == stood, True)
            self.do("close")
            self.wait(asks)
            self.do("leave")
            self.gone()
        print("the window of the texts does not wait for the page OK")

    def older(self):
        """The page was read a while ago, and judges were done since. Nothing is taken away by what it showed then."""
        court = self.court
        court.begin()
        court.given_to("Ada", "Ben", "Cyd")
        court.agents(3, 0, 0)
        self.open("ru")
        self.row()
        court.agents(10, 4, 0)
        before = len(self.controller.asked)
        self.do("revoke", home="main")
        self.says("1 судья уже закончил. Эти оценки пропадут")
        self.expect("the page is read before the question, and nothing is asked to be taken back", self.asks(before), ["/api/nominations"])
        court.agents(10, 10, 0)
        self.do("revoke")
        self.says("2 судьи уже закончили. Эти оценки пропадут")
        self.says("За это время закончил ещё один судья. Ничего не изменено, оценки целы.")
        self.expect("the round goes on", [judge["scored"] for judge in court.round["judges"]], [10, 10, 0])
        court.round = None
        court.tell()
        self.do("revoke")
        self.gone()
        self.expect("somebody else took the keys back", self.text("[data-t-id=tale] .nm-head [data-t=nom-waits]"), "8 ответов ждут судей")
        court.given_to("Ada", "Ben", "Cyd")
        court.agents(10, 4, 0)
        self.open("ru")
        self.row()
        court.agents(10, 10, 10)
        before = len(self.controller.asked)
        self.do("finish", home="main")
        self.says("Судьи закончили", "[data-t=nom-judges]")
        # The answer is waited for, and not the request alone: one that comes later would leave out the judges of the next walk.
        self.says("Судейства здесь сейчас нет: оно закончено, или ключи отозваны.", "#toast")
        self.expect("the page is read, and there is no round to end", self.asks(before), ["/api/nominations"])
        self.expect("nobody is left out", self.left_out(), [None] * 3)
        print("a page that is older than the judges' work takes nothing away OK")

    def left_out(self):
        return [judge.get("out") for judge in self.court.round["judges"]]

    def without(self):
        """«Finish without the rest» asks first: who is not done, and how many scores of each go. What the judges did under the open window is asked about anew."""
        court = self.court
        court.begin()
        court.given_to("Ada", "Ben", "Cyd")
        court.agents(10, 4, 0)
        self.open("ru")
        self.row()
        before = len(self.controller.asked)
        self.do("finish", home="main")
        self.says("Закончить без остальных? × Эти судьи ещё не закончили, и их оценки пропадут. Ben Number 5 4 оценки Cyd Tale 5 0 оценок Закончить без остальных Отмена")
        self.do("close")
        self.gone()
        self.expect("«Cancel» asks the caravan for nothing", (self.asks(before), self.left_out()), (["/api/nominations"], [None] * 3))
        self.expect("and gives the keyboard back to the button", self.chrome.eval("document.activeElement.dataset.do"), "finish")
        self.key("Enter", 13)
        self.says("Ben Number 5 4 оценки")
        court.agents(10, 10, 1)
        self.do("finish")
        self.says("Этот судья ещё не закончил, и его оценки пропадут. Cyd Tale 5 1 оценка Закончить без остальных")
        self.says("За это время закончил ещё один судья. Ничего не изменено, оценки целы.")
        self.expect("a judge that was done under the window is no reason to leave out another", self.left_out(), [None] * 3)
        self.do("finish")
        self.gone()
        self.says("Судьи закончили", "[data-t=nom-judges]")
        self.expect("who is not done is left out", self.left_out(), [None, None, True])
        # The last one is done under the window: there is nobody to ask about, and nobody is left out.
        court.given_to("Ada", "Ben", "Cyd")
        court.agents(10, 10, 9)
        self.open("ru")
        self.row()
        self.do("finish", home="main")
        self.says("Cyd Tale 5 9 оценок")
        court.agents(10, 10, 10)
        self.do("finish")
        self.gone()
        self.says("Судьи закончили", "[data-t=nom-judges]")
        self.says("Судейства здесь сейчас нет: оно закончено, или ключи отозваны.", "#toast")
        self.expect("nobody is left out of a round that is over", self.left_out(), [None] * 3)
        print("a round ends without the rest by a question that says who they are OK")

    def forgotten(self):
        """The question was left open. The keys were over meanwhile, or another window has given a new round: the first press says so, the question goes, and no score does."""
        court = self.court
        court.begin()
        for action, question in (("finish", "Закончить без остальных?"), ("revoke", "Отозвать ключи?")):
            for new, said in ((False, "Судейства здесь сейчас нет: оно закончено, или ключи отозваны."), (True, "За это время здесь началось новое судейство. Ничего не изменено.")):
                court.given_to("Ada", "Ben", "Cyd")
                court.agents(10, 4, 0)
                self.open("ru")
                self.row()
                self.do(action, home="main")
                self.says(question)
                if new:
                    court.given_to("Green", "Amber")
                    court.round["until"] += 60
                    court.agents(10, 1)
                else:
                    court.NOW = court.round["until"]
                    court.tell()
                scored = [judge["scored"] for judge in court.round["judges"]]
                self.do(action)
                self.gone()
                self.says(said, "#toast")
                self.expect("nobody is left out, and every score is there", (self.left_out(), [judge["scored"] for judge in court.round["judges"]]), ([None] * len(scored), scored))
                court.NOW = type(court).NOW
        print("a forgotten question ends no round but its own OK")

    def by_itself(self):
        """While judges are at work the page reads itself, 50 times sooner here than for a person: a test does not wait for 15 s."""
        court = self.court
        sooner = "const usual = setTimeout; window.setTimeout = (run, ms, ...rest) => usual(run, ms === 15000 ? 300 : ms, ...rest);"
        sooner = self.chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": sooner})["identifier"]
        court.begin()
        court.given_to("Ada", "Ben")
        court.agents(3, 0)
        self.open("ru")
        self.row()
        top = "document.querySelector('.nm-row').getBoundingClientRect().top + scrollY"
        stood = self.chrome.eval(top)
        self.chrome.eval("document.querySelector('.nm-court').before = true")
        self.reads(2)
        self.expect("nothing has changed, and nothing is drawn anew", self.chrome.eval("document.querySelector('.nm-court').before"), True)
        court.agents(10, 0)
        self.says("Судьи работают, закончили 1 из 2.", "[data-t=nom-judges]")
        self.do("revoke", home="main")
        self.says("1 судья уже закончил.")
        self.expect("a page behind a window reads nothing", self.reading(), 0)
        self.do("close")
        self.gone()
        self.reads(1)
        self.chrome.eval("Object.defineProperty(document, 'hidden', { configurable: true, get: () => window.away }); window.away = true")
        self.expect("a page nobody sees reads nothing", self.reading(), 0)
        court.agents(10, 10)
        self.chrome.eval("window.away = false; document.dispatchEvent(new Event('visibilitychange'))")
        self.says("Судьи закончили", "[data-t=nom-judges]")
        self.expect("the button that comes by itself moves no row", self.chrome.eval(top), stood)
        self.expect("a round that is over is read no more", self.reading(), 0)
        self.chrome.call("Page.removeScriptToEvaluateOnNewDocument", {"identifier": sooner})
        print("the page reads itself while judges are at work OK")

    def both_at_work(self):
        """A check of the models runs beside the judges. Each strip says its own, no row moves when the judges end, and the strip of the check goes with its last answer (#784)."""
        court, looked = self.court, "document.dispatchEvent(new Event('visibilitychange'))"
        court.begin()
        court.given_to("Ada", "Ben")
        court.agents(3, 0)
        check = court.fleet.check("running", participant="amber", nomination="tale", done=1, total=6, step=dict(at=2, of=6), offers={person: dict(seconds=15) for person in PEOPLE})
        try:
            self.open("ru")
            self.says("задание 2 из 6", ".nm-progress")
            self.says("Судьи работают, закончили 0 из 2", "[data-t=nom-judges-summary]")
            top = "document.querySelector('.nm-row').getBoundingClientRect().top + scrollY"
            stood = self.chrome.eval(top)
            court.agents(10, 10)
            self.chrome.eval(looked)
            self.says("Судьи закончили", "[data-t=nom-judges-summary]")
            self.says("задание 2 из 6", ".nm-progress")
            self.expect("the judges end beside a check, and no row moves", self.chrome.eval(top), stood)
            check.update(state="done", done=6, left=None)
            self.chrome.eval(looked)
            self.wait("!document.querySelector('.nm-progress')")
            self.says("Судьи закончили", "[data-t=nom-judges-summary]")
        finally:
            del court.data["check"]
        print("a check and the judges at one time OK")

    def in_the_middle(self):
        """Marks are put in the middle of a round: its texts are closed whatever the mark, on a page that had them open too, and an undo says why it waits."""
        court, shut = self.court, "Ответ закрыт, пока судьи не закончат"
        court.begin()
        court.marks(birch="timeout", heath="no")
        self.open("ru")
        self.row()
        self.click(".nm-score[data-t-id=birch] .nm-active button")
        self.turn("tasks")
        self.click(f"main [data-do=task][data-value={court.TASK}]")
        self.do("answers", home="main")
        self.unlock()
        self.wait("document.querySelectorAll('.nm-answer').length===2")
        self.turn("results")
        self.wait("document.querySelectorAll('.nm-answer').length===1")
        court.given_to("Ada", "Ben")
        court.agents(3, 0)
        self.chrome.eval("document.dispatchEvent(new Event('visibilitychange'))")
        self.says("Судьи работают, закончили 0 из 2.", "[data-t=nom-judges]")
        self.says(shut, "[data-t=nom-mark-detail]")
        asked = lambda: self.chrome.eval("[document.querySelectorAll('.nm-answer').length, document.querySelectorAll('main [data-do=answer], main [data-do=answers]').length]")
        for part, where in (("tasks", "the task"), ("results", "the mark")):
            self.turn(part)
            self.expect(f"no text and no button under {where}", asked(), [0, 0])
            self.expect(f"the words stand once under {where}", self.chrome.eval(f"document.querySelector('main').innerText.split({json.dumps(shut)}).length - 1"), 1)
        self.expect("whose marks they are", self.chrome.eval("[...document.querySelectorAll('.nm-history bdi')].at(-1).innerText"), "Записаны результаты · участников 2 · заданий 1")
        self.do("undo", home="main")
        self.says("Номинацию «Tales» сейчас оценивают судьи, отменить нельзя. Отзовите их ключи, тогда можно.", "#toast")
        court.agents(10, 10)
        self.open("ru")
        self.row()
        self.do("undo", home="main")
        self.says("Судьи номинации «Tales» закончили, имена ещё закрыты. Пока они закрыты, отменить нельзя.", "#toast")
        court.opened(0, 1)
        self.open("ru")
        self.row()
        self.click(".nm-score[data-t-id=birch] .nm-active button")
        self.do("answer", home="main")
        self.unlock()
        self.says("Two of six are dark.", "[data-t=nom-mark-detail]")
        court.begin()
        print("the texts of a round are closed whatever the mark, and an undo waits OK")

    def read(self):
        """How many times the caravan was asked for the page."""
        return sum((kind, path) == ("GET", "/api/nominations") for _, kind, path in self.controller.asked)

    def asks(self, since):
        """What of the categories the page has asked the caravan for since its question number `since`."""
        return [path for _, _, path in self.controller.asked[since:] if path.startswith("/api/nominations")]

    def reads(self, count):
        """Until the page has read itself `count` times more."""
        most, before = time.monotonic() + 10, self.read()
        while self.read() < before + count:
            assert time.monotonic() < most, "the page does not read itself"
            time.sleep(.02)

    def reading(self):
        """How many times the page reads itself in three turns of its timer. One that is on its way already is not counted."""
        time.sleep(.4)
        before = self.read()
        time.sleep(1)
        return self.read() - before

    def names_open(self):
        court = self.court
        court.given_to("Ada", "Ben", "Cyd")
        court.agents(10, 10, 10)
        self.open("ru")
        self.expect("the row of a round that is over", self.text("[data-t-id=tale] .nm-head [data-t=nom-waits]"), "Судьи закончили")
        self.do("names", home="main")
        self.unlock()
        self.wait(f"document.querySelector('{self.WINDOW} [data-do=peek]')")
        self.expect("the means of the trial", self.lines(f"{self.WINDOW} .nm-verdict > button > .nm-end"), ["8,7", "8", "8", "7", "6,3", "4,7", "3", "1", "4", "2"])
        self.expect("the answers stand as the rows do: of two that read alike the faster is first", self.chrome.eval(f"[...document.querySelectorAll('{self.WINDOW} [data-do=peek]')].map(one=>one.dataset.value.split('/')[1])"),
                    ["amber", "cedar", "birch", "dune", "ember", "fjord", "grove", "heath", "spoiled", "spoiled"])
        self.expect("the bars are green, as a score of one's own is", self.chrome.eval(f"[...new Set([...document.querySelectorAll('{self.WINDOW} .nm-flat > span')].map(one=>getComputedStyle(one).backgroundColor))]"
                    ".map(said=>{const [red,green,blue]=said.match(/[\\d.]+/g).map(Number);return green>red&&green>blue})"), [True])
        self.expect("who is solved", self.chrome.eval(f"[...document.querySelectorAll('{self.WINDOW} .nm-verdict strong')].map(one=>one.className)"), ["nm-yes"] * 4 + ["nm-no"] * 6)
        self.expect("what was done to the spoiled answers, one by a word and one by its number", self.lines(f"{self.WINDOW} h3 ~ .nm-verdicts .nm-verdict > button > span:nth-child(2)"), ["Two words of <another> tale are put in", "Испорченный ответ 2"])
        self.expect("where they parted", [("судьи разошлись" in said) for said in self.lines(f"{self.WINDOW} .nm-verdict > button")], [False] * 4 + [True] + [False] * 5)
        self.says("Среднее 3 судей, от 0 до 10. Засчитано, если не ниже 7.")
        self.do("peek", f"{court.TASK}/ember")
        self.expect("a reason is no markup", self.chrome.eval("[document.querySelector('.nm-whys').innerText.includes('<b>nothing</b>'), document.querySelectorAll('.nm-whys').length]"), [True, 1])
        self.expect("the keyboard stays on the row", self.chrome.eval("[document.activeElement.dataset.value, document.activeElement.getAttribute('aria-expanded')]"), [f"{court.TASK}/ember", "true"])
        self.key(" ", 32)
        self.wait("!document.querySelector('.nm-whys')")
        self.do("close")
        self.shown(False)
        self.row()
        self.expect("what each judge gave the first", self.lines("[data-t-id=amber] [data-t=nom-judges-said] > span"), ["Ada Star 6 8", "Ben Number 5 9", "Cyd Tale 5 9"])
        self.click(".nm-score[data-t-id=amber] .nm-active button")
        self.says("засчитано, среднее 8,7 из 10", "[data-t=nom-mark-detail]")
        print("the names are open with the numbers of the trial OK")

    def by_the_mean(self):
        """The rows of a judged category go by the solved, the judges' mean and the time, and say the mean where any other says how many are solved."""
        self.expect("the best one with its points", " ".join(self.text("[data-t-id=tale] [data-t=nom-best]").split()), "Zorblax Uncensored 8,7 балла")
        said = lambda: self.chrome.eval("[...document.querySelectorAll('[data-t-id=tale] [data-t=nom-score]')].map(one=>[one.dataset.tId, one.querySelector('b bdi')?.innerText ?? ''])")
        self.expect("the rows", said(), [["amber", "8,7 балла"], ["cedar", "8 баллов"], ["birch", "8 баллов"], ["dune", "7 баллов"], ["ember", "6,3 балла"], ["fjord", "4,7 балла"], ["grove", "3 балла"],
                                         ["heath", "1 балл"]])
        hint = "Решено заданий: 1 из 1. Среднее судей: 8,7 из 10."
        self.expect("what the number says under the mouse", self.chrome.eval("[...document.querySelectorAll('[data-t-id=tale] [data-t=nom-best] bdi[title], [data-t-id=amber] b bdi')].map(one=>one.title)"), [hint] * 2)
        # The number lies over the button that opens the row: a press on it is a press on the row.
        for shut in (True, False):
            self.click("[data-t-id=tale] .nm-head bdi[title]")
            self.wait(f"{'!' if shut else ''}document.querySelector('.nm-detail')")
        self.click("[data-do=open][data-value=all]")
        self.wait("document.querySelector('[data-t-id=all] .nm-detail')")
        self.expect("the overall row counts the solved and goes by the time", self.chrome.eval("[document.querySelector('[data-t-id=all] [data-t=nom-best]').innerText.replace(/\\s+/g,' ').trim(), "
                    "[...document.querySelectorAll('[data-t-id=all] [data-t=nom-score]')].map(one=>one.dataset.tId).slice(0,4), document.querySelector('[data-t-id=all]').innerText.includes('балл')]"),
                    ["Quillon Air и ещё 3 1 из 1", ["dune", "amber", "cedar", "birch"], False])
        self.row()
        print("the rows go by the judges' mean OK")

    def once_more(self):
        self.click("[data-do=addjudge]")
        self.shown()
        self.says("Имена останутся открыты.")
        self.expect("who judged before is there to press", "Ada" in self.lines(".nm-seats button"), True)
        self.do("seat", "Ada")
        self.expect("one text", self.text(f"{self.WINDOW} [data-do=deal]"), "Сделать текст")
        self.key("Escape", 27)
        self.shown(False)
        self.click("[data-do=rejudge]")
        self.says("Имена закроются снова. Старые оценки заменятся, когда новые судьи закончат. Сделать")
        self.do("close")
        self.gone()
        self.court.stripped = 4
        self.court.tell()
        self.open("ru")
        self.row()
        self.click("[data-do=rejudge]")
        self.says("Имена закроются снова. Старые оценки заменятся, когда новые судьи закончат. Ещё у 4 ответов оценки пропадут: их текста нет или участник скрыт.")
        self.do("own")
        self.expect("the owner alone needs no text", self.text(f"{self.WINDOW} [data-do=deal]"), "Начать")
        self.do("deal")
        self.unlock()
        self.says("Ответ 1 из 10.")
        self.expect("the kind of the round", self.court.given[-1]["kind"], "again")
        self.do("close")
        self.expect("the names are shut again", self.chrome.eval("!!document.querySelector('[data-t=nom-judges-said], main [data-do=names]')"), False)
        self.do("revoke", home="main")
        self.wait("document.querySelector('[data-t=nom-judges-said]')")
        print("one judge more, everything anew, and the round taken back OK")

    def look_on(self):
        court, me = self.court, self.controller.said["/api/auth/me"]
        me["role"] = "viewer"
        try:
            court.begin()
            court.given_to("Ada", "Ben")
            court.agents(10, 0)
            court.viewer()
            self.open("ru")
            self.row()
            self.says("Судьи работают, закончили 1 из 2.", "[data-t=nom-judges]")
            self.expect("who judges is not told", self.chrome.eval("/Ada|Ben/.test(document.querySelector('main').innerText)"), False)
            self.expect("and nothing is to press", self.chrome.eval("!!document.querySelector('main :is([data-do=judge],[data-do=seat],[data-do=finish],[data-do=revoke],[data-do=names])')"), False)
            court.opened(0, 1, 2)
            court.viewer()
            self.open("ru")
            self.row()
            self.expect("a viewer sees the scores", self.lines("[data-t-id=amber] [data-t=nom-judges-said] > span"), ["Ada Star 6 8", "Ben Number 5 9", "Cyd Tale 5 9"])
            self.expect("and no way to the reasons", self.chrome.eval("!!document.querySelector('main [data-do=names]')"), False)
        finally:
            me["role"] = "admin"
        print("a viewer looks on OK")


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
    court = Court()
    server = PageController("benchmarks", court.fleet.said)
    chrome = Chrome(binary)
    try:
        umpire = Umpire(chrome, server, court, asked.shots)
        if asked.only != "eye":
            umpire.hand()
        if asked.only != "hand":
            umpire.eye(asked.languages)
    finally:
        chrome.close()
        server.shutdown()
    if umpire.problems:
        print(f"the judges in Chrome: FAILED ({len(umpire.problems)})", *umpire.problems, sep="\n  - ")
        raise SystemExit(1)
    print("the judges in Chrome OK")
