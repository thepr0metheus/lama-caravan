"""#733/#734. Real rack, pointer, polling and HTTP encoding. Only the controller is a local double."""
import json
import os
import re
from urllib.parse import parse_qs, urlsplit

from rack_drop import RackDrop
from rack_targets import RackLiveTouch


class RackTransfer:
    cell = "c10000001"
    source = "g10000001"
    target = "g20000002"
    post = "/api/on-demand/group/transfer"
    # Synthetic IDs and opaque revisions, matching #734 stage 5 fix 1 events 9, 23, 44 and 54. Host is the rack stand's box. Never infer readiness from a POST.
    revisions = {"stopped": (None, "rev-test-1"),
                 "off": ("rev-test-2", "rev-test-3"),
                 "failed": ("rev-test-4", "rev-test-5")}
    fixture = r"""(async (request, revision, scenario, joint) => {
      const {ON_DEMAND:view}=await import("/static/js/on-demand-view.js");
      const {MACHINE_PICK:pick}=await import("/static/js/machine-head.js");
      const {UI_MENUS}=await import("/static/js/ui-menus.js");
      const {appConfirm,settleAppConfirm}=await import("/static/js/dialogs.js");
      document.querySelector("#confirmCancel").onclick=()=>settleAppConfirm(false);
      document.querySelector("#confirmDelete").onclick=()=>settleAppConfirm(true);
      const {ui}=await import("/static/js/state.js");
      const {errorWords}=await import("/static/js/i18n.js");
      const {refreshOnDemand}=await import("/static/js/polling.js");
      const {cellId,fromGroupId,toGroupId,expected}=request;
      const running=expected.runningCard!==null;
      const model="Qwen", name="author/Qwen", member={cellId,name,output:"mm:"+cellId,mark:running?"open":"held"};
      member.run={state:running?"ready":"stopped",card:expected.runningCard,revision:expected.revision,error:null};
      const state={asks:[],wire:[],errors:[],admin:scenario!=="viewer"};
      const busy={key:"onDemandTransferBusy",params:{cell:cellId},error:"The assembly cannot be moved yet. Refresh the groups."};
      const save={key:"onDemandTransferSave",params:{cell:cellId},error:"Could not save the groups. No transfer was made."};
      const changed={key:"onDemandTransferChanged",params:{cell:cellId},error:"The groups changed. Refresh the groups."};
      const refusal=scenario==="raw"?{key:null,params:null,error:"Controller rejected this card pair."}:busy;
      const preview={cellId,fromGroupId,may:true,expected,error:null,key:null,params:null};
      if (["busy","raw"].includes(scenario)) Object.assign(preview,refusal,{may:false,expected:null});
      const group=(id,g,cells)=>({id,hostId:node.id,on:g.on,cards:g.cards,cells,admits:[],transfers:[],
        sliceMinutes:5,waitSeconds:10,heldBy:[]});
      const from=group(fromGroupId,expected.from,[member]), to=group(toGroupId,expected.to,[]);
      for(const id of expected.to.cellIds)to.cells.push({...member,cellId:id,name:id,output:"mm:"+id});
      to.admits=[{cellId,may:false,key:"onDemandJoinOtherGroup",params:{group:fromGroupId},error:"Already a member."}];
      to.transfers=[preview];
      const reading={ok:true,transferVersion:1,groups:[from,to]};
      if(scenario==="v2")reading.transferVersion=2;
      if(scenario==="old"){delete reading.transferVersion;delete from.transfers;delete to.transfers;}
      if(scenario==="missing")to.transfers=[];
      if(scenario==="wrong-source")preview.fromGroupId="another-group";
      if(scenario==="incomplete")delete preview.expected.revision;
      if(scenario==="mismatch")preview.expected.to.cellIds=["absent"];
      if(scenario==="denied")member.run.revision="newer";
      if(scenario==="unreported")delete member.run;
      let actual=structuredClone(reading);
      const saved={ok:true,committed:true,revision,cellId,transition:!running?"none":to.on?"pending":"stopping",
        from:{groupId:from.id,on:from.on,cellIds:[]},to:{groupId:to.id,on:to.on,cellIds:[...expected.to.cellIds,cellId]}};
      const moved=structuredClone(reading);
      const movedMember=moved.groups[0].cells.pop();
      movedMember.run={revision,state:"unknown",card:null,error:null};
      if(scenario==="failed")movedMember.run={revision,state:"failed",card:null,error:"error: Model loading failed: no such thing"};
      if(scenario==="missing-run")delete movedMember.run;
      moved.groups[1].cells?.push(movedMember);
      moved.groups[1].transfers=[];
      moved.groups[1].admits=[];
      if(scenario==="dialog")for(const answer of [reading,actual,moved])answer.groups.reverse();
      window.fetch=async (path, options={})=>{
        const method=options.method||"GET";
        state.wire.push([method,String(path),options.body?JSON.parse(options.body):null]);
        if(method==="GET" && String(path).startsWith("/api/on-demand/groups")){
          if(joint)await state.beforeRead?.(path);
          const snapshot=actual;
          if(joint && !path.includes("transfers=1")){
            const plain=structuredClone(snapshot);
            delete plain.transferVersion;
            for(const g of plain.groups){ delete g.transfers; for(const c of g.cells)delete c.run; }
            return Response.json(plain);
          }
          if(scenario==="earlier" && snapshot!==moved)await new Promise(done=>{state.releaseOld=done});
          if(["delayed","earlier"].includes(scenario) && snapshot===moved)await new Promise(done=>{state.releaseRead=done});
          if(scenario==="missing-read")return Response.json({ok:true,transferVersion:1});
          if(scenario==="unknown")throw new TypeError("offline");
          return Response.json(snapshot);
        }
        if(method==="GET")return Response.json({error:"No fixture for this reading"},{status:404});
        if(method!=="POST" || path!=="/api/on-demand/group/transfer")throw Error("unexpected request "+path);
        await new Promise(done=>{state.finish=done});
        if(scenario==="save" || scenario==="changed")
          return Response.json({ok:false,committed:false,...(scenario==="save"?save:changed)},{status:scenario==="save"?500:409});
        actual=moved;
        if(["lost","unknown","missing-read"].includes(scenario))throw new TypeError("response lost");
        if(scenario==="truncated")return Response.json({ok:true,committed:true});
        return Response.json(saved);
      };
      window.addEventListener("error",e=>state.errors.push(e.message));
      window.addEventListener("unhandledrejection",e=>state.errors.push(String(e.reason)));
      const refresh=()=>refreshOnDemand(true);
      ui.latestOnDemand={answer:reading,at:Date.now()};
      ui.accountRole=state.admin?"admin":"viewer";
      node.gpus.forEach((g,i)=>g.name=i?"RTX 5090":"RTX 3090");
      const phase=running?"running":"stopped";
      node.servers=[{...node.servers[0],cellId,phase,status:phase,model,gpuMem:running?{0:1024}:{},
        slotConfig:{MODEL_FILE:"Qwen/author/Q4/qwen-Q4.gguf",MODEL_NAME:model}}];
      UI_MENUS.bind();
      if(joint)Object.assign(state,{reading:actual,ui,view,refreshOnDemand});
      view.bind(document,{selection:()=>pick.cellId,preview:joint?()=>refreshOnDemand("preview"):null,node:()=>node,admin:()=>state.admin,refresh,redraw:draw,
        name:()=>model,facts:id=>pick.cells.get(id),
        ask:(words,opts)=>{
          state.asks.push([opts?.title,words].join(" "));
          return appConfirm(words,opts);
        }});
      const panel=()=>document.querySelector(".machine-builds");
      const row=()=>panel().querySelector('[data-machine-pick="'+cellId+'"]');
      const owner=()=>row()?.closest("[data-od-list-group]")?.dataset.odListGroup;
      const next=()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done(true))));
      // The same assembly carried twice more, out of its group and into the other one: neither may add a question or a write to the move under way.
      const duplicate=()=>{
        for(const place of [{groupId:from.id,way:"out"},{groupId:to.id,way:"in"}]){
          view.drop.take(cellId,{group:running?"holds":"bench"});
          view.drop.drop(place);
          view.drop.end();
        }
      };
      // Where a hand goes to let an assembly go in the section of group `id` ("" — outside the groups): the section's part in the middle half of the
      // list. A section out of there is reached as a person does it, the pointer at the list's edge (`lean`): the list scrolls itself until it comes.
      const spot=id=>{
        const list=panel().querySelector("[data-machine-legend]"), box=list.getBoundingClientRect(), x=box.x+box.width/2;
        const rows=[...list.children].filter(el=>!el.hidden && (el.dataset.odListGroup||"")===id).map(el=>el.getBoundingClientRect());
        const part=(a,b)=>[Math.max(a,rows[0].top),Math.min(b,rows.at(-1).bottom)];
        const [from,to]=part(box.top+box.height/4,box.bottom-box.height/4);
        if(to-from>8)return {lean:false,at:[x,(from+to)/2]};
        // A thin strip (up to 8 px) is already inside the middle half. Keep leaning towards the section.
        const up=rows.at(-1).bottom<box.top+box.height/2;
        const left=up?list.scrollTop:list.scrollHeight-list.clientHeight-list.scrollTop;
        const [a,b]=part(box.top,box.bottom);
        return left<1?{lean:false,at:[x,(a+b)/2]}:{lean:true,at:[x,up?box.top+2:box.bottom-2]};
      };
      const invalidate=()=>{
        if(scenario==="role"){state.admin=false;ui.accountRole="viewer";}
        if(scenario==="phase")node.servers[0].phase="stopping";
        if(scenario==="lost-source")from.cells=[];
        if(scenario==="withdrawn")to.transfers=[];
        if(scenario==="off-now")to.on=false;
        if(scenario==="partial"){delete to.cells;actual=structuredClone(reading);draw();}
        if(scenario==="stale"){
          const fresh=structuredClone(reading);
          fresh.groups[1].cells.push({cellId:"other",name:"Other"});
          fresh.groups[1].transfers[0].expected.to.cellIds.push("other");
          actual=structuredClone(fresh);
          ui.latestOnDemand={answer:fresh,at:Date.now()};
          draw();
        }
      };
      Object.assign(window,{probe:state,panel,row,owner,next,duplicate,spot,refresh,invalidate,
        why:errorWords(scenario==="save"?save:scenario==="changed"?changed:refusal),saveWords:errorWords(save)});
      draw();
    })"""

    def __init__(self, rack):
        self.rack, self.c = rack, rack.c
        self.drag = RackDrop(rack)

    def start(self, case, joint=False):
        self.rack.prepare(1432)
        self.rack.output = os.getenv("TRANSFER_SHOTS")
        before, after = self.revisions.get(case, ("rev-test-6", "rev-test-7"))
        running = case not in ("stopped", "auto", "dialog")
        expected = {"hostId": "box", "from": dict(cards=[0], on=running, cellIds=[self.cell]),
                    "to": dict(cards=[1], on=case not in ("off", "stopped"), cellIds=[]),
                    "runningCard": 0 if running else None, "revision": before}
        if case == "dialog":
            expected["from"]["cards"] = [1]
            expected["to"] = dict(cards=[0], on=False, cellIds=[f"c2000000{i}" for i in range(5)])
        self.request = dict(cellId=self.cell, fromGroupId=self.source, toGroupId=self.target, expected=expected)
        self.c.eval(f"{self.fixture}({json.dumps(self.request)},'{after}','{case}',{json.dumps(joint)})")
        self.c.click(self.drag.label)
        self.drag.settle()
        assert self.c.eval("owner()") == self.source

    def carry(self, cell, group, finger=False, during=""):
        """Take the assembly by its six dots and let it go in the section of `group`, "" for outside the groups, with the mouse or a finger.
        `during` runs on the page while the assembly is in the hand."""
        c = self.c
        grip = f'.build-line:has([data-machine-pick="{cell}"]) .ui-legend-grip'
        self.drag.settle()
        self.drag.reveal(grip)
        if finger:
            c.call("Emulation.setTouchEmulationEnabled", dict(enabled=True, maxTouchPoints=1))

        def hand(mouse, touch, at):
            if finger:
                RackLiveTouch(self.rack).touch(touch, at)
            else:
                c.call("Input.dispatchMouseEvent", dict(type=mouse, x=at[0], y=at[1], button="left",
                                                        buttons=int(mouse != "mouseReleased"), clickCount=int(mouse != "mouseMoved")))
        start = c.eval(f"(r=>[r.x+r.width/2,r.y+r.height/2])(document.querySelector('{grip}').getBoundingClientRect())")
        hand("mousePressed", "Start", start)
        hand("mouseMoved", "Move", [start[0]+18, start[1]])
        if during:
            c.eval(during + ";next()")
        for _ in range(300):
            spot = c.eval(f"spot('{group}')")
            hand("mouseMoved", "Move", spot["at"])
            if not spot["lean"]:
                break
            c.eval("next()")
        assert not spot["lean"], (group, spot)
        hand("mouseReleased", "End", None if finger else spot["at"])
        c.eval("next()")
        if finger:
            c.call("Emulation.setTouchEmulationEnabled", dict(enabled=False))

    def invoke(self, route, target):
        if route == "touch":
            RackLiveTouch(self.rack).drag(self.cell, target)
        elif route == "drag":
            self.carry(self.cell, target)
        else:
            raise ValueError(route)
        self.c.eval("next()")

    def observed(self, count):
        data = self.c.eval("[probe.wire,probe.asks,probe.errors,writes,owner()]")
        wire, asks, errors, other, owner = data
        commands = [e for e in wire if e[0] != "GET"]
        # Python considers False equal to 0. The wire must preserve the type of card zero.
        expected = [["POST", self.post, self.request]] * count
        assert not errors and not other and json.dumps(commands, sort_keys=True) == json.dumps(expected, sort_keys=True), data
        return wire, asks, owner

    @staticmethod
    def check_read(wire):
        reads = [urlsplit(url) for method, url, _ in wire if method == "GET"]
        assert any(u.path == "/api/on-demand/groups" and parse_qs(u.query) == {"hostId":["box"], "transfers":["1"]}
                   for u in reads), wire

    incomplete = ("missing", "wrong-source", "incomplete", "mismatch", "denied", "unreported")

    def test_transfer_confirmation(self, route, case):
        c = self.c
        self.start(case)
        if case == "partial":
            # The groups came whole when the assembly was taken, and come without the members of one before it is let go.
            self.carry(self.cell, self.target, during="invalidate()")
            assert not self.observed(0)[1]
            said = c.eval(f"""panel().querySelector('[data-od-list-group="{self.target}"] .on-demand-drop-notice[role=alert]')?.innerText""")
            assert said and "Группы изменились" in said and self.cell in said, said
            assert c.eval("!row().closest('.build-line').querySelector('.ui-legend-grip')"), "no assembly can be taken now"
            return
        if case == "read":
            c.eval("refresh()")
            self.check_read(self.observed(0)[0])
            return
        if case == "viewer":
            assert c.eval("!row().closest('.build-line').querySelector('.ui-legend-grip')")
            c.eval("duplicate();next()")
        else:
            try:
                self.invoke(route, self.source if case == "same" else self.target)
            finally:
                self.observed(0)
        wire, asks, owner = self.observed(0)
        print(route,case,"before consent: 0 commands, source",owner,flush=True)
        assert owner == self.source, owner
        if case in ("viewer", "same", "old", "v2", "busy", "raw", *self.incomplete):
            assert not asks, asks
            if case in self.incomplete or case == "busy":
                self.check_read(wire)
            if case in ("busy", "raw"):
                c.eval("report();draw();next()")
                self.drag.settle()
                self.rack.screenshot(f"{route}-{case}-refused")
                if case == "busy":
                    assert c.eval("why.includes('пока нельзя перенести') && !why.includes('переходит')")
                assert c.eval("panel().innerText.includes(why)"), c.eval("[why,panel().innerText]")
            if case in ("old", "v2"):
                assert c.eval("/не поддерж|обновите сервер/i.test(panel().innerText)"), c.eval("panel().innerText")
            self.observed(0)
            return
        assert len(asks) == 1, (asks, wire, c.eval("panel().innerText"))
        assert c.eval("!confirmOverlay.hidden && document.activeElement===confirmCancel")
        words = c.eval("confirmText.innerText")
        print(route,case,"question",repr(words),flush=True)
        self.drag.settle()
        self.rack.screenshot(f"{route}-{case}-question")
        assert all(part in words for part in ("Qwen", self.cell, "3090", "5090")), words
        if case in ("off", "stopped"):
            assert re.search(r"останется выключенн", words, re.I), words
            if case == "off":
                assert "останов" in words.lower(), words
        else:
            assert re.search("перезапуск|перезапущ|запус|запущ", words, re.I), words
        if case in ("role", "stale", "phase", "withdrawn", "off-now", "lost-source"):
            c.eval("invalidate();next()")
        if case == "accept":
            c.eval("duplicate();next()")
        assert self.observed(0)[1:] == (asks, self.source)
        c.click("#confirmCancel" if case == "cancel" else "#confirmDelete")
        c.eval("next()")
        assert c.eval("confirmOverlay.hidden && !!document.querySelector('#machine-edge-builds[data-open]')")
        if case == "lost-source":
            assert self.observed(0)[1] == asks
            return
        if case in ("cancel", "role", "stale", "phase", "withdrawn", "off-now"):
            assert self.observed(0)[1:] == (asks, self.source)
            return
        assert self.observed(1)[1:] == (asks, self.source)
        c.eval("duplicate();next()")
        assert self.observed(1)[1:] == (asks, self.source)
        if case == "earlier":
            c.eval("probe.old=refresh();next()")
        c.eval("probe.finish();next()")
        if case == "earlier":
            c.eval("probe.releaseOld();probe.old.then(()=>{draw();return next()})")
        if case in ("earlier", "delayed"):
            assert self.observed(1)[2] == self.target, "POST committed but old membership still visible during GET"
            c.eval("probe.releaseRead();next()")
        wire, questions, owner = self.observed(1)
        assert questions == asks
        print(route,case,"network",[e for e in wire if "/on-demand/" in e[1]],flush=True)
        self.drag.settle()
        assert c.eval("!!document.querySelector('#machine-edge-builds[data-open]')")
        self.rack.screenshot(f"{route}-{case}-result")
        if case not in ("changed", "save"):
            self.check_read(wire[wire.index(["POST", self.post, self.request])+1:])
        if case in ("changed", "save"):
            assert owner == self.source and c.eval("panel().innerText.includes(why)"), (owner, c.eval("panel().innerText"))
        elif case in ("unknown", "missing-read"):
            assert c.eval("!panel().innerText.includes(saveWords) && /результат переноса неизвестен/i.test(panel().innerText)")
        else:
            if case in ("accept", "missing-run"):
                assert c.eval("row().ariaLabel.includes('Неизвестно') && !/Готово|GPU 0/.test(row().ariaLabel)"), c.eval("row().ariaLabel")
            if case == "failed":
                # #737: a build of a group says no state and no reason on the page; its accessible name still holds both
                assert c.eval("!panel().innerText.includes('Model loading failed') && !row().innerText.includes('Сбой') "
                              "&& row().ariaLabel.includes('Model loading failed') && row().ariaLabel.includes('Сбой')"), c.eval("row().ariaLabel")
            assert owner == self.target and c.eval("!panel().innerText.includes(saveWords)"), owner
            c.eval("report();draw();next()")
            assert self.observed(1)[2] == self.target, "membership lost on next report"

    def run(self, url):
        cases = [("touch", "accept")]
        cases.extend(("drag", case) for case in
                     ("cancel", "accept", "off", "busy", "read", "same", "viewer", "raw", "old", "v2", *self.incomplete, "partial",
                      "stopped", "delayed", "earlier", "phase", "withdrawn", "off-now", "lost-source", "truncated", "missing-read", "missing-run", "role", "stale", "changed", "save", "lost", "unknown", "failed"))
        failures = []
        for path, case in cases:
            self.c.open(url)
            try:
                self.test_transfer_confirmation(path, case)
                wire = self.c.eval("probe.wire")
                print("OK", path, case, "GET", sum(e[0] == "GET" for e in wire),
                      "POST", sum(e[0] == "POST" for e in wire), flush=True)
            except AssertionError as error:
                print("FAIL", path, case, str(error).replace("\n", " ")[:620], flush=True)
                failures.append((path, case))
            finally:
                self.c.call("Page.close")
        assert not failures, failures
