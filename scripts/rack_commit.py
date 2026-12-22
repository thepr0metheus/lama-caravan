"""#704. What stands at the right of the train's panel: nothing until a person changes something, and then what their change will do.

The page, its panel and its pointer handlers are real (test_js_machine_rack.py). The controller is a small model of the real one: a plan is worked
out of the request itself, a save changes the record, and the board brings the record on its next reading. The words are read as a person
reads them, off the screen, and as a screen reader does, off Chrome's accessibility tree.
"""
import json
import os
import time

RESTART = "Начнёт действовать после перезапуска. Пока модель работает по-старому."
LATER = "Сохранено. Начнёт действовать после перезапуска модели."
SAVED = "Сохранено."
WEIGHING = "План считается…"
UNCHECKED = "Число не проверено: нажмите Enter."
UNPLACED = "Выберите полосу для этого числа."
SAVING = "Сохраняется…"
HELP = "Перетащите вагон или выберите вагон и полосу"
CANCEL, APPLY, RETRY = "Отменить", "Применить", "Повторить"
#: The two buttons of a change: ready to be applied, and not yet.
READY = [[CANCEL, True], [APPLY, True]]
WAITS = [[CANCEL, True], [APPLY, False]]


class RackCommit:
    """One window of the machine's page. `run` takes a case by its name; `cases` says at which windows each is worth a run."""

    cases = {"running": (1432, 1024, 393), "stopped": (1432,), "starting": (1432, 393), "fresh": (1432, 393), "refused": (1432, 393), "typed": (1432, 393), "unplaced": (1432, 393), "unplanned": (1432,),
             "stale": (1432,), "drag": (1432, 393), "keyboard": (1432,), "touch": (393,), "process": (1432,), "race": (1432,), "tongues": (1432, 1024, 393)}
    languages = ("ru", "en", "de", "es", "zh", "ar")
    less, more = '[data-train-adjust="wave0/-1"]', '[data-train-adjust="wave0/1"]'
    field = '[data-train-value="wave0"]'
    wagon = '[data-wagon="wave0"] strong'

    fixture = r"""(async ({running, commands}) => {
      const {OnDemandView}=await import("/static/js/on-demand-view.js");
      const G=2**30, train=b.train, server=node.servers[0];
      const at=value=>value && typeof value==="object" ? value : {place:"ram",value};
      Object.assign(server,{slotConfig:{MODEL_FILE:"Model/Q4.gguf",GPU:"0"},slotValues:{wave0:"30"},cacheModels:false},
        running ? {phase:"running",status:"running",pid:4100+(window.starts=(window.starts??-1)+1),startedAt:1790000000,gpuMem:{0:22528},ramBytes:31*G} : {});
      node.servers.push({cellId:"c2",phase:"stopped",status:"stopped",slotConfig:{MODEL_FILE:"Other/a.gguf",GPU:"1"},slotValues:{wave0:"7"},engineId:"E1"});
      // The controller: `held` keeps an answer until `next()`, `refusal` is what it says of the next plans, `unread` — the board does not answer.
      const box=window.box={held:false,waiting:[],refusal:null,saveRefusal:null,unread:false,asked:[],writes:[],board:0,record:null,seen:[]};
      const plan=body=>{
        const change=body.placement, values=structuredClone(body.values||{}), config={...body.config,trainLayout:{}};
        const was=at(values.wave0);
        if(change?.kind==="part") values.wave0={place:change.place,...(change.card==null?{}:{card:change.card}),value:change.value??was.value};
        if(change?.kind==="model") config.GPU=String(change.cards[0]);
        const loose=values.wave0==null, now=at(values.wave0), card=Number(config.GPU), onCard=now.place==="card";
        const gib=Number(now.value||0);
        return {parts:[{kind:"part",aliasId:"wave0",name:"Experts",part:{unit:"GiB"},bytes:72*G,now:loose?null:{place:now.place,...(onCard?{card:now.card}:{})},
            places:[{place:"card",card:0,may:true,takesValue:false},{place:"card",card:1,may:true,takesValue:false},{place:"ram",may:true,takesValue:true},
              {place:"ssd",may:false,error:"Not supported"}]}],
          train:{engineId:body.engineId||"E1",config,values,changes:change?[change.kind==="part"?{aliasId:"wave0",to:now}:{kind:"model",to:{cards:[card]}}]:[],
            argv:commands?["--gpu",config.GPU,...(onCard?["--experts-on",String(now.card)]:["--experts-gib",now.value])]:null,changedBytes:gib*G,
            layout:{cards:[card],primary:card,modes:[]},
            memory:{modelBytes:113202019848,residentExpertsBytes:onCard?null:gib*G,ramWeightsBytes:onCard?0:gib*G,ramCacheBytes:0,
              cards:[{card,weightsBytes:9*G,cacheBytes:G,totalBytes:10*G,shortGiB:0,freeMiB:21000,releaseMiB:running?10240:null}]}}};
      };
      const reply=answer=>box.held?new Promise((ok,no)=>box.waiting.push(()=>answer instanceof Error?no(answer):ok(answer)))
        :answer instanceof Error?Promise.reject(answer):Promise.resolve(answer);
      const said=refusal=>Object.assign(new Error(refusal),{error:refusal,data:{error:refusal}});
      const write=async(path,body)=>{
        if(path.endsWith("save-config")){
          box.writes.push(structuredClone(body));
          if(!box.saveRefusal) box.record={slotConfig:{...body.config},slotValues:structuredClone(body.values),engineId:body.engineId};
          return reply(box.saveRefusal?said(box.saveRefusal):{ok:true});
        }
        if(!body.train) return null;
        box.asked.push(structuredClone(body));
        return reply(box.refusal?said(box.refusal):plan(body));
      };
      train.write=write;
      // The board: its next reading carries what was saved. A poll reads the same and moves a figure.
      box.poll=()=>{ if(box.record) Object.assign(server,box.record); node.gpus[0].memoryFreeMiB--; patch(); };
      train.saved=async()=>{ box.board++; if(box.unread) throw new Error("No answer"); box.poll(); };
      box.next=async()=>{ for(const go of box.waiting.splice(0)) go(); await box.settled(); };
      box.settled=async()=>{ for(let i=0;i<8;i++) await new Promise(done=>setTimeout(done)); };
      box.process=async change=>{ Object.assign(server,change); node.gpus[0].memoryFreeMiB--; patch(); await box.settled(); };
      box.pick=async id=>{ selectCell(id); await box.settled(); };
      const panel=()=>document.querySelector("[data-machine-train]");
      const shown=el=>el.checkVisibility({visibilityProperty:true,opacityProperty:true}) && el.getBoundingClientRect().width>0;
      const flat=text=>text.replace(/\s+/g," ").trim();
      box.look=()=>{
        const side=panel().querySelector(".train-commit > div"), left=panel().querySelector(".train-commit > span");
        const buttons=[...panel().querySelectorAll(".train-commit button")].filter(shown);
        const words=[...(side?.querySelectorAll("p,span") || [])].filter(el=>shown(el) && !el.children.length && !el.closest("button")).map(el=>flat(el.innerText)).filter(Boolean);
        return {words,buttons:buttons.map(el=>[flat(el.innerText),!el.disabled]),left:left?flat(left.innerText):"",
          number:(field=>field&&(field.value||field.placeholder))(panel().querySelector('[data-train-value="wave0"]')),
          alert:[...panel().querySelectorAll('[role="alert"]')].filter(shown).map(el=>flat(el.innerText)),
          focus:document.activeElement===document.body?"body":document.activeElement.closest("[data-machine-train]")?"panel":document.activeElement.className};
      };
      const box4=el=>{ const r=el.getBoundingClientRect(), p=panel().getBoundingClientRect(); return [r.x-p.x,r.y-p.y,r.width,r.height].map(n=>Math.round(n*10)/10); };
      box.places=()=>({panel:[panel().offsetWidth,panel().offsetHeight],wagons:[...panel().querySelectorAll("[data-wagon]")].map(box4),
        lanes:[...document.querySelectorAll(".machine-rack-lanes .ui-lane")].map(box4)});
      box.pair=()=>Object.fromEntries([...panel().querySelectorAll(".train-acts button")].map(el=>[flat(el.innerText),box4(el)]));
      // Every button that comes or goes, and every moment with no wagon on the screen, between two looks.
      box.watch=()=>{ box.seen=[];
        const note=()=>box.seen.push([panel().querySelectorAll("[data-wagon]").length,panel().querySelectorAll(".train-commit button").length]);
        const list=changes=>changes.forEach(change=>[...change.addedNodes,...change.removedNodes].forEach(el=>{
          if(el.nodeType===1 && (el.matches("button") || el.querySelector("button")) && change.target.closest(".train-commit")) box.seen.push("button"); }));
        box.eye?.disconnect(); box.eye=new MutationObserver(changes=>{list(changes);note()});
        box.eye.observe(document.querySelector("#topologyLlamaServers"),{childList:true,subtree:true,characterData:true}); };
      // Whether every word of the column is on the screen whole: not cut by its own box, nor by the panel, nor under a button.
      box.cut=()=>{
        const p=panel().getBoundingClientRect(), out=[];
        const items=[...panel().querySelectorAll(".train-commit > div p,.train-commit > div span,.train-commit button")].filter(el=>shown(el) && el.innerText.trim() && (el.matches("button") || !el.children.length));
        for(const el of items){
          const range=document.createRange(); range.selectNodeContents(el);
          const ink=range.getBoundingClientRect(), own=el.getBoundingClientRect();
          if(ink.left<p.left-.5||ink.right>p.right+.5||ink.top<p.top-.5||ink.bottom>p.bottom+.5) out.push(`${el.innerText}: outside the panel`);
          if(el.scrollHeight>el.clientHeight+1||el.scrollWidth>el.clientWidth+1||ink.width>own.width+.5) out.push(`${el.innerText}: cut by its box`);
          const up=el.parentElement.closest(".train-commit > div > *"); if(up && up.scrollHeight>up.clientHeight+1) out.push(`${el.innerText}: scrolls`);
          for(const x of [ink.left+1,ink.right-1]) for(const y of [ink.top+2,ink.bottom-2]){
            const hit=document.elementFromPoint(x,y); if(!hit || !(hit===el || el.contains(hit) || hit.contains(el))) out.push(`${el.innerText}: covered`); }
        }
        return [...new Set(out)];
      };
      draw();
    })"""

    def __init__(self, rack):
        self.rack = rack
        self.c = rack.c

    def start(self, running, commands=True):
        self.c.eval(f"({self.fixture})({{running:{str(running).lower()},commands:{str(commands).lower()}}})")
        self.first, self.pair = None, {}

    # ── what a person does ─────────────────────────────────────────────────────────────────────────────────────

    def press(self, words):
        """The button a person reads by these words, pressed with the mouse."""
        at = self.c.eval(f"""(()=>{{const el=[...document.querySelectorAll('.train-commit button')].find(el=>el.innerText.trim()==={words!r});
          if(!el) return null; const r=el.getBoundingClientRect(); return [r.x+r.width/2,r.y+r.height/2]}})()""")
        assert at, f"no button «{words}»: {self.look()}"
        for kind in ("mousePressed", "mouseReleased"):
            self.c.call("Input.dispatchMouseEvent", dict(type=kind, x=at[0], y=at[1], button="left", clickCount=1))
        self.settle()

    def click(self, selector):
        self.c.click(selector)
        self.settle()

    def settle(self):
        self.c.eval("box.settled()")

    def enter(self):
        for kind in ("keyDown", "keyUp"):
            self.c.call("Input.dispatchKeyEvent", dict(type=kind, key="Enter", code="Enter", windowsVirtualKeyCode=13, **({"text": "\r"} if kind == "keyDown" else {})))
        self.settle()

    # ── what a person sees ─────────────────────────────────────────────────────────────────────────────────────

    def look(self):
        return self.c.eval("box.look()")

    def sees(self, step, words=(), buttons=(), still=True, **more):
        """The column at this step: its lines and its buttons, whole on the screen, with the wagons, the lanes and the panel where they stood."""
        seen = self.look()
        self.rack.screenshot(f"commit-{self.rack.width}-{self.case}-{step}")
        assert [seen["words"], seen["buttons"]] == [list(words), [list(b) for b in buttons]], (self.case, step, seen, list(words), list(buttons))
        for name, value in more.items():
            assert seen[name] == value, (self.case, step, name, seen[name], value)
        self.stands(step, seen, still)
        return seen

    def stands(self, step, seen, still=True):
        """Every word whole on the screen, and everything where it stood."""
        cut = self.c.eval("box.cut()")
        assert not cut, (self.case, step, cut)
        if still:
            self.keeps(step, seen)

    def keeps(self, step, seen):
        """The panel, its wagons and the lanes where they stood; each of a change's two buttons where it stood, whatever is said above."""
        places = self.c.eval("box.places()")
        self.first = self.first or places
        assert places == self.first, (self.case, step, "moved", places, self.first)
        if len(seen["buttons"]) == 2:
            for words, at in self.c.eval("box.pair()").items():
                assert at == self.pair.setdefault(words, at), (self.case, step, f"«{words}» moved", at, self.pair[words])

    def voice(self):
        """What Chrome tells a screen reader of the panel: its buttons by name, and the elements it says aloud by themselves."""
        panel = self.c.call("Runtime.evaluate", {"expression": "document.querySelector('[data-machine-train]')"})["result"]["objectId"]
        nodes = self.c.call("Accessibility.queryAXTree", {"objectId": panel})["nodes"]
        prop = lambda node, name: next((p["value"].get("value") for p in node.get("properties", []) if p["name"] == name), None)  # noqa: E731
        role = lambda node: node.get("role", {}).get("value")  # noqa: E731
        name = lambda node: " ".join((node.get("name", {}).get("value") or "").split())  # noqa: E731
        shown = [node for node in nodes if not node.get("ignored")]
        return {"buttons": [[name(n), not prop(n, "disabled")] for n in shown if role(n) in ("button", "ToggleButton")], "toggles": [name(n) for n in shown if prop(n, "pressed") is not None],
                "live": {n["backendDOMNodeId"]: self.read(n["backendDOMNodeId"]) for n in nodes if prop(n, "live") == "polite" and n.get("backendDOMNodeId")}}

    def read(self, node):
        element = self.c.call("DOM.resolveNode", {"backendNodeId": node})["object"]["objectId"]
        return self.c.call("Runtime.callFunctionOn", {"objectId": element, "functionDeclaration": "function(){return (this.innerText||this.textContent||'').replace(/\\s+/g,' ').trim()}",
                                                      "returnByValue": True})["result"]["value"]

    def says(self, words):
        """The element that says the line aloud: it was there before the line came, or a reader keeps silent."""
        live = [node for node, text in self.voice()["live"].items() if text == words]
        assert live, (self.case, words, self.voice()["live"])
        return live

    # ── the cases ──────────────────────────────────────────────────────────────────────────────────────────────

    def run(self, width, case):
        self.case = case
        height = {1432: 900, 1024: 768, 393: 852}[width]
        self.rack.prepare(width, mobile=case == "touch")
        self.c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=height, deviceScaleFactor=1, mobile=case == "touch"))
        self.c.call("Accessibility.enable")
        getattr(self, case)()

    def running(self):
        """The owner's path: a running model, one step less for the experts, «Discard», again, «Apply», the board's next reading, back to the old number."""
        for commands in (True, False):
            self.start(True, commands)
            self.c.eval("box.pick('c1')")
            self.sees("clean", left=HELP, number="30")
            self.c.eval("box.watch();box.held=true")
            self.click(self.less)
            self.sees("weighing", [WEIGHING, RESTART], WAITS, number="29")
            self.c.eval("box.next()")
            self.sees("changed", [RESTART], READY, number="29")
            self.c.eval("box.held=false")
            asked = self.c.eval("box.asked.length")
            self.press(CANCEL)
            self.sees("discarded", left=HELP, number="30")
            assert self.c.eval("[box.asked.length,'placement' in box.asked.at(-1),box.asked.at(-1).values.wave0,box.writes.length]") == [asked + 1, False, "30", 0]
            self.click(self.less)
            self.c.eval("box.held=true")
            self.press(APPLY)
            self.sees("saving", [SAVING, RESTART], [[CANCEL, False], [APPLY, False]])
            self.c.eval("box.next()")
            self.sees("saved", [LATER], left=HELP, number="29")
            assert self.c.eval("[box.writes.length,box.writes[0].values.wave0.value,box.board]") == [1, "29", 1]
            self.c.eval("box.next()")
            self.sees("read again", [LATER], number="29")
            self.c.eval("box.held=false;box.poll();box.settled()")
            self.sees("polled", [LATER])
            self.click(self.less)
            self.sees("changed again", [RESTART], READY, number="28")
            self.press(CANCEL)
            self.sees("discarded again", [LATER], number="29")
            self.click(self.more)
            self.sees("the number the process runs with", [], READY, number="30")
            self.press(APPLY)
            self.sees("nothing to wait for", [SAVED], number="30")
            assert all(wagons for wagons, _ in (seen for seen in self.c.eval("box.seen") if seen != "button")), "the wagons went off the screen"
            self.click(self.less)
            self.click(self.more)
            self.sees("there and back", [SAVED], left=HELP, number="30")
            self.click(self.less)
            self.press(APPLY)
            self.sees("saved once more", [LATER])
            self.c.eval("box.pick('c2')")
            self.sees("another model", still=False)
            self.c.eval("box.held=true;box.pick('c1')")
            self.sees("back, its plan not there yet", [LATER], still=False)
            self.c.eval("box.next()")
            self.c.eval("box.held=false")
            self.sees("back", [LATER])
            self.c.eval("draw();box.settled()")
            self.sees("the page drawn anew", [LATER])
            self.c.eval("node.servers[0].slotConfig={...node.servers[0].slotConfig,CTX_SIZE:'8192'};patch();box.settled()")
            self.sees("another window changed the settings", [LATER], still=False)
            self.c.eval("box.process({pid:5200,startedAt:1790000900})")
            self.sees("restarted", left=HELP, number="29")
            self.click(self.less)
            self.sees("changed under the new process", [RESTART], READY)
            assert self.c.eval("box.writes.length") == 3

    def stopped(self):
        """A saved model that stands: no word of a restart, before the save and after it."""
        self.start(False)
        self.c.eval("box.pick('c1')")
        self.sees("clean", left=HELP)
        self.c.eval("box.held=true")
        self.click(self.less)
        self.sees("weighing", [WEIGHING], WAITS)
        self.c.eval("box.next()")
        self.sees("changed", [], READY)
        self.c.eval("box.held=false")
        self.press(APPLY)
        self.sees("saved", [SAVED])
        self.c.eval("box.pick('c2')")
        self.c.eval("box.pick('c1')")
        self.sees("back", [SAVED])
        self.c.eval("box.process({phase:'running',status:'running',pid:4300,startedAt:1790000100,gpuMem:{0:22528}})")
        self.sees("started", left=HELP)

    def starting(self):
        """A save made while the model starts, with no process yet and with one that is not ready: the start has read the settings already, and the save
        waits for the next one."""
        for pid in ("null", "4300"):
            self.start(False)
            self.c.eval("box.process({phase:'stopped',pid:null,startedAt:null})")
            self.c.eval("box.pick('c1')")
            self.sees("stands", left=HELP, number="30")
            self.c.eval(f"Object.assign(node.servers[0],{{phase:'downloading',pid:{pid},startedAt:1790000100}});patch();box.settled()")
            self.sees("starts", left=HELP, number="30")
            self.click(self.less)
            self.sees("changed", [RESTART], READY, number="29")
            self.press(APPLY)
            self.sees("saved", [LATER], left=HELP, number="29")
            self.c.eval(f"box.process({{phase:'loading',pid:{pid}}})")
            self.sees("loads", [LATER], number="29")
            self.c.eval("box.process({phase:'running',pid:4300})")
            self.sees("runs", [LATER], number="29")
            self.click(self.more)
            self.sees("the number it runs with", [], READY, number="30")
            self.press(APPLY)
            self.sees("nothing to wait for", [SAVED], number="30")
            self.click(self.less)
            self.press(APPLY)
            self.sees("saved once more", [LATER], number="29")
            self.c.eval("box.process({phase:'stopped',pid:null,startedAt:null})")
            self.sees("stopped", left=HELP, number="29")
            self.c.eval("box.process({phase:'resolving',startedAt:1790009000})")
            self.sees("started again", left=HELP, number="29")
            self.click(self.more)
            self.press(APPLY)
            self.sees("what the process before ran is nothing to it", [LATER], number="30")

    def process(self):
        """The line lives with the process it was said of: a silence of the machine does not end it, another process does."""
        self.start(True)
        self.c.eval("box.pick('c1')")
        self.click(self.less)
        self.press(APPLY)
        self.sees("saved", [LATER])
        self.c.eval("box.process({startedAt:null})")
        self.sees("no word of the start", [LATER])
        self.c.eval("box.process({startedAt:1790000000,phase:'unknown',pid:null})")
        self.sees("the machine is silent", [])
        self.c.eval("box.process({phase:'running',pid:4100})")
        self.sees("the same process", [LATER])
        self.c.eval("box.process({startedAt:1790000500})")
        self.sees("the same number, another process", left=HELP)

    def race(self):
        """The board's poll brings the saved record before the save is answered, or cannot be read after it: the save is said, and refused by nothing."""
        self.start(True)
        self.c.eval("box.pick('c1')")
        self.click(self.less)
        self.sees("changed", [RESTART], READY)
        self.c.eval("box.watch();box.held=true")
        self.press(APPLY)
        self.c.eval("box.poll();box.settled()")
        self.sees("read before the answer", [SAVING, RESTART], [[CANCEL, False], [APPLY, False]])
        self.c.eval("box.next()")
        self.sees("answered", [LATER], number="29")
        self.c.eval("box.next();box.held=false")
        self.sees("weighed", [LATER], number="29")
        assert self.c.eval("box.seen.filter(seen=>seen!=='button').every(([wagons])=>wagons===2)"), "the wagons went off the screen"
        self.click(self.less)
        self.c.eval("box.unread=true")
        self.press(APPLY)
        self.sees("saved, the board not read", [LATER], left=HELP, number="28", alert=[])
        self.c.eval("box.unread=false;box.poll();box.settled()")
        self.sees("read at last", [LATER], left=HELP, number="28")

    def draft(self, values):
        """A new assembly, saved nowhere yet, with these values."""
        self.start(False)
        self.c.eval("""(async values=>{
          const {MachinePlan}=await import('/static/js/machine-plan.js');
          b.assembly.fix({host:'box',runner:'llama-server',file:'x.gguf',values});
          b.launch=()=>b.assembly.read();
          b.launchAliases=()=>null;
          b.plan=new MachinePlan();
          b.redraw=()=>{ draw(); };
          b.train.config=async launch=>({build:{laid:fields=>({config:{MODEL_FILE:launch.file,GPU:'0',...fields},values:launch.values,engineId:'E1'}),
            placed:train=>({laid:()=>({config:train.config,values:train.values,engineId:'E1'})})}});
          b.mountTrain(document);
          await box.settled();
        })""" + f"({json.dumps(values)})")

    def unplaced(self):
        """Enter checks a number in the lane its part stands in. A part with no lane yet, or on a card that takes no number, wants a lane first."""
        self.draft({})
        self.sees("clean", number="Значение")
        self.click(self.field)
        self.c.key("2", 50)
        self.sees("one figure", [UNPLACED], WAITS, number="2")
        self.c.key("4", 52)
        asked = self.c.eval("box.asked.length")
        self.enter()
        self.sees("Enter has no lane to check it in", [UNPLACED], WAITS, number="24")
        assert self.c.eval("box.asked.length") == asked and self.c.eval(f"document.activeElement===document.querySelector('{self.field}')")
        self.click(self.wagon)
        self.click('[data-t-id="ram"] .ui-lane-line')
        self.sees("in a lane that takes it", [], READY, number="24")
        self.start(True)
        self.c.eval("box.pick('c1')")
        self.rack.drag(self.wagon, '[data-t-id="gpu-1"] .ui-lane-line')
        self.settle()
        self.first = None
        self.sees("on a card", [RESTART], READY)
        self.click(self.field)
        self.c.eval("document.activeElement.select()")
        self.c.key("7", 55)
        self.enter()
        self.sees("a number the card takes not", [UNPLACED, RESTART], WAITS, number="7")
        self.press(CANCEL)
        self.sees("discarded", left=HELP, number="30")

    def fresh(self):
        """A new assembly: its parts are laid with the same two buttons, and nothing is said of a restart or of a save."""
        self.draft({"wave0": "30"})
        self.sees("clean")
        self.c.eval("box.held=true")
        self.click(self.less)
        self.sees("weighing", [WEIGHING], WAITS)
        self.c.eval("box.next()")
        self.sees("changed", [], READY, number="29")
        self.press(CANCEL)
        self.c.eval("box.next();box.held=false")
        self.sees("discarded", number="30")
        self.click(self.less)
        self.sees("changed again", [], READY)
        self.c.eval("[...document.querySelectorAll('.train-commit button')].at(-1).focus();box.watch();void 0")
        self.enter()
        self.sees("applied", number="29", focus="panel")
        assert self.c.eval("b.plan.on && b.plan.train.values.wave0.value==='29' && !box.writes.length")
        assert self.c.eval("box.seen.filter(seen=>seen!=='button').every(([wagons])=>wagons===2)"), "the wagons went off the screen"

    def refused(self):
        """The controller refuses a plan, then a save: its words stand by the buttons, the change can be discarded, and nothing says «Saved»."""
        self.start(True)
        self.c.eval("box.pick('c1')")
        no = "Шестнадцать слоёв не помещаются на эту карту."
        self.c.eval(f"box.refusal={no!r}")
        self.click(self.less)
        self.sees("plan", [no], WAITS, alert=[no])
        self.c.eval("box.refusal=null")
        self.press(CANCEL)
        self.sees("discarded", left=HELP, number="30")
        self.click(self.wagon)
        self.click('[data-t-id="cache"] .ui-lane-line')
        self.sees("a lane that takes no part", ["Not supported"], WAITS)
        self.press(CANCEL)
        self.sees("discarded the lane", left=HELP)
        self.click(self.less)
        self.c.eval(f"box.saveRefusal={no!r}")
        self.press(APPLY)
        self.sees("save", [no], WAITS, alert=[no], number="29")
        self.press(CANCEL)
        self.sees("discarded the save", left=HELP, number="30")
        long = "Контроллер отказал этому размещению. " * 12
        self.c.eval(f"box.saveRefusal=null;box.refusal={long!r}")
        self.click(self.less)
        seen = self.look()
        assert seen["buttons"] == WAITS, seen
        self.keeps("a refusal longer than the column", seen)

    def typed(self):
        """The first figure typed brings the buttons, and the field keeps the keyboard and its caret at every figure and at every answer."""
        self.start(True)
        self.c.eval("box.pick('c1')")
        self.sees("clean")
        self.c.eval(f"window.typed=document.querySelector('{self.field}');typed.focus();void 0")
        self.c.key("2", 50)
        self.sees("one figure", [UNCHECKED, RESTART], WAITS, number="2")
        for key, number in (("4", "24"), ("5", "245")):
            self.c.key(key, ord(key))
            self.sees(f"typed {number}", [UNCHECKED, RESTART], WAITS, number=number)
            assert self.c.eval("document.activeElement===typed && typed.isConnected"), number
        self.c.key("Backspace", 8)
        assert self.look()["number"] == "24"
        asked = self.c.eval("box.asked.length")
        self.enter()
        self.sees("checked", [RESTART], READY, number="24")
        assert self.c.eval("document.activeElement===typed") and self.c.eval("box.asked.length") == asked + 1
        self.c.eval("typed.select()")
        for key in "30":
            self.c.key(key, ord(key))
            assert self.c.eval("document.activeElement===typed && typed.isConnected"), key
        self.sees("the saved number, unchecked", [UNCHECKED, RESTART], WAITS, number="30")
        self.enter()
        self.sees("the saved number", left=HELP, number="30")
        assert self.c.eval("document.activeElement===typed")
        self.c.eval("typed.select()")
        self.c.key("3", 51)
        self.sees("a figure of the saved number", [UNCHECKED, RESTART], WAITS, number="3")
        self.c.key("0", 48)
        self.sees("the saved number typed again", left=HELP, number="30")
        assert self.c.eval("document.activeElement===typed") and not self.c.eval("box.writes.length")
        # An iPhone and a screen reader press a button and leave the keyboard in the field: it says what stands, not what was discarded.
        for words, line, number in ((CANCEL, [], "30"), (APPLY, [LATER], "24")):
            self.c.eval("typed.select()")
            self.c.key("2", 50)
            self.c.key("4", 52)
            if words == APPLY:
                self.enter()
            self.c.eval(f"[...document.querySelectorAll('.train-commit button')].find(el=>el.innerText.trim()==={words!r}).click();box.settled()")
            self.sees(f"«{words}» with the keyboard in the field", line, left=HELP, number=number)
            assert self.c.eval("[document.activeElement===typed,typed.value,typed.placeholder]") == [True, "", number], words

    def unplanned(self):
        """No plan: only «Try again», and no button at all while the first one is counted."""
        self.start(True)
        self.c.eval("box.held=true;box.refusal='Нет ответа машины.';box.pick('c1')")
        self.sees("first plan", still=False)
        self.c.eval("box.next()")
        seen = self.sees("failed", [], [[RETRY, True]], still=False)
        assert self.c.eval("document.querySelector('[data-machine-train]').innerText.includes('Нет ответа машины.')"), seen
        self.c.eval("box.refusal=null;box.held=false")
        self.press(RETRY)
        self.sees("counted", left=HELP)

    def stale(self):
        """A plan that could not be counted anew: «Try again» by itself, or in the place of «Apply» beside the person's change."""
        self.start(True)
        self.c.eval("box.pick('c1')")
        self.sees("clean")
        self.c.eval("box.refusal='Нет ответа машины.';box.poll();box.settled()")
        self.sees("unchanged", [], [[RETRY, True]], left="Нет ответа машины.")
        self.c.eval("box.watch();box.poll();box.settled()")
        self.sees("asked again by the poll", [], [[RETRY, True]])
        assert "button" not in self.c.eval("box.seen"), "the button blinks at every poll"
        self.c.eval("box.refusal=null")
        self.press(RETRY)
        self.sees("fresh", left=HELP)
        self.click(self.less)
        self.c.eval("box.refusal='Нет ответа машины.';box.poll();box.settled()")
        self.sees("changed", ["Нет ответа машины."], [[CANCEL, True], [RETRY, True]])
        self.c.eval("box.refusal=null")
        self.press(RETRY)
        self.sees("changed and fresh", [RESTART], READY)
        self.press(APPLY)
        self.sees("saved", [LATER])
        self.c.eval("box.refusal='Нет ответа машины.';box.poll();box.settled()")
        self.sees("saved and stale", [LATER], [[RETRY, True]])

    def drag(self):
        """A wagon over the lanes: the buttons are the same ones from the press to the release, whether there were any or not."""
        self.start(True)
        self.c.eval("box.pick('c1')")
        self.sees("clean")
        lanes = ['[data-t-id="gpu-1"] .ui-lane-line', '[data-t-id="cache"] .ui-lane-line', '[data-t-id="gpu-0"] .ui-lane-line', '.train-head b', '[data-t-id="gpu-1"] .ui-lane-line']
        for step, buttons, words in (("nothing changed", [], []), ("a number changed", READY, [RESTART])):
            if buttons:
                self.click(self.less)
                self.sees(step, words, buttons)
            self.c.eval("box.watch()")
            self.rack.mouse("mousePressed", self.wagon)
            for lane in lanes:
                self.rack.mouse("mouseMoved", lane)
                self.settle()
                seen = self.look()
                assert [seen["words"], seen["buttons"]] == [words, buttons], (step, lane, seen)
            assert "button" not in self.c.eval("box.seen"), (step, "the buttons blink under the drag")
            self.c.key("Escape", 27)
            self.rack.mouse("mouseReleased", lanes[0])
            self.settle()
            self.sees(step + ", let go with Escape", words, buttons)
        self.press(CANCEL)
        for lane, words, buttons in ((lanes[1], ["Not supported"], WAITS), (".train-head b", [], []), (lanes[0], [RESTART], READY)):
            self.rack.drag(self.wagon, lane)
            self.settle()
            seen = self.look()
            assert [seen["words"], seen["buttons"]] == [words, buttons], (lane, seen)
        self.press(CANCEL)
        self.c.eval("box.held=true")
        self.rack.drag(self.wagon, lanes[0])
        self.settle()
        self.sees("dropped, its plan on its way", [WEIGHING, RESTART], WAITS)
        self.rack.mouse("mousePressed", self.wagon)
        self.rack.mouse("mouseMoved", lanes[0])
        self.c.key("Escape", 27)
        self.rack.mouse("mouseReleased", lanes[0])
        self.settle()
        self.sees("taken up again and let go with Escape", left=HELP)
        self.c.eval("box.next();box.held=false")
        self.sees("the answer nobody waits for", left=HELP)

    def keyboard(self):
        """The button goes and the keyboard stays in the panel, on nothing that opens a hint; the new line is said by an element that was there."""
        self.start(True)
        self.c.eval("box.pick('c1')")
        self.click(self.less)
        self.sees("changed", [RESTART], READY)
        assert self.voice()["buttons"][-2:] == READY and not {CANCEL, APPLY} & set(self.voice()["toggles"]), self.voice()
        self.says(RESTART)
        for words, line in ((CANCEL, ""), (APPLY, LATER), (CANCEL, LATER)):
            if words != CANCEL or line:
                self.click(self.less)
            listened = set(self.voice()["live"])
            self.c.eval(f"[...document.querySelectorAll('.train-commit button')].find(el=>el.innerText.trim()==={words!r}).focus();void 0")
            self.enter()
            self.sees(f"after «{words}»", [line] if line else [], focus="panel")
            assert self.c.eval("""(()=>{const el=document.activeElement, r=document.querySelector('.train-head');
              return !el.matches('.train-head') && getComputedStyle(r,'::after').content==='none'})()"""), "the hint of the head stands open"
            if line:
                assert set(self.says(line)) <= listened, "the line is said by a new element: a screen reader keeps silent"
            self.c.eval("box.poll();box.settled()")
            assert self.look()["focus"] == "panel", "the poll took the keyboard away"
            self.c.eval("draw();box.settled()")
            assert self.look()["focus"] == "panel", "a page drawn anew took the keyboard away"
            self.c.key("Tab", 9)
            assert self.c.eval("document.activeElement===document.querySelector('.train-head')"), "the next Tab does not go on from the panel"
            self.c.eval("document.activeElement.blur()")

    def touch(self):
        """The same path under a finger."""
        self.c.call("Emulation.setTouchEmulationEnabled", dict(enabled=True, maxTouchPoints=1))
        self.start(True)
        self.c.eval("box.pick('c1')")
        self.sees("clean", left=HELP)

        def tap(expression):
            at = self.c.eval(f"(()=>{{const r=({expression}).getBoundingClientRect();return {{x:r.x+r.width/2,y:r.y+r.height/2}}}})()")
            self.c.call("Input.dispatchTouchEvent", dict(type="touchStart", touchPoints=[at]))
            self.c.call("Input.dispatchTouchEvent", dict(type="touchEnd", touchPoints=[]))
            self.settle()
        button = "[...document.querySelectorAll('.train-commit button')].find(el=>el.innerText.trim()==={!r})"
        tap(f"document.querySelector('{self.less}')")
        self.sees("changed", [RESTART], READY, number="29")
        tap(button.format(CANCEL))
        self.sees("discarded", left=HELP, number="30")
        tap(f"document.querySelector('{self.less}')")
        tap(button.format(APPLY))
        self.sees("saved", [LATER], number="29", focus="panel")
        self.c.eval("box.process({pid:5200,startedAt:1790000900})")
        self.sees("restarted", left=HELP)

    def tongues(self):
        """Every state in every language of the page: nothing is cut, covered or moved, and no word of the change is left in another language."""
        for lang in self.languages:
            self.start(True)
            self.c.eval(f"setLang('{lang}').then(()=>{{document.documentElement.lang='{lang}';document.documentElement.dir='{'rtl' if lang == 'ar' else 'ltr'}';draw()}})")
            self.c.eval("box.pick('c1')")
            states = []

            def state(name):
                seen = self.look()
                self.rack.screenshot(f"commit-{self.rack.width}-{lang}-{name}")
                self.stands((lang, name), seen)
                states.append([name, seen["words"], seen["buttons"]])
            state("clean")
            self.c.eval("box.held=true")
            self.click(self.less)
            state("weighing")
            self.c.eval("box.next();box.held=false")
            state("changed")
            self.c.eval(f"window.typed=document.querySelector('{self.field}');typed.focus();typed.select();void 0")
            self.c.key("7", 55)
            self.settle()
            state("typed")
            self.enter()
            self.rack.drag(self.wagon, '[data-t-id="gpu-1"] .ui-lane-line')
            self.settle()
            self.c.eval(f"document.querySelector('{self.field}').focus();document.activeElement.select()")
            self.c.key("8", 56)
            self.settle()
            state("unplaced")
            self.press(states[-1][2][0][0])
            self.click(self.less)
            self.c.eval("box.refusal='x';box.poll();box.settled()")
            state("stale")
            self.c.eval("box.refusal=null;box.poll();box.settled();box.held=true")
            self.c.eval("[...document.querySelectorAll('.train-commit button')].at(-1).click();box.settled()")
            state("saving")
            self.c.eval("box.next()")
            state("saved")
            self.c.eval("box.next();box.held=false")
            said = {name: (words, buttons) for name, words, buttons in states}
            print(self.rack.width, lang, said)
            assert said["clean"] == ([], []) and len(said["changed"][0]) == 1 and len(said["changed"][1]) == 2 and len(said["typed"][0]) == len(said["unplaced"][0]) == 2, (lang, said)
            assert len(said["saved"][0]) == 1 and not said["saved"][1] and all(on for _, on in said["changed"][1]), (lang, said)
            if lang == "ru":
                assert said["changed"] == ([RESTART], READY) and said["saved"] == ([LATER], []), said
            else:
                assert not {RESTART, LATER, UNCHECKED, UNPLACED, WEIGHING, SAVING} & {w for words, _ in said.values() for w in words}, (lang, said)

    @classmethod
    def run_cases(cls, make, url, only=None):
        """Each case in a page of its own. `make`: a rack test over the open Chrome."""
        import traceback
        failures, began = [], time.time()
        for case, widths in cls.cases.items():
            if only and case not in only:
                continue
            for width in widths:
                rack = make()
                rack.c.open(url)
                try:
                    cls(rack).run(width, case)
                    print("OK", "commit", case, width)
                except Exception as error:  # noqa: BLE001 — every case is run, and the list of what failed is the answer
                    if os.getenv("RACK_TRACE"):
                        traceback.print_exc()
                    failures.append((case, width, str(error)[:600]))
                    print("FAILED", "commit", case, width, str(error)[:600])
                finally:
                    rack.c.call("Page.close")
        print(f"commit: {time.time() - began:.0f} s")
        assert not failures, f"{len(failures)} cases failed: " + "; ".join(f"{case} {width}" for case, width, _ in failures)
