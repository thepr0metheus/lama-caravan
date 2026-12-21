"""#733/#734. Real rack, menu, pointer, polling and HTTP encoding. Only the controller is a local double."""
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
      if(scenario==="partial")delete to.cells;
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
      const duplicate=()=>{
        if(state.admin) view.drop.prepare(cellId,{groupId:from.id,way:"out"},"row");
        view.drop.take(cellId,{group:running?"holds":"bench"});
        view.drop.drop({groupId:to.id,way:"in"});
        view.drop.end();
      };
      const invalidate=()=>{
        if(scenario==="role"){state.admin=false;ui.accountRole="viewer";}
        if(scenario==="phase")node.servers[0].phase="stopping";
        if(scenario==="lost-source")from.cells=[];
        if(scenario==="withdrawn")to.transfers=[];
        if(scenario==="off-now")to.on=false;
        if(scenario==="stale"){
          const fresh=structuredClone(reading);
          fresh.groups[1].cells.push({cellId:"other",name:"Other"});
          fresh.groups[1].transfers[0].expected.to.cellIds.push("other");
          actual=structuredClone(fresh);
          ui.latestOnDemand={answer:fresh,at:Date.now()};
          draw();
        }
      };
      Object.assign(window,{probe:state,panel,row,owner,next,duplicate,refresh,invalidate,
        why:errorWords(scenario==="save"?save:scenario==="changed"?changed:refusal),saveWords:errorWords(save)});
      draw();
    })"""

    def __init__(self, rack):
        self.rack, self.c = rack, rack.c
        self.drag = RackDrop(rack)

    def start(self, mode, case, joint=False):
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
        if mode == "compact":
            self.c.click('[data-build-density="compact"]')
            self.drag.settle()
        assert self.c.eval("[panel().dataset.density,owner()]") == [mode, self.source]

    def invoke(self, route, target):
        c = self.c
        if route == "group":
            c.click(f'[data-t="on-demand-list-menu"][data-t-id="{target}"] [data-ui-menu-toggle]')
            c.click(f'[data-od-list-press="choose-in"][data-od-list-group="{target}"]')
            c.eval("next()")
            c.click(f'[data-od-list-press="move-in"][data-od-list-cell="{self.cell}"]')
        elif route == "touch":
            RackLiveTouch(self.rack).drag(self.cell, target)
        elif route == "drag":
            grip = f'.build-line:has([data-machine-pick="{self.cell}"]) .ui-legend-grip'
            head = f'.on-demand-list-item--top[data-od-list-group="{target}"]'
            self.drag.take(grip)
            self.rack.mouse("mouseMoved", head)
            self.rack.mouse("mouseReleased", head)
        else:
            c.click(f'.build-line:has([data-machine-pick="{self.cell}"]) [data-ui-menu-toggle]')
            # Allow a direct destination or a submenu, without prescribing a new class or event.
            for pattern in ("5090|перенес|перемест", "5090"):
                label = c.eval(r"""(()=>{
                  const items=[...panel().querySelectorAll(".ui-menu-list button")].filter(b=>b.getClientRects().length);
                  const choice=items.find(b=>/5090/.test(b.innerText))||items.find(b=>/PATTERN/i.test(b.innerText));
                  choice?.focus();return choice?.innerText;
                })()""".replace("PATTERN", pattern))
                assert label, ("no transfer destination in row menu", c.eval("panel().innerText"))
                # The CDP keyDown needs the carriage return to activate a native button.
                c.call("Input.dispatchKeyEvent", dict(type="keyDown", key="Enter", windowsVirtualKeyCode=13, text="\r"))
                c.call("Input.dispatchKeyEvent", dict(type="keyUp", key="Enter", windowsVirtualKeyCode=13))
                c.eval("next()")
                if "5090" in label:
                    break
        c.eval("next()")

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

    def test_transfer_confirmation(self, mode, route, case):
        c = self.c
        self.start(mode, case)
        if case == "partial":
            c.eval("duplicate();next()")
            wire, asks, _ = self.observed(0)
            assert not asks
            self.check_read(wire)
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
        print(mode,route,case,"before consent: 0 commands, source",owner,flush=True)
        assert owner == self.source, owner
        if case in ("viewer", "same", "old", "v2", "busy", "raw", *self.incomplete):
            assert not asks, asks
            if case in self.incomplete or case == "busy":
                self.check_read(wire)
            if case in ("busy", "raw"):
                c.eval("report();draw();next()")
                self.drag.settle()
                self.rack.screenshot(f"{mode}-{route}-{case}-refused")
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
        print(mode,route,case,"question",repr(words),flush=True)
        self.drag.settle()
        self.rack.screenshot(f"{mode}-{route}-{case}-question")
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
        if route == "menu" and case == "cancel":
            assert c.eval('document.activeElement.matches("[data-ui-menu-toggle]")')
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
        print(mode,route,case,"network",[e for e in wire if "/on-demand/" in e[1]],flush=True)
        self.drag.settle()
        assert c.eval("!!document.querySelector('#machine-edge-builds[data-open]')")
        self.rack.screenshot(f"{mode}-{route}-{case}-result")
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
                assert c.eval("panel().innerText.includes('Model loading failed') && row().innerText.includes('Сбой')")
            assert owner == self.target and c.eval("!panel().innerText.includes(saveWords)"), owner
            c.eval("report();draw();next()")
            assert self.observed(1)[2] == self.target, "membership lost on next report"

    def run(self, url):
        cases = [(mode, path, case) for mode in ("detail", "compact") for path in ("drag", "menu")
                 for case in ("cancel", "accept", "off", "busy")]
        cases.extend((mode, "touch", "accept") for mode in ("detail", "compact"))
        cases.extend((mode, "group", case) for mode in ("detail", "compact") for case in ("accept", "cancel", "changed"))
        cases.extend(("detail", "drag", case) for case in
                     ("read", "same", "viewer", "raw", "old", "v2", *self.incomplete, "partial",
                      "stopped", "delayed", "earlier", "phase", "withdrawn", "off-now", "lost-source", "truncated", "missing-read", "missing-run", "role", "stale", "changed", "save", "lost", "unknown", "failed"))
        failures = []
        for mode, path, case in cases:
            self.c.open(url)
            try:
                self.test_transfer_confirmation(mode, path, case)
                wire = self.c.eval("probe.wire")
                print("OK", mode, path, case, "GET", sum(e[0] == "GET" for e in wire),
                      "POST", sum(e[0] == "POST" for e in wire), flush=True)
            except AssertionError as error:
                print("FAIL", mode, path, case, str(error).replace("\n", " ")[:620], flush=True)
                failures.append((mode, path, case))
            finally:
                self.c.call("Page.close")
        assert not failures, failures
