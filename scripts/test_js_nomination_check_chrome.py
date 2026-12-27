#!/usr/bin/env python3
"""The bar of a check on /benchmarks and the window «Check models» in Chrome (#784): how they look in every state of a check, and the way of a check from the buttons that open its
window to the end of the bar.

`--only hand` goes through it with the mouse and the keys, `--only eye` looks at it at five widths. They may run at once. `--shots DIR` keeps the pictures of the eye.

Run: python3 scripts/test_js_nomination_check_chrome.py 3</dev/null 4</dev/null
"""
import argparse
from pathlib import Path

from _page_in_chrome import LANGUAGES, PageController
from test_js_build_focus import Chrome
from test_js_nomination_parts_chrome import Reader, Shelf


class Desk(Shelf):
    """The rows of the page with the check the caravan keeps for them, counted as it counts them (`Checks::page`, `Plan::time`). `p0` was asked on an engine's version before, `p2`
    was asked and cannot be now, nobody asked `p6` and `p7`, and the group of `p7` is off."""
    outdated = ("p0",)

    def __init__(self):
        super().__init__(people=8, sizes=(("count", 5), ("logic", 3), ("code", 4)))
        self.data["answers"]["lock"] = "example"
        self.offers = {person: dict(cell=f"c-{person}", cards=["Toy card"], seconds=45 if person in ("p6", "p7") else 15, estimated=person in ("p6", "p7"), newCount=0) for person in self.data["participants"]}
        self.offers["p0"]["startSeconds"] = 40
        for mark in self.data["results"]["p0"].values():
            mark["version"] = "1"
        self.offers["p2"].update(reason="variant")
        self.offers["p7"].update(reason="off")
        self.calls, self.queue, self.at, self.passed = [], [], 0, 0
        self.said["POST /api/nominations/check"] = self.command
        self.stands("idle")

    def score(self, id_):
        row = super().score(id_)
        for one in row["scores"]:
            one["stale"] = one["participant"] in self.outdated and one["asked"] > 0
        return row

    def time(self, tasks, at_work=None):
        """Whoever has these `tasks` still before them, and the seconds of it: the start of each model, but not of the one at work."""
        people = list(dict.fromkeys(person for person, _ in tasks))
        starts = sum(self.offers[person].get("startSeconds", 0) for person in people if person != at_work)
        return dict(people=len(people), seconds=starts + sum(self.offers[person]["seconds"] for person, _ in tasks))

    def stands(self, state, **more):
        """The check as the page is told of it, `at` tasks being behind."""
        rest, of = self.queue[self.at:], lambda task: self.data["tasks"][task]["nomination"]
        said = self.check(state, done=self.at - self.passed, skipped=self.passed, total=len(self.queue) or None, offers=self.offers, newCount=12, due=self.time([("p6", task) for task in self.data["tasks"]]))
        if state in ("running", "scheduled"):
            said["left"] = self.time(rest, self.queue[self.at - 1][0] if self.at and state == "running" else None)
        if rest and state in ("running", "scheduled", "stopping"):
            person, task = rest[0]
            mine = [at for at, one in enumerate(self.queue) if one[0] == person and of(one[1]) == of(task)]
            said.update(participant=person, task=task, nomination=of(task), step=dict(at=mine.index(self.at) + 1, of=len(mine)))
        said.update(more)

    def ask(self, people, *categories):
        self.queue = [(person, task["id"]) for person in people for category in categories for task in self.data["tasks"].values() if task["nomination"] == category]
        self.at = self.passed = 0

    def command(self, body):
        self.calls.append(body)
        if body["action"] == "start":
            self.ask(body["participants"], *body.get("nominations", []))
            if "task" in body:
                self.queue = [(person, body["task"]) for person in body["participants"]]
            self.stands("running" if body["when"] == "now" else "scheduled")
        if body["action"] == "stop":
            self.stands("stopped")
        return 200, dict(ok=True, number=1)


class Asker(Reader):
    """Whoever has the models checked."""
    BAR, LOOKED = ".nm-progress", "document.dispatchEvent(new Event('visibilitychange'))"

    def text(self, selector):
        return self.chrome.eval(f"document.querySelector('{selector}')?.innerText.replace(/\\s+/g,' ').trim()??''")

    def told(self, state, **more):
        """The check comes to `state` by itself, and the page looks at it. A reading asked for goes to the end here: the page has drawn what it says."""
        self.shelf.stands(state, **more)
        asked = len(self.controller.asked)
        self.chrome.eval(self.LOOKED)
        for _ in range(250):
            if any(path == "/api/nominations" for _, _, path in self.controller.asked[asked:]):
                break
            self.chrome.eval("new Promise(done=>setTimeout(done,20))")
        self.chrome.eval("new Promise(done=>setTimeout(done,60))")
        return self.text(self.BAR)

    def chosen(self):
        """What the window has chosen: whom, on what, and when."""
        self.wait("document.querySelector('#nomWindow[open] .nm-estimate')?.textContent")
        return self.chrome.eval("['who','what','when'].map(key=>[...document.querySelectorAll(`#nomWindow [data-do=${key}][aria-pressed=true]`)].map(b=>b.dataset.value).join(' '))")

    def shut(self):
        """The window shuts, and the page has given the keyboard back: it does that a moment later and empties the window then. Whoever goes on sooner has it taken away again."""
        self.chrome.key("Escape", 27)
        self.wait("!document.querySelector('dialog[open]')&&!document.querySelector('#nomWindow').firstChild")

    def focused(self):
        return self.chrome.eval("[document.activeElement.dataset.do??'',document.activeElement.dataset.value??'']")

    @staticmethod
    def person(name):
        return f"[data-do=checkPerson][data-value={name}]"

    def hand(self):
        self.window(1280, 900)
        self.doors()
        self.keys()
        self.night()
        self.goes()
        self.passes_over()
        self.looks_only()
        self.on_a_phone()

    def doors(self):
        """Every button that opens the window has chosen in it what it stands beside."""
        self.open("ru")
        every = "count logic code"
        self.click("[data-do=check]")
        self.expect("from the toolbar: every category, nobody of the models", self.chosen(), ["", every, "night"])
        order = self.chrome.eval("[...document.querySelectorAll('#nomWindow [data-do=who]')].map(b=>b.dataset.value).join(' ')")
        self.expect("whoever nobody asked is the first, those who cannot be asked are the last", order, "p6 p0 p1 p3 p4 p5 p2 p7")
        self.shut()
        self.click("[data-do=checkAgain]")
        self.expect("from the number of the outdated: they and every category", self.chosen(), ["p0", every, "night"])
        self.expect("the window says the time of the start and of each task", self.text(".nm-estimate").split(".")[0], "1 участник × 12 заданий, примерно 4 мин")
        self.shut()
        self.click(self.open_("count"))
        self.click("[data-do=checkCategory]")
        self.expect("from an opened category: it alone", self.chosen(), ["", "count", "night"])
        self.shut()
        self.click(self.person("p6"))
        self.expect("from a name nobody asked: that model and the category", self.chosen(), ["p6", "count", "night"])
        self.shut()
        hint = self.chrome.eval("(()=>{const own=[...document.querySelectorAll('.nm-detail span[title]')].find(e=>e.innerText.startsWith('Azure 3'));return [own.title,!!own.closest('button')]})()")
        self.expect("who cannot be asked is a name with the reason over it", hint, ["Группа выключена", False])
        self.click(self.link("logic"))
        self.click("[data-do=task][data-value=logic1]")
        self.click("[data-do=check][data-value=logic1]")
        self.expect("from a task: it alone, and nobody of the models", self.chosen(), ["", "", "night"])
        self.shut()
        print("what the window has chosen by the button that opened it OK")

    def keys(self):
        """The same by the keys: Enter on a name opens the window, Escape shuts it, and the keyboard is on the name again."""
        self.open("ru")
        self.click(self.open_("count"))
        self.enter(self.person("p6"))
        self.expect("Enter on a name", self.chosen(), ["p6", "count", "night"])
        self.shut()
        self.expect("the keyboard is back on the name", self.focused(), ["checkPerson", "p6"])
        self.enter("[data-do=checkAgain]")
        self.expect("Enter beside the number of the outdated", self.chosen()[0], "p0")
        self.shut()
        self.expect("and back beside it", self.focused(), ["checkAgain", ""])
        print("the window by the keys OK")

    def night(self):
        """A check to come names its hour, the participants and the time. Nothing is asked yet, and nothing goes."""
        self.open("ru")
        self.click("[data-do=checkAgain]")
        self.click("[data-do=who][data-value=p6]")
        self.click("[data-do=begin]")
        self.wait(f"document.querySelector('{self.BAR}')")
        self.expect("the bar of a check to come", self.text(self.BAR), "Проверка назначена на 02:00: 2 участника, примерно 13 мин Остановить")
        self.expect("it has gone no way", self.chrome.eval(f"!!document.querySelector('{self.BAR} progress')"), False)
        self.expect("nothing starts another one", self.chrome.eval("document.querySelectorAll('[data-do^=check]').length"), 0)
        self.click("[data-do=halt]")
        self.wait(f"!document.querySelector('{self.BAR}')")
        self.expect("the calls", [(call["action"], call.get("participants"), call.get("when")) for call in self.shelf.calls], [("start", ["p0", "p6"], "night"), ("stop", None, None)])
        print("a check to come OK")

    def goes(self):
        """A check at work: its time goes down with every answer, and the bar goes with the last one. The opened row stands where it stood."""
        self.open("ru")
        line = "document.querySelector('[data-t=nom-summary]').offsetHeight"
        tall = self.chrome.eval(line)
        self.click(self.open_("count"))
        self.click(self.person("p6"))
        self.click("[data-do=who][data-value=p0]")
        self.click("[data-do=when][data-value=now]")
        self.click("[data-do=begin]")
        self.wait(f"document.querySelector('{self.BAR} progress')")
        self.near("the line of the outdated, a button in it before and none now", self.chrome.eval(line), tall)
        said = [self.text(self.BAR)]
        for self.shelf.at in range(1, 10):
            said.append(self.told("running"))
        times = [one.split(" · ")[2] for one in said]
        self.expect("the first of ten", said[0], "Проверяется Azure 3 Счёт, задание 1 из 5 · всего 1 из 10 · осталось около 6 мин Остановить")
        self.expect("the sixth is the first of the second model", said[5].split(" · ")[:2], ["Проверяется Azure 0 Счёт, задание 1 из 5", "всего 6 из 10"])
        self.expect("the time goes down", times, [f"осталось {left} Остановить" for left in ("около 6 мин", "около 5 мин", "около 5 мин", "около 4 мин", "около 3 мин", "около 2 мин", "около 1 мин",
                                                                                           "меньше минуты", "меньше минуты", "меньше минуты")])
        self.put("count", 90)
        was, self.shelf.at = self.head("count"), 10
        self.expect("with the last answer the bar goes", self.told("done"), "")
        self.near("the row while the bar goes", self.head("count"), was)
        self.expect("the row is open", self.now()[:2], ["count", "results"])
        print("a check from its start to its end OK")

    def passes_over(self):
        """What was passed over stays on the page till the next check, with the reason."""
        desk = self.shelf
        self.open("ru")
        desk.ask(["p0"], "count")
        desk.at, desk.passed = 5, 2
        desk.offers["p0"]["missed"] = {"model": 2}
        self.expect("the reasons", self.told("done"), "Проверка завершена · 3 из 5 Azure 0 · 2 задания · Модель не ответила")
        self.expect("the way of a check that is over is not drawn", self.chrome.eval(f"!!document.querySelector('{self.BAR} progress')"), False)
        self.expect("so it does where a person stopped it", self.told("stopped").split(" · ")[0], "Проверка остановлена")
        del desk.offers["p0"]["missed"]
        desk.at = desk.passed = 0
        self.expect("the next check begins anew", self.told("running").split(" · ")[1], "всего 1 из 5")
        desk.at = 3
        self.expect("a person stops it, and there is nothing to tell", self.told("stopped"), "")
        self.expect("a restart of the caravan is told", self.told("restarted"), "Перезапуск Каравана остановил проверку. Готовые отметки сохранены. · 3 из 5")
        self.expect("and so is what broke it off", self.told("failed", error="worker"), "Проверку прервала ошибка · 3 из 5 Не удалось запустить проверку")
        print("what was passed over and what broke off OK")

    def looks_only(self):
        """Who may change nothing sees the bar and the names, and has nothing to press but what opens and shuts."""
        desk = self.shelf
        desk.me["role"] = "viewer"
        desk.ask(["p0"], "count")
        desk.stands("running")
        self.open("ru")
        self.click(self.open_("count"))
        shown = "[...document.querySelectorAll('main [data-do]')].map(b=>b.dataset.do).filter((one,at,all)=>all.indexOf(one)===at).sort()"
        self.expect("while a check goes", [self.text(self.BAR), self.chrome.eval(shown)],
                    ["Проверяется Azure 0 Счёт, задание 1 из 5 · всего 1 из 5 · осталось около 2 мин", ["filter", "mark", "open", "part", "tasks"]])
        desk.at = 5
        self.told("done")
        self.expect("and with none", self.chrome.eval(shown), ["filter", "mark", "open", "part", "tasks"])
        self.expect("the names nobody asked", self.text(".nm-detail").split("Ещё не проверяли · ")[1], "Azure 3 Azure 3loop × 3")
        desk.me["role"] = "admin"
        print("who looks only OK")

    def on_a_phone(self):
        """The list of the models is a few rows high there. Whom the way to the window has chosen stands at its top though fourteen others were never asked, and no press moves a row."""
        desk, usual = self.shelf, self.shelf.data["participants"]
        desk.data["participants"] = usual | {f"q{n}": dict(usual["p6"], id=f"q{n}", name=f"Birch {n}", cell=f"c-q{n}") for n in range(14)}
        desk.offers.update({f"q{n}": dict(desk.offers["p6"], cell=f"c-q{n}") for n in range(14)})
        desk.outdated = ("p0", "p4")
        desk.count()
        desk.stands("idle")
        self.window(390, 844)
        self.open("ru")
        self.click("[data-do=checkAgain]")
        self.expect("two are chosen", self.chosen()[0], "p0 p4")
        self.expect("both are seen, and the list is not scrolled", self.chrome.eval("[document.querySelector('.nm-picks').scrollTop, ...['p0','p4'].map(id=>{const b=document.querySelector(`#nomWindow [data-do=who][data-value=${id}]`),"
                    "r=b.getBoundingClientRect();return b.contains(document.elementFromPoint(r.left+r.width/2,r.top+4))&&b.contains(document.elementFromPoint(r.left+r.width/2,r.bottom-4))})]"), [0, True, True])
        self.expect("there is more in it than is seen", self.chrome.eval("(b=>b.scrollHeight>b.clientHeight)(document.querySelector('.nm-picks'))"), True)
        stands = lambda: self.chrome.eval("[...document.querySelectorAll('#nomWindow [data-do=who]')].map(b=>[b.dataset.value,b.offsetLeft,b.offsetTop].join(' '))")
        chosen = lambda: self.chrome.eval("document.querySelectorAll('#nomWindow [data-do=who][aria-pressed=true]').length")
        before = stands()
        for press, count in (("[data-do=who][data-value=p4]", 1), ("[data-do=select][data-value=all]", 20), ("[data-do=select][data-value=stale]", 2), ("[data-do=who][data-value=p0]", 1)):
            self.click(f"#nomWindow {press}")
            self.expect(f"after {press}: how many are chosen, and every row is where it was", [chosen(), stands() == before], [count, True])
        self.shut()
        self.click("[data-do=check]")
        self.expect("from the toolbar nobody is chosen, and the order is the usual one", [self.chosen()[0], [one.split()[0] for one in stands()][:3], [one.split()[0] for one in stands()][-8:]],
                    ["", ["p6", "q0", "q1"], ["q13", "p0", "p4", "p1", "p3", "p5", "p2", "p7"]])
        self.shut()
        desk.data["participants"], desk.outdated = usual, ("p0",)
        for n in range(14):
            del desk.offers[f"q{n}"]
        desk.count()
        desk.stands("idle")
        print("on a phone whoever is chosen is seen OK")

    # ---- the eye
    def eye(self, languages):
        desk = self.shelf
        for language in languages:
            for width, height in self.WIDTHS:
                self.window(width, height)
                desk.ask(["p0", "p1", "p3"], "count", "logic", "code")
                desk.at, desk.passed = 13, 1
                desk.stands("scheduled")
                self.open(language)
                self.click(self.open_("count"))
                for name, state, more in (("scheduled", "scheduled", {}), ("running", "running", {}), ("waiting", "running", dict(waiting=True)), ("stopping", "stopping", {}),
                                          ("missed", "done", dict(offers=self.missed())), ("failed", "failed", dict(error="hand")), ("restarted", "restarted", {})):
                    self.told(state, **more)
                    self.look(f"bar-{name}-{language}-{width}")
                self.told("idle")
                self.look(f"opened-{language}-{width}")
                self.chrome.eval(f"document.querySelector('{self.person('p6')}').scrollIntoView({{block:'center'}})")
                self.look(f"names-{language}-{width}")
                self.click(self.person("p6"))
                self.wait("document.querySelector('#nomWindow[open]')")
                self.click("[data-do=who][data-value=p0]")
                self.look(f"window-{language}-{width}")
                self.expect(f"window-{language}-{width}: it goes sideways", self.chrome.eval("(b=>b.scrollWidth<=b.clientWidth)(document.querySelector('#nomWindow'))"), True)
                self.shut()
            print("the bar and the window of a check", language, "OK" if not self.problems else "LOOKED AT")

    def missed(self):
        """The offers after a check that passed some tasks over, each for a reason with a long word of its own."""
        words = dict(p0=dict(missed=dict(model=3, remaining=9)), p1=dict(refused="full"), p3=dict(missed=dict(quietScout=2)))
        return {person: offer | words.get(person, {}) for person, offer in self.shelf.offers.items()}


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
    desk = Desk()
    server = PageController("benchmarks", desk.said)
    chrome = Chrome(binary)
    try:
        asker = Asker(chrome, server, desk, asked.shots)
        if asked.only != "eye":
            asker.hand()
        if asked.only != "hand":
            asker.eye(asked.languages)
    finally:
        chrome.close()
        server.shutdown()
        server.server_close()
    if asker.problems:
        print(f"the bar and the window of a check in Chrome: FAILED ({len(asker.problems)})", *asker.problems, sep="\n  - ")
        raise SystemExit(1)
    print("the bar and the window of a check in Chrome OK")
