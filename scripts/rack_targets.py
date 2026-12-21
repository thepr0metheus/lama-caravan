"""#733 stage 4. Hit-test the real machine drawer with native pointer and keyboard events."""
import os
import traceback

from rack_drop import RackDrop


class RackTargets(RackDrop):
    grip = '.build-line:has([data-machine-pick="c16061d59"]) .ui-legend-grip'
    member = '.build-line:has([data-machine-pick="c2"]) .ui-legend-grip'
    setup = """(async()=>{
      const {UI_MENUS}=await import('/static/js/ui-menus.js');
      const {MACHINE_PICK:pick}=await import('/static/js/machine-head.js');
      const {t}=await import('/static/js/i18n.js');
      UI_MENUS.bind();
      const panel=()=>document.querySelector(".machine-builds");
      const list=()=>panel().querySelector("[data-machine-legend]");
      const fold=()=>panel().querySelector('[data-build-fold="lower"]');
      const box=e=>e.getBoundingClientRect();
      const next=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r(true))));
      const keys=()=>[...list().children].map(e=>e.dataset.legendKey);
      const shape=outside=>{
        const head=outside?panel().querySelector('[data-t-id="outside"]'):fold().closest(".on-demand-list-top");
        const row=outside?panel().querySelector('.build-outside'):panel().querySelector('[data-od-list-group="lower"].on-demand-list-item--in:not([hidden])');
        const last=outside?panel().querySelector('.build-outside.last')||head:panel().querySelector('[data-od-list-group="lower"].on-demand-list-item--end');
        const a=box(head), b=box(last), d=box(row||last);
        return {header:[a.x+15,a.y+a.height/2],row:[d.x+d.width/2,d.y+d.height/2],
          free:[d.right-2,d.y+d.height/2],gap:[b.x+16,d.top-.5],bottom:[b.x+22,b.bottom-.5],
          bounds:[a.top,b.bottom],scroll:list().scrollTop};
      };
      const filter=q=>{const input=panel().querySelector("input[type=search]");input.value=q;input.dispatchEvent(new Event("input",{bubbles:true}))};
      const notice=()=>panel().querySelector('.on-demand-drop-notice');
      Object.assign(window,{pick,t,panel,list,fold,box,next,keys,shape,filter,notice});
    })()"""

    def run_cases(self, url):
        failed = []
        self.rack.output = os.getenv("TARGET_SHOTS")
        for mode in ("detail", "compact"):
            for case in ("full", "empty", "folded", "outside", "outside-empty", "stale", "member_shift", "refusal",
                         "keyboard", "cancel", "edges", "touch", "touch_update", "touch_abort",
                         "touch_lost", "touch_gone", "touch_revoke", "touch_blur", "scroll", "threshold"):
                self.c.open(url)
                try:
                    self.start(mode, case)
                    if case in ("full", "empty", "folded", "outside", "outside-empty"):
                        self.test_whole_target(case)
                    else:
                        getattr(self, "test_" + ("refusal_stays" if case == "refusal" else case))()
                    assert self.c.eval("!errors.length"), self.c.eval("errors")
                    print("OK", mode, case, flush=True)
                except Exception:
                    traceback.print_exc()
                    print("FAIL", mode, case, flush=True)
                    failed.append((mode, case))
                finally:
                    self.c.call("Page.close")
        assert not failed, failed

    def start(self, mode, case):
        self.size = mode + "-" + case
        c = self.c
        self.rack.prepare(1432)
        self.resize(1432, 952)
        c.eval(self.fixture)
        c.eval(self.setup)
        c.eval("""lower.admits=[{cellId:conflict.cellId,may:true}];window.agree=true;draw()""")
        c.click(self.label)
        self.settle()
        if mode == "compact":
            c.click('[data-build-density="compact"]')
        self.settle()
        assert c.eval("panel().dataset.density") == mode

    def resize(self, width, height):
        self.c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=height, deviceScaleFactor=1, mobile=False))

    def mouse(self, point, kind="mouseMoved"):
        self.c.call("Input.dispatchMouseEvent", dict(type=kind, x=point[0], y=point[1], button="left",
                                                     buttons=int(kind != "mouseReleased"), clickCount=int(kind != "mouseMoved")))

    def test_whole_target(self, case):
        c = self.c
        outside = case.startswith("outside")
        if case == "empty":
            c.eval("lower.cells=[];draw()")
        if case == "folded":
            c.click('[data-build-fold="lower"]')
        if case == "outside-empty":
            c.eval("node.servers=node.servers.filter(s=>['c2','c3','c4'].includes(s.cellId));draw()")
        self.settle()
        shape = "shape(" + str(outside).lower() + ")"
        before = c.eval(shape)
        keys = c.eval("keys()")
        self.take(self.member if outside else self.grip)
        label = "out" if outside else "in"
        c.eval("window.agree=false")
        for count,part in enumerate(["header", "row", "free", "gap", "bottom"]):
            if count:
                self.take(self.member if outside else self.grip)
            self.mouse(before[part])
            over = c.eval("view.drop.carry?.over")
            print(self.size, part, before[part], over, flush=True)
            assert over == dict(groupId="lower", way=label), (part, over, before)
            assert c.eval("keys()") == keys and c.eval(shape)["bounds"] == before["bounds"]
            assert c.eval("notice()?.role==='status' && notice().innerText.length>8 && !writes.length")
            assert c.eval("events") == ["confirm"] * count
            frame = c.eval("""(()=>{const el=panel().querySelector('[data-od-over]');
              const style=getComputedStyle(el,'::after');
              return [parseFloat(style.height),style.borderStyle,style.borderWidth]})()""")
            assert abs(frame[0]-(before["bounds"][1]-before["bounds"][0]))<=1 and frame[1:]==["solid","2px"],frame
            if part != "bottom":
                self.mouse(before[part],"mouseReleased")
                c.eval("next()")
                assert c.eval("events") == ["confirm"] * (count+1)
                assert c.eval("!writes.length && !notice() && !pick.cellId")
        c.eval("window.agree=true")
        self.rack.screenshot(self.size)
        self.mouse(before["bottom"], "mouseReleased")
        c.eval("next()")
        action, cell = ("remove", "c2") if outside else ("add", "c16061d59")
        assert c.eval("events") == ["confirm"] * 5 + ["refresh", "reread"]
        assert c.eval("writes") == [["/api/on-demand/group/" + action, dict(groupId="lower", cellId=cell)]]

    def test_member_shift(self):
        # #733. Dragging a stopped member used to insert a second exit above the groups.
        c = self.c
        c.eval("""(()=>{
          const upper=view.read().answer.groups[0];
          const {cell,twin,name}=conflict.params;
          node.servers=node.servers.filter(s=>[cell,twin].includes(s.cellId))
            .map(s=>({...s,phase:'stopped',status:'stopped',gpuMem:{},ramBytes:null}));
          upper.on=false;
          upper.cells=[{cellId:cell,name,mark:'held',run:{state:'stopped',card:null,revision:null,error:null}}];
          upper.transfers=[];
          lower.cells=[];
          lower.heldBy=[];
          lower.admits=[{cellId:cell,may:false,key:'onDemandJoinOtherGroup'}];
          lower.transfers=[{...conflict,fromGroupId:upper.id,expected:null}];
          view.read=()=>({answer:{ok:true,transferVersion:1,groups:[upper,lower]}});
          draw();
        })()""")
        self.settle()
        before = self.measure("before")
        self.take(self.grip)
        taken = self.measure("taken")
        point = c.eval("shape(false).header")
        self.mouse(point)
        hover = self.measure("hover")
        self.mouse(point, "mouseReleased")
        c.eval("next()")
        after = self.measure("after")
        c.eval("report();draw();next()")
        self.settle()
        updated = self.measure("updated")
        for data in (taken, hover, after, updated):
            assert max(abs(a-b) for a,b in zip(before["bounds"], data["bounds"])) <= 1, data
        for data, role in ((hover, "status"), (after, "alert"), (updated, "alert")):
            assert data["visible"] and data["role"] == role and not data["writes"], data
            words = c.eval("[conflict.cellId,conflict.params.twin,conflict.params.name]")
            assert all(word in data["notice"] for word in (*words, "MODEL_NAME")), data
        assert c.eval("!events.length && !lower.cells.length && view.read().answer.groups[0].cells[0].cellId===conflict.cellId")

    def test_refusal_stays(self):
        c = self.c
        for key in ("onDemandJoinTwin", "onDemandJoinMachineTwin"):
            c.eval(f"conflict.key='{key}';lower.admits=[conflict];draw()")
            self.take(self.grip)
            dest = c.eval("shape(false).header")
            self.mouse(dest)
            self.mouse(dest, "mouseReleased")
            c.eval("filter('not-in-this-list')")
            c.click('[data-build-fold="lower"]')
            c.eval("report();draw();next()")
            self.settle()
            data = self.measure(key)
            assert data["visible"] and data["held"] and data["role"] == "alert"
            assert c.eval("""notice().innerText.includes(t(conflict.key,conflict.params)) &&
              ['c16061d59','cb168c6cc','qwen3.8-fn-ud-q4_k_xl.basalt','MODEL_NAME','5090'].every(s=>notice().innerText.includes(s))
              && !writes.length && !events.length && fold().ariaExpanded==='false'"""), data
            c.eval("notice().querySelector('button').focus()")
            c.key(" ",32)
            assert c.eval("!notice()")
            c.eval("filter('');fold().click()")

    def test_stale(self):
        c = self.c
        self.take(self.grip)
        point = c.eval("shape(false).header")
        self.mouse(point)
        c.eval("lower.cells.push({cellId:'new',name:'other'});draw();next()")
        self.mouse(point, "mouseReleased")
        assert c.eval("!writes.length && !events.includes('confirm')"), c.eval("events")

        # No move event between a redraw and release. Do not send to either the old or new target.
        c.eval("lower.cells.pop();draw()")
        self.take(self.grip)
        self.mouse(point)
        c.eval("list().querySelector('.on-demand-list-item--top[data-od-list-group=upper]').style.paddingBottom='210px'")
        self.mouse(point,"mouseReleased")
        assert c.eval("!writes.length && !events.includes('confirm')")

        # A different source must never authorize a removal using the old source's id.
        c.eval("list().querySelector('.on-demand-list-item--top[data-od-list-group=upper]').style.paddingBottom='';draw()")
        self.take(self.member)
        point = c.eval("shape(true).header")
        self.mouse(point)
        assert c.eval("view.drop.carry.over?.way==='out'")
        c.eval("view.read().answer.groups[0].cells.push(lower.cells.pop());draw();next()")
        self.mouse(point, "mouseReleased")
        assert c.eval("!writes.length && !events.includes('confirm')")

    def test_keyboard(self):
        c = self.c
        c.eval("""window.handle=()=>panel().querySelector('.build-line:has([data-machine-pick="c16061d59"]) .ui-legend-grip');
          window.menu=()=>handle().closest('.build-line').querySelector('[data-ui-menu-toggle]');handle().focus()""")
        assert c.eval("document.activeElement===handle() && handle().ariaLabel.includes(conflict.cellId)")
        c.key(" ",32)
        assert c.eval("menu().ariaExpanded==='true' && !pick.cellId")
        c.key("ArrowDown",40)
        assert c.eval("document.activeElement.matches('.ui-menu-item')")
        c.key("ArrowUp",38)
        c.key("Escape",27)
        assert c.eval("document.activeElement===handle() && menu().ariaExpanded==='false'")
        c.key("Tab",9)
        assert c.eval("document.activeElement.dataset.machinePick===conflict.cellId")
        c.key("Tab",9)
        assert c.eval("document.activeElement===menu() && getComputedStyle(menu()).outlineStyle!=='none'")
        c.key("ArrowDown",40)
        assert c.eval("document.activeElement.matches('.ui-menu-item')")
        c.key("Escape",27)
        assert c.eval("document.activeElement===menu() && !writes.length && !events.length")

        c.click(self.grip)
        c.eval("window.agree=false;report();draw();next()")
        assert c.eval("handle().ariaExpanded==='true' && menu().ariaExpanded==='true'")
        c.key("ArrowUp",38)
        assert c.eval("document.activeElement.dataset.odListGroup==='lower'")
        c.call("Input.dispatchKeyEvent",dict(type="keyDown",key="Enter",windowsVirtualKeyCode=13,text="\r"))
        c.call("Input.dispatchKeyEvent",dict(type="keyUp",key="Enter",windowsVirtualKeyCode=13))
        c.eval("next()")
        assert c.eval("document.activeElement===handle() && !writes.length && !pick.cellId && events.join()==='confirm'")

    def test_threshold(self):
        c=self.c
        start=c.eval("""(()=>{const r=box(document.querySelector('.build-line:has([data-machine-pick="c16061d59"]) .ui-legend-grip'));return [r.x+10,r.y+16]})()""")
        self.mouse(start,"mousePressed")
        self.mouse([start[0]+4,start[1]])
        assert c.eval("!plan.dragging")
        self.mouse([start[0]+5,start[1]])
        assert c.eval("plan.dragging && view.drop.carry.cellId===conflict.cellId")
        c.key("Escape",27)
        self.mouse(start,"mouseReleased")
        assert c.eval("!pick.cellId && !writes.length && !events.length && !panel().querySelector('.ui-menu-list:not([hidden])')")
        c.click(self.source)
        assert c.eval("pick.cellId===conflict.cellId")

    def test_scroll(self):
        c=self.c
        self.resize(390,640)
        c.call("Emulation.setTouchEmulationEnabled",dict(enabled=True,maxTouchPoints=1))
        try:
            c.eval("for(let i=0;i<15;i++)node.servers.push({...node.servers[1],cellId:'extra'+i});draw()")
            self.reveal(self.source)
            x,y=c.eval("""(()=>{const r=box(panel().querySelector('[data-machine-pick="c16061d59"]'));return [r.x+60,r.y+r.height/2]})()""")
            before=c.eval("list().scrollTop")
            for dy in [0,30,55,80]:
                c.call("Input.dispatchTouchEvent",dict(type="touchMove" if dy else "touchStart",touchPoints=[dict(x=x,y=y-dy,id=1)]))
                assert c.eval("!plan.dragging")
            c.call("Input.dispatchTouchEvent",dict(type="touchEnd",touchPoints=[]))
            c.eval("next()")
            after=c.eval("list().scrollTop")
            print(self.size,before,after,flush=True)
            assert after>before and c.eval("!events.length && !writes.length && !pick.cellId")
        finally:
            c.call("Emulation.setTouchEmulationEnabled",dict(enabled=False))

    def test_cancel(self):
        c = self.c
        c.eval("window.lastId=0;document.addEventListener('pointerdown',e=>lastId=e.pointerId,true)")
        for how in ("Escape", "pointercancel", "lostpointercapture"):
            self.take(self.grip)
            point = c.eval("shape(false).header")
            self.mouse(point)
            if how == "Escape":
                c.key("Escape",27)
            else:
                c.eval(f"document.dispatchEvent(new PointerEvent('{how}',{{pointerId:lastId}}))")
            self.mouse(point,"mouseReleased")
            assert c.eval("!plan.dragging && !view.drop.carry && !notice() && !writes.length && !events.length && !pick.cellId"), how

    def test_edges(self):
        c = self.c
        c.eval("""for(let i=0;i<12;i++)node.servers.push({...node.servers[1],cellId:'extra'+i});draw()""")
        for width, height in ((1440,300),(390,640)):
            self.resize(width,height)
            self.settle()
            self.take(self.member)
            for bottom in (True,False):
                point=c.eval("(()=>{const r=box(list());return [r.x+r.width/2,r." + ("bottom-2" if bottom else "top+2") + "]})()")
                self.mouse(point)
                data=c.eval("""new Promise(done=>{
                  let i=0;const values=[],map=[];
                  const tick=()=>{
                    values.push(list().scrollTop);
                    map.push(box(document.querySelector('.machine-map')).top);
                    const limit=list().scrollHeight-list().clientHeight;
                    if(++i===160 || (i>=8 && values.at(-1)===values.at(-5)))done({values,limit,map});
                    else requestAnimationFrame(tick);
                  };requestAnimationFrame(tick);
                })""")
                values = data["values"]
                print(self.size, width, bottom, point, data,flush=True)
                assert values[0]!=values[-1] and values==sorted(values,reverse=not bottom),values
                assert abs(values[-1]-(data["limit"] if bottom else 0))<=1 and len(set(data["map"]))==1
                if bottom:
                    assert c.eval("view.drop.carry.over?.way==='out'")
                else:
                    self.rack.mouse("mouseMoved",'[data-build-fold="upper"]')
                    assert c.eval("view.drop.carry.over?.groupId==='upper'")
                self.rack.screenshot(f"{self.size}-{width}-{'bottom' if bottom else 'top'}")
            c.key("Escape",27)
            self.mouse(point,"mouseReleased")
            assert c.eval("!writes.length && !events.length && !view.drop.carry")

    def test_touch(self):
        c = self.c
        c.call("Emulation.setTouchEmulationEnabled",dict(enabled=True,maxTouchPoints=1))
        try:
            def touch(kind, point=None):
                points=[dict(x=point[0],y=point[1],id=1)] if point else []
                c.call("Input.dispatchTouchEvent",dict(type="touch"+kind,touchPoints=points))
            point=c.eval("""(()=>{const r=box(document.querySelector('.build-line:has([data-machine-pick="c16061d59"]) .ui-legend-grip'));return [r.x+10,r.y+16]})()""")
            touch("Start",point)
            touch("Move",c.eval("shape(false).row"))
            assert c.eval("view.drop.carry?.over?.groupId==='lower'")
            touch("Cancel")
            assert c.eval("!plan.dragging && !view.drop.carry && !events.length")
            touch("Start",point)
            touch("Move",c.eval("shape(false).row"))
            touch("End")
            c.eval("next()")
            assert c.eval("writes.length===1 && events[0]==='confirm' && !pick.cellId"), c.eval("events")
        finally:
            c.call("Emulation.setTouchEmulationEnabled",dict(enabled=False))

    def test_touch_update(self):
        RackLiveTouch(self.rack).drag("c16061d59", "lower")
        assert self.c.eval("events") == ["confirm", "refresh", "reread"]
        assert self.c.eval("writes") == [["/api/on-demand/group/add", dict(groupId="lower", cellId="c16061d59")]]

    def test_touch_abort(self):
        self.interrupt("cancel")

    def test_touch_lost(self):
        self.interrupt("lost")

    def test_touch_gone(self):
        self.interrupt("gone")

    def test_touch_revoke(self):
        self.interrupt("revoke")

    def test_touch_blur(self):
        self.interrupt("blur")

    def interrupt(self, reason):
        RackLiveTouch(self.rack).drag("c16061d59", "lower", reason)
        assert self.c.eval("!events.length && !writes.length && !pick.cellId")
        if reason == "revoke":
            assert self.c.eval("notice()?.role==='alert' && notice().innerText.includes('MODEL_NAME')")
        else:
            assert self.c.eval("!notice()")


class RackLiveTouch:
    """#733 I1. Keep the browser's actual touch capture across a live memory reading."""

    def __init__(self, rack):
        self.rack = rack
        self.c = rack.c

    def touch(self, kind, point=None):
        points = [dict(x=point[0], y=point[1], id=1)] if point else []
        self.c.call("Input.dispatchTouchEvent", dict(type="touch"+kind, touchPoints=points))

    def snapshot(self, step):
        data = self.c.eval("liveTouch.state()")
        print(self.name, step, data, flush=True)
        self.rack.screenshot(self.name + "-" + step)
        return data

    def drag(self, cell, target, interrupt=None):
        c = self.c
        self.name = c.eval("panel().dataset.density") + "-touch-" + (interrupt or target)
        c.call("Emulation.setTouchEmulationEnabled", dict(enabled=True, maxTouchPoints=1))
        try:
            # Leave headroom for both readings. The rack caps RAM at the machine's reported usage.
            c.eval("node.cpu.ram.usedGb=60;patch();next()")
            start, point = c.eval(self.prepare + f"('{cell}','{target}')")
            self.touch("Start", start)
            self.touch("Move", point)
            before = self.snapshot("before")
            assert before["over"] == dict(groupId=target, way="in") and before["carried"] == cell
            c.eval("""node.servers[0].ramBytes=44*2**30;
              node.servers[0].gpuMem={[Object.keys(node.servers[0].gpuMem)[0]]:31900};draw();next()""")
            changed = self.snapshot("changed")
            self.touch("Move", [point[0]+12, point[1]])
            c.eval("next()")
            moved = self.snapshot("moved")
            if interrupt:
                self.interrupt(interrupt, point)
            self.touch("Cancel" if interrupt == "cancel" else "End")
            c.eval("next()")
            after = self.snapshot("after")
            assert changed["figure"] != before["figure"] and changed["title"] != before["title"]
            for state in (changed, moved):
                assert state["captured"] and state["carried"] == cell and state["over"] == before["over"], state
                assert not state["asks"] and not state["writes"]
            assert not after["dragging"] and not after["carried"] and after["pick"] == before["pick"]
            if interrupt != "gone":
                assert after["figure"] == changed["figure"]
            else:
                assert "figure" not in after
            if interrupt == "lost":
                assert ["lostpointercapture", "HTML", before["trace"][0][2], True] in after["trace"]
        finally:
            c.call("Emulation.setTouchEmulationEnabled", dict(enabled=False))

    def interrupt(self, how, point):
        c = self.c
        if how == "cancel":
            # Reorder rows in a live patch, cross another section, and return before touchCancel.
            c.eval("node.servers.unshift({...node.servers[0],cellId:'extra',gpuMem:{},ramBytes:0});patch();next()")
            assert c.eval("list().querySelector('.build-outside').dataset.buildId==='extra'")
            self.touch("Move", c.eval("shape(true).header"))
            c.eval("next()")
            assert c.eval("!view.drop.carry.over && list().querySelector('.is-carried').dataset.machinePick===conflict.cellId")
            self.touch("Move", point)
            c.eval("next()")
            assert c.eval("view.drop.carry.over.groupId==='lower'")
        elif how == "lost":
            c.eval("document.documentElement.releasePointerCapture(liveTouch.state().trace[0][2])")
            self.touch("Move", [point[0]+24, point[1]])
        elif how == "gone":
            c.eval("node.servers.shift();draw();next()")
        elif how == "revoke":
            c.eval("lower.admits=[conflict];draw();next()")
        elif how == "blur":
            c.eval("window.dispatchEvent(new Event('blur'))")

    prepare = """(async (id,target)=>{
      const {MACHINE_PICK:pick}=await import("/static/js/machine-head.js");
      const {ON_DEMAND:view}=await import("/static/js/on-demand-view.js");
      const {MACHINE_PLAN:plan}=await import("/static/js/machine-plan.js");
      const line=()=>panel().querySelector('[data-machine-pick="'+id+'"]');
      const grip=line().closest('.build-line').querySelector('.ui-legend-grip');
      const trace=[];
      for(const type of ['pointerdown','gotpointercapture','pointermove','lostpointercapture','pointercancel','pointerup'])
        document.addEventListener(type,e=>trace.push([type,e.target.nodeName,e.pointerId,plan.dragging]),true);
      window.liveTouch={state:()=>({trace,connected:grip.isConnected,
        captured:[grip,document.documentElement].some(el=>el.hasPointerCapture(trace[0][2])),carried:panel().querySelector(".is-carried")?.dataset.machinePick||"",
        figure:line()?.querySelector(".ui-legend-figure").textContent,
        title:line()?.title,pick:pick.cellId,dragging:plan.dragging,over:view.drop.carry?.over,
        asks:window.probe?.asks||events,writes:window.probe?.wire.filter(e=>e[0]==="POST")||writes})};
      const start=grip.getBoundingClientRect();
      const end=panel().querySelector('[data-build-fold="'+target+'"]').getBoundingClientRect();
      return [[start.x+10,start.y+16],[end.x+16,end.y+end.height/2]];
    })"""
