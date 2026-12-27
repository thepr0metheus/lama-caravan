#!/usr/bin/env python3
"""Exercise /benchmarks with a synthetic fleet in Chrome. Run after changes to nomination rows, dialogs or styles.

`--only page` is the page, `--only password` the password of the answers and what it opens (#778), `--only keys` the keyboard's walk
over the rows and what stands below the page's head. They may run at once."""
import argparse
import contextlib
import threading
import time
import unicodedata
from urllib.parse import unquote_plus

from _page_in_chrome import LANGUAGES, PageController, PageInChrome
from test_js_build_focus import Chrome


class Fleet:
    def __init__(self, total=6, count=6):
        self.me = dict(enabled=True, authenticated=True, user="Tester", role="admin")
        self.said = {"/api/auth/me": self.me, "/api/engine-catalog": {"engines": [{"id": "river", "name": "River"}]}}
        people, tasks, scores, results = {}, {}, [], {}
        for i in range(total):
            key = f"t{i}"
            tasks[key] = dict(id=key, nomination="code", title=f"Output {i}", text=f"Print {i}", answer=str(i),
                              asked=count, solved=count if not i else count-1, by=dict(user="Tester"), at=110000)
        for i in range(count):
            pid = f"p{i}"
            people[pid] = dict(id=pid, name=f"Azure {i//2}", cell=f"c{i}", engine="river", file=f"Azure{i//2}/example/Q4/weight.gguf",
                               passes=3 if i%2 else 0, passChoices=[2, 3, 4], thinking=None, version="2")
            scores.append(dict(participant=pid, solved=total-1, asked=total, state="yes", seconds=2.1, stale=i==0))
            results[pid] = {key:dict(mark="yes" if key!="t2" else "no",seconds=3,version="1" if i==0 else "2") for key in tasks}
        row = dict(total=total, need=total-1, scored=list(tasks), fresh=0, scores=scores,
                   pairs=[dict(plain="p0",repeated="p1",delta=-1,common=3)])
        self.data = dict(ok=True,revision=0,participants=people,models={"p0":1},tasks=tasks,results=results,
                         builds={p["cell"]:dict(p) for p in people.values()},changes=[],
                         sources={"aa_index":dict(at=100000,numbers={"p0":12},order=["p0"])},
                         nominations={"all":dict(id="all",order=0,source="aa_index"),"code":dict(id="code",order=1)},
                         scores={"all":row, "code":row}, answers=dict(lock=None,kept={},texts=0))
        self.data["nominations"]["code"]["last"] = dict(id=1,action="tasks",by=dict(name="Green"),at=100000,added=5,removed=1)
        self.said["/api/nominations"] = self.data
        self.said["/api/auth/agents"] = dict(accounts=[
            dict(name=name,tokenState=state,grants=[dict(action="nominations.write")])
            for name,state in [("Green","active"),("Amber","expired"),("Grey","revoked")]])
        self.said["POST /api/nominations/brief"] = lambda body: (200,dict(text="Draft "+body["name"]))

    def check(self, state="idle", **more):
        """The check the caravan keeps, with every field it tells the page (`Checks::page`), those of `more` as they are given."""
        left = dict(people=1, seconds=45) if state in ("running", "scheduled") else None
        self.data["check"] = dict(state=state, enabled=False, number=1, done=0, skipped=0, total=None, waiting=False, error=None, answersReady=True,
                                  offers={}, newCount=0, due=dict(people=0, seconds=0), left=left) | more
        return self.data["check"]


class Person(PageInChrome):
    def __init__(self, chrome, server):
        super().__init__(chrome, server, 'document.body?.dataset.tState==="ready" && document.querySelector(".nm-row")')

    def click(self, selector):
        if selector != ".nm-menu summary" and self.chrome.eval(f"!!document.querySelector('{selector}')?.closest('.nm-menu:not([open])')"):
            self.click(".nm-menu summary")
        self.wait(f"document.querySelector('{selector}')")
        self.chrome.eval(f"document.querySelector('{selector}').scrollIntoView({{block:'center'}})")
        self.chrome.click(selector)

    def turn(self, part):
        """The opened row to one of its two parts, `results` or `tasks` (#784)."""
        self.click(f"[data-do=part][data-value={part}]")

    def fit(self):
        # A press on the number of the tasks reaches 6 px beyond its words, over the gap beside them (`.nm-head [data-do=tasks]`). It is the words that have to have room.
        bad = self.chrome.eval("""(()=>{const presses=[...document.querySelectorAll('.nm-head [data-do=tasks]')],reach=(px)=>presses.forEach(e=>{e.style.marginRight=e.style.paddingRight=px});
          reach('0'); const bad=[...document.querySelectorAll('.nom,.nom *')].filter(e=>{
          const r=e.getBoundingClientRect();
          return r.width>0 && (r.left< -1 || r.right>innerWidth+1 || (e.clientWidth && e.scrollWidth>e.clientWidth+2 && !e.matches('input,textarea,select')));
        }).map(e=>[e.tagName,e.className,e.clientWidth,e.scrollWidth]).slice(0,5); reach(''); return bad})()""")
        assert not bad, bad
        assert not self.chrome.eval(r"/\bnom[A-Z]\w+|\{\w+\}/.test(document.querySelector('main').innerText)")

    def dialogs(self):
        for action in ["edit", "create", "ask", "confirm", "people"]:
            self.click(f"main [data-do={action}]")
            self.wait("document.querySelector('dialog[open]')")
            if action == "create":
                self.click("[data-do=ready]")
                self.wait("document.querySelector('[name=brief]').value && document.querySelector('dialog').innerText.includes('Green')")
                assert self.chrome.eval("!!document.querySelector('[data-do=ready][aria-pressed=true]')")
                assert not self.chrome.eval("/Amber|Grey/.test(document.querySelector('.nm-agents').innerText)")
                self.fit()
                self.click("[data-do=author][data-value=manual]")
            if action == "ask":
                self.click("[data-do=purpose][data-value=replace]")
                self.wait("document.querySelector('[name=brief]').value")
            if action == "people":
                assert self.chrome.eval("document.querySelector('dialog [role=switch]').offsetHeight < 30"), "a switch must have room to slide"
                self.click("[data-do=variant]")
                self.click("[data-do=reason][data-value=long]")
            self.fit()
            self.chrome.key("Escape",27)
            self.wait("!document.querySelector('dialog[open]')")
            if action in ("edit","confirm"):
                assert not self.chrome.eval("!!document.querySelector('.nm-menu[open]')"), "menu covers the next action"
                self.wait("document.activeElement.matches('.nm-menu summary')")
            else:
                self.wait(f"document.activeElement.dataset.do==='{action}'")

    def look(self):
        for language in LANGUAGES:
            self.open(language)
            for width in (340,660,930,1440):
                self.window(width)
                self.fit()
                self.click('[data-do=open][data-value=code]')
                self.wait('document.querySelector(".nm-detail")')
                self.fit()
                self.turn("tasks")
                self.fit()
                self.dialogs()
                self.turn("results")
                self.click('.nm-active button')
                self.wait('document.querySelector(".nm-note")')
                self.fit()
                self.click('[data-do=filter][data-value=pairs]')
                self.fit()
                self.click('[data-do=open][data-value=code]')
                self.click('[data-do=filter][data-value=all]')
            print("rows, details and pairs", language, "OK")

    def access(self):
        self.window(1440,300)
        self.open("ru")
        self.click("[data-do=open][data-value=code]")
        self.turn("tasks")
        self.dialogs()
        self.chrome.eval("""document.querySelector('[data-do=people]').click();
            document.querySelector('dialog').close();document.querySelector('[data-do=ask]').click()""")
        self.chrome.eval("new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done(true))))")
        assert self.chrome.eval("!!document.querySelector('dialog[open] [name=brief]')"), "previous close cleared the next dialog"
        self.chrome.key("Escape",27)
        self.wait("!document.querySelector('dialog[open]')")
        self.click("[data-do=edit]")
        self.chrome.eval("document.querySelector('[name=name]').value='Keep';document.dispatchEvent(new Event('visibilitychange'))")
        self.chrome.key("Tab",9)
        self.wait("document.querySelector('dialog').contains(document.activeElement) && document.activeElement.getBoundingClientRect().bottom<=innerHeight")
        assert self.chrome.eval("document.querySelector('[name=name]').value")=="Keep"
        self.chrome.key("Escape",27)
        self.controller.said["/api/auth/me"]["role"]="viewer"
        self.open("ru")
        self.click("[data-do=open][data-value=code]")
        assert not self.chrome.eval("document.querySelector('[data-do=people],[data-do=edit],[data-do=ask],[data-do=undo],[data-do=create]')!==null")
        print("Low window, focus, retained input and viewer OK")

    def keys(self):
        """The keyboard's way back up the rows with Shift+Tab: the head stands over the list, and every button the keyboard comes to
        stands below it, whole in sight — the page is scrolled to it, and the head would cover it at the window's top."""
        self.controller.said.update(Fleet(6, 18).said)
        # Every focusable control of the page, one by one: the page is scrolled so the control stands above the sight, the keyboard
        # comes to it and the page scrolls to it; where it stops, the head must not cover it.
        walked = """(() => {
          const bad = [], head = () => document.querySelector('.topbar').getBoundingClientRect().bottom;
          const all = [...document.querySelectorAll('main :is(button, a[href], input, select, textarea, summary, [tabindex="0"])')]
            .filter((el) => el.checkVisibility() && !el.disabled);
          for (const el of all) {
            const top = el.getBoundingClientRect().top + scrollY;
            scrollTo(0, top + el.offsetHeight + 30);
            el.focus();
            const r = el.getBoundingClientRect();
            if (r.top < head() - 1) bad.push([el.dataset.do || el.dataset.t || el.className, Math.round(r.top), Math.round(head())]);
          }
          return [all.length, bad];
        })()"""
        for width in (1440, 930):
            self.window(width, 600)
            self.open("ru")
            self.click("[data-do=open][data-value=code]")
            self.wait("document.querySelector('.nm-detail')")
            assert self.chrome.eval("document.documentElement.scrollHeight > innerHeight + 200"), (width, "the page must be taller than the window")
            count, bad = self.chrome.eval(walked)
            assert count > 40, (width, "the walk found too few controls", count)
            assert not bad, (width, "the head covers the keyboard", bad[:5])
        print("Shift+Tab over the rows: the keyboard stays below the head at 1440 and 930 px OK")

    def readings(self):
        fleet = Fleet()
        data = fleet.data
        data["participants"]["p0"].update(file="Azure/sample/Compact")
        data["builds"]["c0"]["name"] = "Azure alternate folder"
        data["builds"]["c1"]["name"] = "Azure base folder"
        data["results"]["p0"]["t0"].update(version="1.3")
        data["results"]["p0"]["t1"].update(version="1.4")
        data["results"]["p0"].pop("t2")
        data["scores"]["code"]["scores"][0].update(asked=5, solved=5)
        data["scores"]["code"]["pairs"].append(dict(plain="p2",repeated="p3",delta=0,common=4))
        data["nominations"]["front"] = dict(id="front",order=2,source="arena_webdev")
        data["nominations"]["logic"] = dict(id="logic",order=3,hidden=True)
        data["scores"]["logic"] = dict(total=1,scored=["extra"],fresh=0,scores=[],pairs=[])
        data["tasks"]["extra"] = dict(id="extra",nomination="logic",title="A riddle",text="Who is it?",answer="7",fresh=False,asked=1,solved=1,by=dict(user="Tester"),at=110000)
        data["scores"]["front"] = dict(total=0,scored=[],fresh=0,scores=[],pairs=[])
        source = dict(loading=True,at=110000,numbers={"p0":52.72},order=["p0"],ratings={"p0":1371.9})
        data["sources"]["arena_webdev"] = source
        replies = iter([data,None])
        def answer(_):
            value = next(replies, "ready")
            if value == "ready":
                source["loading"] = False
                return data
            return value
        self.controller.said.update(fleet.said)
        self.controller.said["/api/nominations"] = answer
        self.window(1440)
        self.open("ru")
        self.click('[data-do=open][data-value=front]')
        self.wait("!document.querySelector('.nm-detail').innerText.includes('читаются')")
        def text(sel):
            return self.chrome.eval(f"document.querySelector('{sel}').innerText")
        assert "53(1372)" in "".join(text(".nm-site").split()) and "чужие числа" in text("[data-t-id=front] .nm-head")
        assert "Вписать самому" in text(".nm-detail") and "Задания · 0" not in text(".nm-detail")
        self.click('[data-do=open][data-value=code]')
        assert "5 из 5" in text("[data-t-id=code] .nm-lead") and "5 из 5" in text("[data-t-id=p0]")
        assert "Compact" in text("[data-t-id=p0]") and "1.3" in self.chrome.eval("document.querySelector('.nm-stale').title")
        assert "1.4" in text(".nm-detail")
        self.turn("tasks")
        self.click('[data-do=ask]')
        assert text("#nomTitle") == "Код: попросить агента"
        assert self.chrome.eval("!!document.querySelector('[name=wish]').placeholder")
        self.chrome.key("Escape",27)
        self.click('[data-do=people]')
        assert self.chrome.eval("document.querySelectorAll('.nm-people section').length === 3"), "one heading per shared short name"
        assert "5 из 5" in text("[data-person=p0]") and "Azure" not in text("[data-person=p0]")
        assert "1.3" in self.chrome.eval("document.querySelector('[data-person=p0] .nm-stale').title")
        self.click('[data-person=p0] [data-do=rename]')
        self.wait("document.querySelector('[name=shortName]')")
        self.chrome.key("Escape",27)
        self.click('[data-do=filter][data-value=pairs]')
        self.turn("results")
        assert "loop −1" in text(".nm-detail") and "поровну" in text(".nm-detail")
        assert "5 из 5" in text(".nm-duo") and "Общих заданий" not in text(".nm-pair")
        self.click('[data-do=open][data-value=all]')
        self.turn("tasks")
        said = " ".join(text(".nm-detail").split())
        assert "Код · 6 1 Output 0" in said and "Логика · 1 1 A riddle" in said, said
        assert self.chrome.eval("[...document.querySelectorAll('.nm-menu [data-do]')].map(b=>b.dataset.do)") == ["hide"]
        print("Retry, scores, versions, folder, pair, empty category, group and summary OK")

    def checks(self):
        fleet = Fleet()
        offers = {p:dict(cell=a["cell"],cards=["Test GPU"],seconds=45,estimated=True,newCount=1) for p,a in fleet.data["participants"].items()}
        offers["p2"] = dict(reason="variant",newCount=0)
        offers["p3"] = dict(reason="logFile",newCount=0)
        offers["p4"] = dict(reason="quietScout",newCount=0)
        fleet.data["answers"]["lock"] = "example"
        state = fleet.check(offers=offers)
        calls=[]
        def change(b):
            calls.append(b)
            if b["action"]=="night":
                state["enabled"]=b["enabled"]
            if b["action"]=="start":
                if b["revision"] == 0:
                    fleet.data["revision"] = 1
                    return 409,dict(error="changed")
                state.update(state="running",done=1,total=6,participant="p0",nomination="code",task="t1",step=dict(at=2,of=6),left=dict(people=1,seconds=180))
            if b["action"]=="stop":
                state.update(state="stopped",left=None)
            return 200, dict(ok=True,number=1)
        self.controller.said.update(fleet.said)
        self.controller.said["POST /api/nominations/check"]=change
        for language in LANGUAGES:
            self.open(language)
            for width in (340,660,930,1440):
                self.window(width)
                for theme in ("dark","llm"):
                    self.chrome.eval(f'document.documentElement.dataset.theme="{theme}"')
                    self.fit()
                    self.click("[data-do=check]")
                    self.wait("document.querySelector('dialog[open]')")
                    self.click("[data-do=who][data-value=p0]")
                    assert self.chrome.eval("document.querySelector('[data-value=p2][data-do=who]').disabled")
                    assert self.chrome.eval("document.querySelector('dialog').innerText.includes('Test GPU')"), (language,width,theme,self.chrome.eval("document.querySelector('dialog').innerText"))
                    for pid in ("p3", "p4"):
                        button = f"document.querySelector('[data-value={pid}][data-do=who]')"
                        assert self.chrome.eval(f"{button}.disabled && {button}.textContent.split(' · ').at(-1).length > 10"), language
                    self.fit()
                    self.chrome.key("Escape",27)
                    self.wait("!document.querySelector('dialog[open]')")
        self.open("ru")
        assert "На ночь" not in self.chrome.eval("document.querySelector('.nm-night small').textContent")
        self.click("[data-do=night]")
        self.wait("document.querySelector('[data-do=night]').ariaChecked==='true'")
        self.click("[data-do=check]")
        self.click("[data-do=who][data-value=p0]")
        assert "1 участник × 6 заданий" in self.chrome.eval("document.querySelector('.nm-estimate').textContent")
        self.click("[data-do=when][data-value=now]")
        self.chrome.eval("document.querySelector('[data-do=begin]').focus()")
        self.chrome.key(" ",32)
        self.wait("document.querySelector('dialog[open] [role=alert]')?.innerText")
        assert calls[-1]["revision"] == 0
        self.click("[data-do=begin]")
        self.wait("document.querySelector('[data-do=halt]')")
        assert calls[-1] == dict(action="start",revision=1,participants=["p0"],nominations=["code"],when="now"),calls
        self.controller.said["/api/auth/me"]["role"]="viewer"
        self.open("ru")
        assert self.chrome.eval("!!document.querySelector('.nm-progress') && !document.querySelector('[data-do=halt],[data-do=night],[data-do=check]')")
        self.controller.said["/api/auth/me"]["role"]="admin"
        self.open("ru")
        self.click("[data-do=halt]")
        self.wait("!document.querySelector('[data-do=halt]')")
        assert calls[-1] == dict(action="stop",number=1)
        fleet.data["tasks"]["t1"].pop("answer")
        fleet.data["tasks"]["t1"]["rule"] = "A poem"
        fleet.data["tasks"]["t2"].pop("answer")
        offers["p0"]["refused"] = "full"
        self.open("ru")
        self.click("[data-do=open][data-value=code]")
        note = self.chrome.eval("document.querySelector('.nm-progress').innerText")
        assert "Azure 0" in note and "больше нет места" in note, note
        self.turn("tasks")
        self.click("[data-do=task][data-value=t2]")
        assert self.chrome.eval("!document.querySelector('[data-do=check][data-value=t2]')")
        self.click("[data-do=task][data-value=t1]")
        self.click("[data-do=check][data-value=t1]")
        self.click("[data-do=who][data-value=p0]")
        assert self.chrome.eval("!document.querySelector('[data-do=begin]').disabled")
        self.chrome.key("Escape",27)
        self.wait("!document.querySelector('dialog[open]')")
        print("Checks, night, progress, keyboard, password reminder and viewer, six languages and two themes OK")

    def check_password(self):
        fleet = Fleet()
        vault = Vault(fleet)
        owner = Owner(self.chrome,self.controller,vault)
        fleet.check(offers={"p0":dict(seconds=45)}, answersReady=False)
        fleet.data["tasks"]["t0"].pop("answer")
        fleet.data["tasks"]["t0"]["rule"] = "A poem"
        self.controller.said.update(fleet.said)
        def make(body):
            reply = vault.make(body)
            fleet.data["check"]["answersReady"] = True
            return reply
        self.controller.said["POST /api/nominations/answers/make"] = make
        self.open("ru")
        self.click("[data-do=checkAgain]")
        self.wait("document.querySelector('#nomPassword[open],#nomWindow[open]')")
        assert self.chrome.eval("!!document.querySelector('#nomPassword[open]')"), "a check first asks to set a password"
        for field in ("one","two"):
            owner.type(field,owner.WORDS)
        self.click("#nomPassword [data-do=save]")
        self.wait("document.querySelector('#nomWindow[open] [data-do=who]')")
        chosen = self.chrome.eval("[...document.querySelectorAll('#nomWindow [aria-pressed=true]')].map(b=>b.dataset.value)")
        assert chosen == ["p0","code","night"], f"what was chosen before the password: {chosen}"
        assert self.chrome.eval("!document.querySelector('[data-do=begin]').disabled")
        self.chrome.key("Escape",27)
        self.wait("!document.querySelector('dialog[open]')")
        print("The first check asks for a password, keeps what was chosen and enables tasks for judges OK")

    def deletion(self):
        fleet = Fleet(2)
        attempts = []

        def erase(body):
            attempts.append(body["revision"])
            if body["revision"] == 0:
                fleet.data.update(revision=1, tasks=Fleet(3).data["tasks"])
                return 409, dict(error="changed")
            return 200, dict(revision=2)

        self.controller.said.update(fleet.said)
        self.controller.said["POST /api/nominations/delete"] = erase
        self.window(1440)
        self.open("ru")
        self.click("[data-do=open][data-value=code]")
        self.click("main [data-do=confirm]")
        assert self.chrome.eval("document.querySelector('dialog').innerText.includes('2 задания')")
        self.click("[data-do=erase]")
        self.wait("document.querySelector('dialog [role=alert]')?.innerText")
        shown = self.chrome.eval("document.querySelector('dialog').innerText")
        assert attempts == [0]
        self.click("[data-do=erase]")
        self.wait("!document.querySelector('dialog[open]')")
        assert "3 задания" in shown and attempts == [0, 1], (shown, attempts)
        print("New confirmation after revision change OK")

    def large(self):
        self.window(1440)
        self.controller.said.update(Fleet(300,25).said)
        self.chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": """
          new MutationObserver((_, observer) => {
            if (document.querySelector('.nm-head')) {
              observer.disconnect();
              requestAnimationFrame(() => requestAnimationFrame(() => window.rowsReady = performance.now()));
            }
          }).observe(document,{childList:true,subtree:true});
        """})
        self.open("en")
        self.wait("window.rowsReady && document.querySelector('.nm-dense')")
        elapsed = self.chrome.eval("""new Promise(resolve=>{
          const start = performance.now();
          document.querySelector('[data-do=open][data-value=code]').click();
          requestAnimationFrame(()=>requestAnimationFrame(()=>resolve([Math.round(rowsReady),Math.round(performance.now()-start)])));
        })""")
        self.wait("document.querySelectorAll('.nm-active button').length===7500")
        self.fit()
        print("300 tasks and 25 participants, first display and expand (ms)", elapsed)


class Vault:
    """The controller's side of the answers, its password in plain words: what the page asks and shows is under test here."""
    TEXT = "The seventh lamp was never lit.\n\nTwo of six are dark.\nANSWER: 4"

    def __init__(self, fleet):
        self.data = fleet.data
        self.shut(None)
        for op in ("make", "open", "change", "forget"):
            fleet.said[f"POST /api/nominations/answers/{op}"] = getattr(self, op)

    def shut(self, password):
        """Six participants with their answers under `password`, or none and no lock. The lock keeps its name while the password is only changed. Two texts more
        were given to another book."""
        kept = {f"p{person}": ["t1", "t2"] for person in range(6)}
        self.locks = getattr(self, "locks", 0) + (password is None)
        self.password = password
        self.data["answers"] = dict(lock=f"lock {self.locks}", kept=kept, texts=14) if password else dict(lock=None, kept={}, texts=0)
        return 200, dict(ok=True)

    @staticmethod
    def no(status, key, **params):
        return status, dict(ok=False, error=key, key=key, params=params)

    def make(self, body):
        return self.no(409, "answersMade") if self.password else self.shut(body["password"])

    def open(self, body):
        if body["password"] != self.password:
            return self.no(403, "answersWrong")
        said = dict(p0=dict(text=self.TEXT), p1=dict(text=self.TEXT*40, tail="ANSWER: <b>5</b>", cut=1204), p2=dict(text=self.TEXT, remarked=True),
                    p3=dict(broken=True), p4=dict(text="<b>bold</b> "+"long"*200), p5=dict(pending=True))
        one, kept = body.get("participant"), self.data["answers"]["kept"]
        return 200, dict(ok=True, answers={who: said[who] for who in said if one in (None, who) and body["task"] in kept.get(who, [])})

    def change(self, body):
        return self.shut(body["next"]) if body["password"] == self.password else self.no(403, "answersWrong")

    def forget(self, body):
        return self.shut(None) if body["lock"] == self.data["answers"]["lock"] else self.no(409, "answersMade")


class Owner(Person):
    """Whoever holds the password: makes it up, opens answers with it, changes it and forgets it."""
    WORDS = "the right words"
    BOX = "#nomPassword"

    def __init__(self, chrome, server, vault):
        super().__init__(chrome, server)
        self.vault = vault

    def text(self, selector):
        return self.chrome.eval(f"document.querySelector('{selector}')?.innerText ?? ''")

    def type(self, name, words):
        self.chrome.eval(f"""(()=>{{const field=document.querySelector('{self.BOX} [name={name}]');field.focus();field.value={words!r};
          field.dispatchEvent(new Event('input',{{bubbles:true}}))}})()""")

    def address(self):
        """Where the browser is, by its own history: a page that is not served has no script to ask. Empty while it goes from one page to another."""
        try:
            return self.chrome.call("Page.getNavigationHistory")["entries"][-1]["url"]
        except RuntimeError:
            return ""

    def anew(self, what):
        """Waits for what is true of the page once it is loaded anew: while one page goes and another comes there is nobody to ask."""
        until = time.monotonic() + 10
        while time.monotonic() < until:
            with contextlib.suppress(RuntimeError):
                if self.chrome.eval(f"!!({what})"):
                    return
            time.sleep(.02)
        raise AssertionError(f"the page was not loaded anew: {what}")

    def network(self, on):
        self.chrome.call("Network.enable")
        self.chrome.call("Network.emulateNetworkConditions", dict(offline=not on, latency=0, downloadThroughput=-1, uploadThroughput=-1))

    def back(self):
        """The tab is looked at again."""
        self.chrome.eval("document.dispatchEvent(new Event('visibilitychange'))")

    def enter(self):
        """The mark of the first participant, and its answer open with the password typed."""
        self.vault.shut(self.WORDS)
        self.open("ru")
        self.mark()
        self.click("[data-do=answer]")
        self.type("password", self.WORDS)
        self.chrome.key("Enter", 13)
        self.wait("document.activeElement.matches('.nm-answer')")

    def off(self, action):
        return self.chrome.eval(f"document.querySelector('{self.BOX} [data-do={action}]').disabled")

    def window_is(self, open_):
        self.wait(f"{'' if open_ else '!'}document.querySelector('{self.BOX}[open]')")

    def fit(self):
        super().fit()
        # Chrome offers to keep what is typed into any other password field.
        field = "f.type==='password'&&f.autocomplete==='one-time-code'&&!f.form"
        assert self.chrome.eval(f"[...document.querySelectorAll('{self.BOX} input')].every(f=>{field})"), "the browser would offer to keep the password"

    def mark(self, person="p0", task=2):
        """The page anew, with the mark of `person` at a task under the eyes."""
        self.click("[data-do=open][data-value=code]")
        self.click(f".nm-score[data-t-id={person}] .nm-active button:nth-child({task+1})")

    def ready(self):
        """The one function whoever starts a check calls: it stands on a page of its own here, for the page has no such button yet."""
        self.chrome.eval("""(async()=>{const old=document.getElementById('nomPassword');old.replaceWith(old.cloneNode());
          const {NominationPassword}=await import('/js/nomination-password.js'),{NominationRows}=await import('/js/nomination-rows.js');
          const page={doc:document,rows:{button:NominationRows.prototype.button},paint(){},async load(){this.data=await (await fetch('/api/nominations')).json()}};
          await page.load();window.asked='waits';new NominationPassword(page).ready().then(said=>{window.asked=said});return true})()""")

    def look(self):
        for language in LANGUAGES:
            for width in (340, 660, 930, 1440):
                self.vault.shut(None)
                self.window(width)
                self.open(language)
                self.ready()
                self.window_is(True)
                self.type("one", "long enough")
                self.type("two", "long enouhg")
                assert self.text(f"{self.BOX} [data-t=nom-password-hint]"), "it does not say why the button is off"
                self.fit()
                self.vault.shut(self.WORDS)
                self.open(language)
                self.mark()
                self.click("[data-do=answer]")
                self.window_is(True)
                self.type("password", "wrong")
                self.click(f"{self.BOX} [data-do=unlock]")
                self.wait(f"document.querySelector('{self.BOX} [role=alert]').textContent")
                self.fit()
                for action in ("change", "forgot"):
                    self.click(f"{self.BOX} [data-do={action}]")
                    self.fit()
                    self.click(f"{self.BOX} [data-do=close]")
                    self.window_is(False)
                    self.click("[data-do=answer]")
                self.type("password", self.WORDS)
                self.click(f"{self.BOX} [data-do=unlock]")
                self.wait("document.querySelector('.nm-answer')")
                self.fit()
                self.turn("tasks")
                self.click("[data-do=task][data-value=t2]")
                self.click("[data-do=answers]")
                self.wait("document.querySelectorAll('.nm-question .nm-answer').length===4")
                self.fit()
                assert not self.chrome.eval(r"/\bnom[A-Z]\w+|\{\w+\}|answers[A-Z]/.test(document.body.innerText)"), "a word without its translation"
            print("the password's windows and open answers", language, "OK")

    def hand(self):
        self.window(1440)
        self.vault.shut(None)
        self.open("ru")
        self.ready()
        self.window_is(True)
        self.fit()
        word = "длинный пароль"  # one keyboard gives its «й» as one sign, another as two
        for one, two, off, hint in (("", "", True, ""), ("7 signs", "7 signs", True, "короче 8"), ("long enough", "long enouhg", True, "не совпадают"),
                                    (unicodedata.normalize("NFD", word), word, False, "")):
            self.type("one", one)
            self.type("two", two)
            said = self.text(f"{self.BOX} [data-t=nom-password-hint]")
            assert self.off("save") is off and (hint in said if hint else not said), (one, two, said)
        self.chrome.key("Enter", 13)
        self.window_is(False)
        self.wait("window.asked===true")
        assert self.vault.password == word
        self.ready()
        self.wait("window.asked===true")
        self.vault.shut(None)
        self.ready()
        self.window_is(True)
        self.chrome.key("Escape", 27)
        self.wait("window.asked===false")
        print("a password is made up once, twice the same, and nobody is asked again OK")

    def opened(self):
        self.vault.shut(self.WORDS)
        self.open("ru")
        self.mark()
        assert "The seventh" not in self.text("main")
        self.click("[data-do=answer]")
        self.window_is(True)
        self.type("password", "Not it")
        self.click(f"{self.BOX} [data-do=unlock]")
        self.wait(f"document.querySelector('{self.BOX} [role=alert]').textContent==='Пароль не подошёл.'")
        assert "The seventh" not in self.text("main")
        self.type("password", self.WORDS)
        self.chrome.key("Enter", 13)
        self.window_is(False)
        self.wait("document.activeElement.matches('.nm-answer')")
        assert self.text(".nm-answer") == Vault.TEXT
        assert not self.chrome.eval(f"!!document.querySelector('{self.BOX} input')"), "what was typed stays on the page"
        self.click("[data-do=dismiss]")
        self.click(".nm-score[data-t-id=p4] .nm-active button:nth-child(3)")
        self.click("[data-do=answer]")
        self.wait("document.querySelector('.nm-answer')")
        assert "<b>bold</b>" in self.text(".nm-answer") and not self.chrome.eval("!!document.querySelector('.nm-answer b')"), "a text is no markup"
        self.turn("tasks")
        self.click("[data-do=task][data-value=t2]")
        shut = self.text(".nm-question .nm-note")
        assert shut.count("ответ закрыт") == 4 and shut.count("ответила неверно") == 2, shut
        self.click("[data-do=answers]")
        self.wait("document.querySelectorAll('.nm-question .nm-answer').length===4")
        said = " ".join(self.text(".nm-question .nm-note").split())
        for words in ("пропущено 1 204 знака", "ANSWER: <b>5</b>", "Отметку после этого ответа меняли.", "Этот ответ не открылся", "Ответ закрыт, пока судьи не закончат"):
            assert words in said, words
        assert self.chrome.eval("!document.querySelector('[data-do=answers]')"), "nothing is left to open"
        self.vault.data["revision"] += 1
        self.back()
        self.wait("!document.querySelector('.nm-answer')")
        self.click("[data-do=answers]")
        self.wait("document.querySelectorAll('.nm-question .nm-answer').length===4")
        kept = "JSON.stringify([{...localStorage},{...sessionStorage},document.cookie,location.href,history.state])"
        assert self.WORDS not in self.chrome.eval(kept) and self.WORDS not in self.chrome.eval("document.documentElement.outerHTML")
        assert not any(self.WORDS in unquote_plus(address) for address in self.controller.addresses), "the password is in an address"
        # Nobody answers. A text stays till its time is over, and then goes all the same.
        self.network(False)
        self.back()
        self.wait("document.getElementById('toast').textContent")
        assert self.text(".nm-answer"), "its time is not over"
        self.chrome.eval("(()=>{const now=Date.now;Date.now=()=>now()+15*60000})()")
        self.back()
        self.wait("!document.querySelector('.nm-answer')")
        assert "The seventh" not in self.text("main")
        self.network(True)
        self.click("[data-do=answers]")
        self.window_is(True)
        self.chrome.key("Escape", 27)
        self.window_is(False)
        self.wait("document.activeElement.dataset.do==='answers'")
        # Another window has the texts of this task deleted meanwhile: nothing comes, and the page says so by reading anew.
        self.vault.data["answers"]["kept"] = {}
        self.click("[data-do=answers]")
        self.type("password", self.WORDS)
        self.click(f"{self.BOX} [data-do=unlock]")
        self.window_is(False)
        self.wait("!document.querySelector('[data-do=answers],.nm-answer')")
        print("a wrong password opens nothing, the right one for a quarter of an hour OK")

    def late(self):
        """A window whose answer is on its way stands until it comes, whatever is pressed: the answer opens what was asked, a refusal is said in it, and then Esc shuts it."""
        ways = {op: f"POST /api/nominations/answers/{op}" for op in ("open", "change")}
        usual = {way: self.controller.said[way] for way in ways.values()}
        came, go = threading.Event(), threading.Event()

        def slow(then):
            def said(body):
                came.set()
                go.wait(20)
                return then(body)
            return said

        def waits(what):
            assert came.wait(20), what
            self.click(f"{self.BOX} [data-do=close]")
            for _ in range(3):
                self.chrome.key("Escape", 27)
            # The browser shuts it by itself, as a phone does at a second gesture back.
            self.chrome.eval(f"document.querySelector('{self.BOX}').close()")
            self.wait(f"document.querySelector('{self.BOX}[open]')")
            self.chrome.eval("new Promise(done=>setTimeout(()=>requestAnimationFrame(()=>done(true)),50))")
            assert self.chrome.eval(f"!!document.querySelector('{self.BOX}[open] input')"), what

        self.controller.said[ways["open"]] = slow(lambda body: (200, dict(ok=True, answers=dict(p0=dict(text=f"to {body['task']}")))))
        self.vault.shut(self.WORDS)
        self.open("ru")
        self.mark()
        self.click("[data-do=answer]")
        self.type("password", self.WORDS)
        self.chrome.key("Enter", 13)
        waits("the window of a password")
        assert self.off("unlock"), "one request at a time"
        go.set()
        self.window_is(False)
        self.wait("document.querySelector('.nm-answer')?.innerText==='to t2'")
        self.controller.said[ways["open"]] = usual[ways["open"]]
        # The same while the password is being changed. A refusal is said in the window, and Esc shuts it then.
        self.open("ru")
        self.mark()
        self.click("[data-do=answer]")
        self.click(f"{self.BOX} [data-do=change]")
        came.clear()
        go.clear()
        self.controller.said[ways["change"]] = slow(usual[ways["change"]])
        for name, words in (("password", "not the words"), ("one", "words made up anew"), ("two", "words made up anew")):
            self.type(name, words)
        self.click(f"{self.BOX} [data-do=renew]")
        waits("the window of a new password")
        go.set()
        self.wait(f"document.querySelector('{self.BOX} [role=alert]').textContent")
        self.chrome.key("Escape", 27)
        self.window_is(False)
        self.controller.said.update(usual)
        print("a window stands until its answer comes, and tells it OK")

    def out(self):
        """The person's menu in the header and the way out in it. The answers leave the screen, and the password the tab, before the controller says a word."""
        came, go = threading.Event(), threading.Event()

        def slow(_):
            came.set()
            go.wait(20)
            return 200, dict(ok=True)

        self.controller.said["POST /api/auth/logout"] = slow
        self.vault.shut(self.WORDS)
        self.open("ru")
        assert self.text("#userChipName") == "Tester"
        for press, shown in (("#userChipBtn", True), ("#userChipBtn", False), ("#userChipBtn", True), (".page-title", False), ("#userChipBtn", True)):
            self.chrome.click(press)
            now = self.chrome.eval("[!!document.getElementById('userMenu').offsetHeight,document.getElementById('userChipBtn').getAttribute('aria-expanded')]")
            assert now == [shown, str(shown).lower()], (press, now)
        self.mark()
        assert not self.chrome.eval("!!document.getElementById('userMenu').offsetHeight"), "a press in the page shuts the menu"
        self.enter()
        self.chrome.click("#userChipBtn")
        assert self.text("#userMenuLogout") == "Выйти"
        self.chrome.click("#userMenuLogout")
        assert came.wait(20), "nobody was asked to end the session"
        assert "The seventh" not in self.text("main") and self.chrome.eval("!!document.querySelector('[data-do=answer]')"), "the answer stays on the screen"
        self.click("[data-do=answer]")
        self.window_is(True)
        go.set()
        until = time.monotonic() + 10
        while not self.address().endswith("/login"):
            assert time.monotonic() < until, self.address()
            time.sleep(.02)
        print("the menu of the header, and nothing left open by who logs out OK")

    def own(self):
        """The page is of the account it was loaded for. Under another name it is loaded anew, when its tab is looked at again and before it uses what it remembers."""
        who, way = "/api/auth/me", "/api/nominations/answers/open"
        me = self.controller.said[who]
        count = lambda path: sum(path == asked for _, _, asked in self.controller.asked)
        for said in (me, dict(enabled=False)):  # the same name, and a caravan without accounts
            self.controller.said[who] = said
            self.enter()
            self.chrome.eval("window.stays=true")
            for asked in (said, None):  # and nobody who says it
                self.controller.said[who] = asked
                before, page, until = count(who), count("/api/nominations"), time.monotonic() + 10
                self.back()
                while count(who) == before or count("/api/nominations") == page:
                    assert time.monotonic() < until, "nobody was asked whose the page is"
                    time.sleep(.02)
                self.chrome.eval("new Promise(done=>setTimeout(()=>done(true),150))")
                assert self.chrome.eval("window.stays===true") and self.text(".nm-answer"), said
        for press in (False, True):
            self.controller.said[who] = me
            self.enter()
            self.chrome.eval("window.stays=true")
            self.controller.said[who] = {**me, "user": "Another"}
            before = count(way)
            if press:
                self.click("[data-do=dismiss]")
                self.click(".nm-score[data-t-id=p4] .nm-active button:nth-child(3)")
                self.click("[data-do=answer]")
            else:
                self.back()
            self.anew("!window.stays && document.body.dataset.tState==='ready' && document.getElementById('userChipName').textContent==='Another'")
            assert count(way) == before and "The seventh" not in self.text("main"), "nothing of the first account's is left"
            self.mark()
            self.click("[data-do=answer]")
            self.window_is(True)
        self.controller.said[who] = me
        print("the page is loaded anew for another account OK")

    def changed(self):
        self.vault.shut(self.WORDS)
        self.open("ru")
        self.mark()
        self.click("[data-do=answer]")
        self.click(f"{self.BOX} [data-do=change]")
        self.type("one", "another one")
        self.type("two", "another one")
        assert self.off("renew"), "the old password is not asked for"
        self.type("password", self.WORDS)
        self.click(f"{self.BOX} [data-do=renew]")
        self.wait("document.querySelector('.nm-answer')")
        assert self.vault.password == "another one"
        self.vault.shut("changed elsewhere")
        self.click("[data-do=dismiss]")
        self.click(".nm-score[data-t-id=p1] .nm-active button:nth-child(3)")
        self.click("[data-do=answer]")
        self.window_is(True)
        self.click(f"{self.BOX} [data-do=forgot]")
        assert "14 ответов" in self.text(self.BOX), "the question names every text that goes, another book's too"
        cancel = "document.activeElement.textContent==='Отмена'"
        assert self.chrome.eval(cancel), "the keyboard is not on «Cancel»"
        # Another window forgets it first, and makes up a new one: that one is not what the person was asked about.
        self.vault.shut(None)
        self.vault.shut("made up elsewhere")
        self.click(f"{self.BOX} [data-do=erase]")
        self.wait(f"document.querySelector('{self.BOX} [role=alert]').textContent==='Пароль уже придумали в другом окне.'")
        assert self.vault.password == "made up elsewhere"
        self.wait(f"!document.querySelector('{self.BOX} [data-do=erase]').disabled")
        self.wait(cancel)  # and after a refusal
        self.click(f"{self.BOX} [data-do=erase]")
        self.window_is(False)
        assert self.vault.password is None
        self.wait("!document.querySelector('[data-do=answer],.nm-answer')")
        assert "ответила неверно" in self.text("[data-t=nom-mark-detail]"), "the marks stay"
        print("the password is changed, and forgotten with every text OK")

    def told(self):
        """A file that does not read, an answer that waits for its judges, a question that takes texts along, and a viewer."""
        fleet = self.vault.data
        fleet["answers"] = dict(lock=None, kept={}, refused=dict(ok=False, error="no", key="answersUnread", params=dict(file="nomination-answers.json", why="it ends early")))
        self.open("ru")
        assert "nomination-answers.json: it ends early" in self.text("[data-t=nom-answers-refused]")
        self.ready()
        self.wait("window.asked===false")
        assert not self.chrome.eval(f"!!document.querySelector('{self.BOX}[open]')")
        self.vault.shut(self.WORDS)
        fleet["results"]["p0"]["t2"]["mark"] = "pending"
        self.open("ru")
        self.mark()
        assert "Ответ закрыт, пока судьи не закончат" in self.text("[data-t=nom-mark-detail]")
        assert not self.chrome.eval("!!document.querySelector('[data-do=answer]')")
        fleet["results"]["p0"]["t2"]["mark"] = "no"
        self.click(".nm-menu summary")
        self.click("[data-do=confirm]")
        assert "Тексты ответов на них тоже пропадут." in self.text("#nomWindow")
        self.chrome.key("Escape", 27)
        del fleet["answers"]
        self.controller.said["/api/auth/me"]["role"] = "viewer"
        self.open("ru")
        self.mark()
        self.turn("tasks")
        self.click("[data-do=task][data-value=t2]")
        assert self.text(".nm-question .nm-note").count("ответила неверно") == 6
        assert not self.chrome.eval("!!document.querySelector('[data-do=answer],[data-do=answers],[data-t=nom-answers-refused]')")
        print("an unread file, a judged answer, a deleted task and a viewer OK")


if __name__ == "__main__":
    asked = argparse.ArgumentParser()
    asked.add_argument("--only", choices=("page", "password", "keys"))
    only = asked.parse_args().only
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        raise SystemExit(0)
    fleet = Fleet()
    server = PageController("benchmarks", fleet.said)
    chrome = Chrome(binary)
    try:
        if only == "keys":
            Person(chrome, server).keys()
        elif only != "password":
            person = Person(chrome, server)
            person.check_password()
            person.checks()
            person.deletion()
            person.readings()
            server.said.update(fleet.said)
            person.look()
            person.access()
            person.keys()
            person.large()
        if only not in ("page", "keys"):
            fleet = Fleet()
            vault = Vault(fleet)
            server.said.update(fleet.said)
            owner = Owner(chrome, server, vault)
            for walk in (owner.hand, owner.opened, owner.late, owner.out, owner.own, owner.changed, owner.told):
                walk()
            fleet.me["role"] = "admin"
            owner.look()
    finally:
        chrome.close()
        server.shutdown()
        server.server_close()
