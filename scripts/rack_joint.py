"""#733. Late reports, conditional starts and demand-driven previews on the local rack."""
import time

from rack_transfer import RackTransfer
from rack_targets import RackLiveTouch


class RackJoint(RackTransfer):
    full = "/api/on-demand/groups?hostId=box&transfers=1"
    plain = "/api/on-demand/groups"
    close = "#machine-edge-builds [data-drawer-close]"

    def run(self, url):
        cases = [("late", "detail"), ("auto", "detail"), ("menu", "compact"), ("closed", "detail"),
                 ("touch", "compact"), ("cancel", "detail"), ("lost", "compact"), ("changed", "detail"),
                 ("old", "compact"), ("failed-read", "detail"), ("denied", "compact"), ("revision", "detail")]
        failures = []
        for case, mode in cases:
            self.c.open(url)
            try:
                self.start(mode, "auto" if case in ("menu", "auto") else "lost" if case == "lost" else "accept", True)
                self.c.eval("next()")
                if case == "late":
                    self.late()
                elif case in ("old", "failed-read", "denied", "revision"):
                    self.preview(case)
                elif case == "closed":
                    self.closed()
                elif case in ("auto", "menu"):
                    self.automatic(case)
                else:
                    self.gesture(case)
                print("JOINT OK", case, flush=True)
            except AssertionError as error:
                print("JOINT FAIL", case, error, flush=True)
                failures.append(case)
            finally:
                print(case, self.c.eval("[probe.wire,probe.asks,probe.errors]"), flush=True)
                self.c.call("Page.close")
        assert not failures, failures

    def observed(self, count):
        wire, asks, owner = super().observed(count)
        return [event for event in wire if "/on-demand/" in event[1]], asks, owner

    def late(self):
        c = self.c
        c.eval("""node.lastSeen=40;probe.reading.groups[0].cells[0].run={state:"unknown",card:null};
          node.servers[0].requestsProcessing=1;probe.reading.groups[1].heldBy=[{cellId:row().dataset.machinePick,name:"Ghost",cards:[0]}];
          refresh().then(()=>{draw();return next()})""")
        self.drag.settle()
        self.rack.screenshot("late-unknown")
        headings = "[panel().querySelector('[data-build-summary]').textContent,document.querySelector('[data-machine-band]').textContent]"
        print("late", c.eval(headings), c.eval("panel().innerText"))
        assert all("Уточня" in s for s in c.eval(headings))
        assert c.eval("!(/в работе|Ghost/.test(panel().innerText)) && row().ariaLabel.includes('Неизвестно')")
        c.eval("""node.servers.push({...node.servers[0],cellId:"outside"});patch();next()""")
        self.rack.screenshot("late-mixed")
        width = c.eval("""(()=>{const el=panel().querySelector('[data-build-summary]');
          return [el.textContent,el.scrollWidth,el.clientWidth]})()""")
        print("mixed heading",width)
        assert "1/2" in width[0] and "Уточня" in width[0] and width[1]<=width[2], width
        c.eval("node.servers.pop();patch();next()")
        c.eval("""window.searchBox=panel().querySelector(".build-search input");
          panel().querySelector("[data-build-fold]").click();searchBox.focus();searchBox.value="absent";
          searchBox.dispatchEvent(new Event("input",{bubbles:true}));searchBox.setSelectionRange(1,3)""")
        for state, count in (("ready","1/1"), ("failed","0/1"), ("unknown","Уточня")):
            c.eval(f"probe.reading.groups[0].cells[0].run.state='{state}';refresh().then(next)")
            assert count in c.eval(headings)[0]
            assert c.eval("""document.activeElement===searchBox && searchBox.value==="absent" &&
              searchBox.selectionStart===1 && searchBox.selectionEnd===3 &&
              panel().querySelector("[data-build-fold]").ariaExpanded==="false" """)
        c.click(self.close)
        c.eval("probe.ui.latestOnDemand.at=0;probe.refreshOnDemand().then(next)")
        assert all("Уточня" in s for s in c.eval(headings))
        c.eval("node.lastSeen++;probe.ui.latestOnDemand.at=0;probe.refreshOnDemand().then(next)")
        assert "1/1" in c.eval(headings)[0]

    def preview(self, case):
        c = self.c
        changes = {
            "old": "delete probe.reading.transferVersion",
            "failed-read": "probe.beforeRead=()=>{throw Error('unreachable')}",
            "denied": "Object.assign(probe.reading.groups[1].transfers[0],{may:false,error:'Fresh refusal'})",
            "revision": "void 0",
        }
        c.eval(changes[case])
        self.invoke("menu", self.target)
        wire, asks, _ = self.observed(0)
        assert wire == [["GET",self.full,None]]*2, wire
        if case == "revision":
            assert len(asks)==1
            c.eval("""probe.reading.groups[0].cells[0].run.revision="new";
              probe.reading.groups[1].transfers[0].expected.revision="new";refresh().then(next)""")
            c.eval("confirmDelete.click();next()")
            assert self.observed(0)[1] == asks
        else:
            assert not asks
            words = c.eval("panel().innerText")
            assert ("не поддерживает" in words) == (case=="old"), words
            if case=="denied":
                assert "Fresh refusal" in words
            if case=="failed-read":
                assert "unreachable" in words

    def automatic(self, case):
        c = self.c
        if case == "auto":
            head = f'.on-demand-list-item--top[data-od-list-group="{self.target}"]'
            self.drag.take(".build-line .ui-legend-grip")
            self.rack.mouse("mouseMoved", head)
            c.eval("next()")
            self.rack.screenshot("auto-hover")
            hover = c.eval("panel().innerText")
            self.rack.mouse("mouseReleased", head)
            c.eval("next()")
        else:
            self.invoke("menu", self.target)
        wire, asks, _ = self.observed(0)
        self.rack.screenshot(case+"-question")
        for words in [*asks, *([hover] if case == "auto" else [])]:
            assert "может сама запустить" in words and "есть место" in words, words
        assert len(asks) == 1 and wire == [["GET", self.full, None]]*2, (asks, wire)
        self.confirm()

    def confirm(self):
        c = self.c
        c.eval("confirmDelete.click();confirmDelete.click();next()")
        c.eval("duplicate();next()")
        wire, asks, _ = self.observed(1)
        assert len(asks) == 1
        c.click(self.close)
        c.eval("probe.finish();next()")
        assert c.eval("!document.querySelector('#machine-edge-builds[data-open]')")
        assert self.observed(1) == (wire+[["GET",self.full,None]],asks,self.target)

    def gesture(self, case):
        c = self.c
        c.eval("probe.beforeRead=()=>new Promise(done=>probe.resume=done)")
        if case == "lost":
            self.invoke("group",self.target)
        else:
            touch = RackLiveTouch(self.rack)
            c.call("Emulation.setTouchEmulationEnabled", dict(enabled=True, maxTouchPoints=1))
            start, point = c.eval(touch.prepare+f"('{self.cell}','{self.target}')")
            touch.touch("Start",start)
            touch.touch("Move",point)
            if case == "cancel":
                touch.touch("Cancel")
            if case == "changed":
                touch.touch("End")
                c.eval("probe.reading.groups[1].on=false")
        assert self.observed(0)[:2] == ([["GET",self.full,None]]*2,[])
        c.eval("delete probe.beforeRead;probe.resume();next()")
        if case == "touch":
            state = c.eval("liveTouch.state()")
            assert state["captured"] and state["carried"] == self.cell
            touch.touch("Move", [point[0]+5,point[1]])
            touch.touch("End")
            c.eval("next()")
        if case in ("cancel","changed"):
            assert not self.observed(0)[1]
        else:
            self.confirm()

    def closed(self):
        c = self.c
        c.click(self.close)
        self.drag.settle()
        c.eval("probe.wire.length=0;probe.ui.latestOnDemand.at=0")
        start = time.monotonic()
        for i in range(19):
            if i:
                time.sleep(1)
            c.eval("probe.refreshOnDemand().then(()=>true)")
        print("closed seconds",time.monotonic()-start)
        assert self.observed(0)[0] == [["GET", self.plain, None]]*4
        c.eval("probe.beforeRead=()=>new Promise(done=>probe.resume=done)")
        c.click(self.drag.label)
        self.drag.settle()
        assert not c.eval("/не поддерж|обновите сервер/i.test(panel().innerText)")
        self.invoke("drag", self.target)
        assert self.observed(0)[:2] == ([["GET", self.plain, None]]*4+[["GET", self.full, None]],[])
        c.eval("delete probe.beforeRead;probe.resume();next()")
        self.confirm()
