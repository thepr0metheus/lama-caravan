"""#732. Real pointer events on the rack page, with an isolated controller reading and write log."""


class RackDrop:
    source = '.machine-builds [data-machine-pick="c16061d59"]'
    target = '[data-od-drop="lower"]'
    label = '#machine-edge-builds .edge-label'

    fixture = """(async()=>{
      const {ON_DEMAND:view}=await import('/static/js/on-demand-view.js');
      const {MACHINE_PLAN:plan} = await import('/static/js/machine-plan.js');
      const errors=[], events=[];
      window.addEventListener('error',e=>errors.push(e.message));
      window.addEventListener('unhandledrejection',e=>errors.push(String(e.reason)));
      const cell='c16061d59', twin='cb168c6cc', name='qwen3.8-fn-ud-q4_k_xl.basalt';
      const model='jesdga/Qwen3.8-Flash-Next-Basalt · Q4_K_XL';
      const conflict={cellId:cell,may:false,key:'onDemandJoinMachineTwin',error:'Name conflict',
        params:{cell,twin,name,host:node.id}};
      const member=(cellId,name)=>({cellId,name,output:'mm:'+cellId,mark:'held',lastRun:{state:'unmeasured'}});
      const lower={id:'lower',hostId:'box',on:false,cards:[1],sliceMinutes:5,waitSeconds:10,
        cells:[member('c2','Shockem/Qwen3.8-Flash-Next-UD-IQ3_XXS')],admits:[conflict],
        heldBy:[{cellId:cell,name,cards:[1]}],switch:{state:'steady',holders:[]}};
      const upper={...lower,id:'upper',cards:[0],on:true,heldBy:[],admits:[],
        cells:[member('c3','handy-computer/gigam'),member('c4','mobiuslabs/faster-whisper')]};
      const server=node.servers[0];
      node.name=conflict.params.host;
      Object.assign(node.gpus[1],{name:'NVIDIA RTX 5090',memoryUsedMiB:31949,memoryTotalMiB:32542});
      node.gpus[0].name='NVIDIA RTX 3090';
      const stopped=[...upper.cells,...lower.cells,member(twin,'jesdga/Qwen3.8-Flash-Next-Basalt')];
      const config=m=>({MODEL_FILE:m.name.split('/').reverse().join('/')+'/IQ3_XXS/file.gguf',
        MODEL_NAME:m.cellId===twin ? name : m.name});
      const running={MODEL_FILE:'Qwen3.8-Flash-Next-Basalt/jesdga/Q4_K_XL/Qwen3.8-Flash-Next-Basalt.gguf',MODEL_NAME:name};
      node.servers=[{...server,cellId:cell,slotConfig:running,phase:'running',status:'running',model,gpuMem:{1:31949},ramBytes:42.8*2**30},
        ...stopped.map(m=>({...server,cellId:m.cellId,slotConfig:config(m),model:m.name}))];
      view.bind(document,{admin:()=>true,read:()=>({answer:{ok:true,groups:[upper,lower]}}),redraw:draw,
        ask:async()=>{events.push("confirm");return !!window.agree},
        refresh:async()=>events.push("refresh"),reread:async()=>events.push("reread"),
        write:async(path,body)=>{
          writes.push([path,body]);
          if(window.fail)throw Object.assign(new Error(conflict.error),{data:conflict});
          if(path.endsWith("/add"))lower.cells.push(member(body.cellId,model));
          if(path.endsWith("/remove"))lower.cells=lower.cells.filter(m=>m.cellId!==body.cellId);
          return {ok:true};
        }});
      Object.assign(window,{conflict,lower,view,errors,events,plan});
      draw();
    })()"""

    def __init__(self, rack):
        self.rack = rack
        self.c = rack.c

    def measure(self, step):
        data = self.c.eval("""(()=>{
          const box=s=>document.querySelector(s)?.getBoundingClientRect();
          const top=box('.on-demand-list-item--top[data-od-list-group="lower"]');
          const end=box('[data-t="on-demand-list-end"][data-t-id="lower"]');
          const panel=document.querySelector('.machine-builds');
          const note=panel.querySelector('.on-demand-drop-notice'),r=note?.getBoundingClientRect();
          const tag=document.querySelector('.machine-drag-tag');
          const visible=note && r.left>=0 && r.top>=0 && r.right<=innerWidth && r.bottom<=innerHeight &&
            note.scrollWidth<=note.clientWidth && note.scrollHeight<=note.clientHeight &&
            (!tag || getComputedStyle(tag).visibility==='hidden');
          return {errors,visible,role:note?.role,notice:note?.innerText,foot:panel.querySelector('[data-t="on-demand-list-end"][data-t-id="lower"]').innerText,
            bounds:[panel.getBoundingClientRect().top,top.top,end.bottom],writes,
            open:panel.parentNode.dataset.open,drag:view.drop.carry?.over};
        })()""")
        print(self.size, step, data, flush=True)
        self.rack.screenshot(f"{self.size}-{step}")
        assert not data["errors"], data
        return data

    def run(self, width, height):
        self.size = f"{width}x{height}"
        c = self.c
        c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=height, deviceScaleFactor=1, mobile=False))
        c.eval(self.fixture)
        c.click(self.label)
        self.settle()
        self.reveal(self.source)
        # A redraw leaves at least 3 px of the first row in sight (MachineBuildsPanel.scroll). Every later step is read after one, so is this.
        c.eval("draw()")
        self.settle()
        before = self.measure("before")
        self.take(self.source)
        taken = self.measure("taken")
        self.rack.mouse("mouseMoved", self.target)
        hover = self.measure("hover")
        self.rack.mouse("mouseReleased", self.target)
        after = self.measure("after")
        c.eval("report();draw()")
        self.settle()
        updated = self.measure("updated")
        assert all(d["bounds"] == before["bounds"] for d in (taken, hover, after, updated))
        # #737: another assembly holds the group's card all the while, and the foot of the group says no word of it.
        assert not any(d["foot"] for d in (before, taken, hover, after, updated)), before
        for data, role in ((hover, "status"), (after, "alert"), (updated, "alert")):
            assert data["visible"] and data["role"] == role and data["open"], data
            assert not data["writes"] and all(word in data["notice"] for word in
                ("c16061d59", "cb168c6cc", "qwen3.8-fn-ud-q4_k_xl.basalt", "MODEL_NAME")), data
        assert c.eval("node.servers[0].phase==='running' && lower.cells.length===1 && !events.length")
        self.dismiss()
        self.cancel()
        self.lanes(width, height)
        self.controller()
        if height == 952:
            self.edge()
        assert c.eval("errors.length===0"), c.eval("errors")

    def settle(self):
        self.c.eval("Promise.all(document.getAnimations().filter(a=>a instanceof CSSTransition).map(a=>a.finished)).then(()=>true)")

    def reveal(self, source):
        # #733. A detailed row can start below the fold. Scroll before measuring, never during the drag.
        self.c.eval(f"""(()=>{{
          const row=document.querySelector('{source}'), list=row.closest('[data-machine-legend]');
          if(!list)return;
          const r=row.getBoundingClientRect(),box=list.getBoundingClientRect();
          const margin=Math.min(60,box.height/3);
          const center=r.top+r.height/2;
          if(center>box.bottom-margin)list.scrollTop+=center-box.bottom+margin;
          if(center<box.top+margin)list.scrollTop+=center-box.top-margin;
        }})()""")
        self.settle()

    def take(self, source):
        self.settle()
        self.reveal(source)
        self.rack.mouse("mousePressed", source)
        x, y = self.c.eval(f"""(()=>{{const r=document.querySelector('{source}').getBoundingClientRect();
          return [r.x+r.width/2+18,r.y+r.height/2]}})()""")
        self.c.call("Input.dispatchMouseEvent", dict(type="mouseMoved", x=x, y=y, button="left", buttons=1))

    def dismiss(self):
        self.settle()
        self.c.click('[data-od-list-press="dismiss-drop"]')
        assert self.c.eval("!document.querySelector('.on-demand-drop-notice') && !!document.querySelector('#machine-edge-builds[data-open]')")
        # The cross goes with the words it closed. The keyboard is not lost with it: it stands on the «…» of the group that said them.
        held = self.c.eval("[document.activeElement.matches('[data-ui-menu-toggle]'),document.activeElement.closest('[data-t=\"on-demand-list-menu\"]')?.dataset.tId]")
        assert held == [True, "lower"], held

    def cancel(self):
        self.take(self.source)
        self.rack.mouse("mouseMoved", self.target)
        self.c.key("Escape", 27)
        self.rack.mouse("mouseReleased", self.source)
        assert self.c.eval("!writes.length && !view.drop.carry && !view.drop.refusal && !document.querySelector('.on-demand-drop-notice')")

    def lanes(self, width, height):
        c = self.c
        gpu = '[data-t-id="gpu-0"] .ui-lane-line'
        self.take(self.source)
        if width == 390:
            # The list covers every lane. Leave through the top of the panel.
            c.call("Input.dispatchMouseEvent", dict(type="mouseMoved", x=180, y=90, button="left", buttons=1))
        self.rack.mouse("mouseMoved", gpu)
        assert c.eval("plan.drop==='0' && !view.drop.carry.over"), self.measure("lane-missed")
        c.key("Escape", 27)
        self.rack.mouse("mouseReleased", gpu)
        if height != 952:
            return
        self.settle()
        c.click(".machine-builds [data-drawer-close]")
        block = '[data-t="machine-map-block"][data-machine-pick="c16061d59"]'
        self.take(block)
        self.rack.mouse("mouseMoved", self.label)
        assert c.eval("!!document.querySelector('#machine-edge-builds[data-open]')")
        self.rack.mouse("mouseMoved", self.target)
        self.rack.mouse("mouseReleased", self.target)
        assert c.eval("!!view.drop.refusal && !writes.length")
        self.dismiss()

    def controller(self):
        c = self.c
        c.eval("document.documentElement.dataset.theme='llm';lower.admits=[];window.agree=true;window.fail=true;conflict.params.name+='X'.repeat(96);draw()")
        self.take(self.source)
        self.rack.mouse("mouseMoved", self.target)
        self.rack.mouse("mouseReleased", self.target)
        self.settle()
        assert c.eval("events") == ["refresh"] and not c.eval("writes")
        assert c.eval("!!view.drop.refusal && !!document.querySelector('.on-demand-drop-notice')")
        self.dismiss()
        c.eval("events.length=0;lower.admits=[{cellId:conflict.cellId,may:true}];draw()")
        self.take(self.source)
        self.rack.mouse("mouseMoved", self.target)
        self.rack.mouse("mouseReleased", self.target)
        self.settle()
        refused = self.measure("server")
        add = ["/api/on-demand/group/add", {"groupId": "lower", "cellId": "c16061d59"}]
        assert refused["writes"] == [add] and refused["role"] == "alert" and refused["visible"], refused
        assert "X" * 96 in refused["notice"] and c.eval("events") == ["confirm", "refresh"]
        self.dismiss()
        c.eval("window.fail=false;lower.admits=[{cellId:conflict.cellId,may:true}];draw()")
        self.take(self.source)
        self.rack.mouse("mouseMoved", self.target)
        self.rack.mouse("mouseReleased", self.target)
        self.settle()
        success = self.measure("success")
        assert success["writes"] == [add, add] and not success.get("notice"), success
        assert c.eval("events") == ["confirm", "refresh", "confirm", "refresh", "reread"]
        c.eval("window.agree=false")
        self.take(self.source)
        out = '[data-od-drop-out="lower"]'
        self.rack.mouse("mouseMoved", out)
        self.rack.mouse("mouseReleased", out)
        assert c.eval("events.at(-1)==='confirm' && writes.length===2 && !view.drop.refusal")

        # A stopped member also needs consent. First decline, then accept.
        self.take('.machine-builds [data-machine-pick="c2"]')
        self.rack.mouse("mouseMoved", out)
        self.rack.mouse("mouseReleased", out)
        assert c.eval("events.slice(5)") == ["confirm", "confirm"] and c.eval("writes.length") == 2
        c.eval("window.agree=true")
        self.take('.machine-builds [data-machine-pick="c2"]')
        self.rack.mouse("mouseMoved", out)
        self.rack.mouse("mouseReleased", out)
        self.settle()
        assert c.eval("writes.slice(2)") == [["/api/on-demand/group/remove", {"groupId": "lower", "cellId": "c2"}]]
        assert c.eval("events.slice(7)") == ["confirm", "refresh", "reread"]

    def edge(self):
        c = self.c
        c.call("Emulation.setDeviceMetricsOverride", dict(width=1432, height=300, deviceScaleFactor=1, mobile=False))
        c.eval("""lower.cells=[];lower.admits=[conflict];draw()""")
        self.take(self.source)
        x, y = c.eval("""(()=>{const r=document.querySelector('[data-machine-legend]').getBoundingClientRect();
          return [r.x+r.width/2,r.bottom-2]})()""")
        c.call("Input.dispatchMouseEvent", dict(type="mouseMoved", x=x, y=y, button="left", buttons=1))
        scroll = c.eval("""new Promise(resolve=>{
          const list=document.querySelector('[data-machine-legend]'), values=[];
          const frame=()=>{values.push(list.scrollTop);if(values.length<30)requestAnimationFrame(frame);else resolve(values)};
          requestAnimationFrame(frame);
        })""")
        print("edge", scroll)
        assert scroll[-1] > scroll[0] and scroll[-1] == scroll[-5] and scroll == sorted(scroll)
        c.key("Escape", 27)
        c.call("Input.dispatchMouseEvent", dict(type="mouseReleased", x=x, y=y, button="left"))
        assert c.eval("writes.length===3 && !view.drop.refusal")
