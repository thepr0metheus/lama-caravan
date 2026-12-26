#!/usr/bin/env python3
"""Exercise /benchmarks with a synthetic fleet in Chrome. Run after changes to nomination rows, dialogs or styles."""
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
                         sources={"aa_index":dict(at=100000,numbers={"p0":12})},
                         nominations={"all":dict(id="all",order=0,source="aa_index"),"code":dict(id="code",order=1)},
                         scores={"all":row, "code":row})
        self.data["nominations"]["code"]["last"] = dict(id=1,action="tasks",by=dict(name="Green"),at=100000,added=5,removed=1)
        self.said["/api/nominations"] = self.data
        self.said["/api/auth/agents"] = dict(accounts=[
            dict(name=name,tokenState=state,grants=[dict(action="nominations.write")])
            for name,state in [("Green","active"),("Amber","expired"),("Grey","revoked")]])
        self.said["POST /api/nominations/brief"] = lambda body: (200,dict(text="Draft "+body["name"]))


class Person(PageInChrome):
    def __init__(self, chrome, server):
        super().__init__(chrome, server, 'document.body?.dataset.tState==="ready" && document.querySelector(".nm-row")')

    def click(self, selector):
        if selector != ".nm-menu summary" and self.chrome.eval(f"!!document.querySelector('{selector}')?.closest('.nm-menu:not([open])')"):
            self.click(".nm-menu summary")
        self.wait(f"document.querySelector('{selector}')")
        self.chrome.eval(f"document.querySelector('{selector}').scrollIntoView({{block:'center'}})")
        self.chrome.click(selector)

    def fit(self):
        bad = self.chrome.eval("""[...document.querySelectorAll('.nom,.nom *')].filter(e=>{
          const r=e.getBoundingClientRect();
          return r.width>0 && (r.left< -1 || r.right>innerWidth+1 || (e.clientWidth && e.scrollWidth>e.clientWidth+2 && !e.matches('input,textarea,select')));
        }).map(e=>[e.tagName,e.className,e.clientWidth,e.scrollWidth]).slice(0,5)""")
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
                self.dialogs()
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
        data["scores"]["front"] = dict(total=0,scored=[],fresh=0,scores=[],pairs=[])
        source = dict(loading=True,at=110000,numbers={"p0":52.72},ratings={"p0":1371.9})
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
        assert "loop −1" in text(".nm-detail") and "поровну" in text(".nm-detail")
        assert "5 из 5" in text(".nm-duo") and "Общих заданий" not in text(".nm-pair")
        self.click('[data-do=open][data-value=all]')
        assert "Код 6, Логика 1" in text(".nm-detail")
        assert self.chrome.eval("[...document.querySelectorAll('.nm-menu [data-do]')].map(b=>b.dataset.do)") == ["hide"]
        print("Retry, scores, versions, folder, pair, empty category, group and summary OK")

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


if __name__ == "__main__":
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        raise SystemExit(0)
    fleet = Fleet()
    server = PageController("benchmarks", fleet.said)
    chrome = Chrome(binary)
    try:
        person = Person(chrome, server)
        person.deletion()
        person.readings()
        server.said.update(fleet.said)
        person.look()
        person.access()
        person.large()
    finally:
        chrome.close()
        server.shutdown()
        server.server_close()
