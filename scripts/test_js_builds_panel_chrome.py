#!/usr/bin/env python3
"""#733. Search and switch density on a local machine page with controlled builder facts."""
import base64
import http.server
import os
import tempfile
import threading
from pathlib import Path

from test_js_machine_rack import BoardPage, Chrome, PAGE, ROOT, RackTest

FIXTURE = r"""
const {UI_MENUS}=await import("/static/js/ui-menus.js");
UI_MENUS.bind();
const {CELL_DETAILS}=await import("/static/js/cell-details-control.js");
const {CELL_LINES}=await import("/static/js/build-values.js");
CELL_DETAILS.bind(document);
CELL_LINES.ask=async config=>({tokens:["run",config.MODEL_FILE]});
const {ui}=await import("/static/js/state.js");
const {MACHINE_MODELS}=await import("/static/js/machine-models.js");
const {ON_DEMAND:DRAWER_GROUPS}=await import("/static/js/on-demand-view.js");
const dataset=[
 ["speech","GigaAM v3 E2E","handy-computer/gigaam-v3-e2e-rnnt-gguf","Q8_0",1126],
 ["voice","Whisper large v3 Turbo","mobiuslabsgmbh/faster-whisper-large-v3-turbo","",2560],
 ["ca1be0001","Qwen3.8 Flash Next","Shockem/Qwen3.8-Flash-Next-UD-IQ3_XXS-Q8PLE-Basalt","IQ3_XXS"],
 ["c16061d59","Qwen3.8 Flash Next","jesdga/Qwen3.8-Flash-Next-Basalt","Q4_K_XL",72909],
 ["cb168c6cc","Qwen3.8 Flash Next","jesdga/Qwen3.8-Flash-Next-Basalt","Q4_K_XL",0,[3,10,46]],
 ["sample","Qwen3.8 Flash Next","jesdga/Qwen3.8-Flash-Next-Basalt","IQ3_XXS",0,[4,20,16]]
];
node.name="demo-node";
node.servers=dataset.map(([cellId,model,repo,quant,mib,time],i)=>({...server,cellId,
 phase:mib?"running":"stopped",gpuMem:mib?{[i<2?0:1]:mib}:{},
 slotConfig:{MODEL_FILE:model+"/"+repo.split("/")[0]+"/"+quant+"/model.gguf"},
 lastStop:time?{state:"known",at:new Date(new Date().getFullYear(),11,...time).getTime()/1000}:{state:"never"},
 facts:{model,repo,quant,runnerId:i===0?"speech":i===1?"transcribe":"basalt",fullName:[repo,quant].filter(Boolean).join(" · "),
   fit:{how:"spread",source:"files",bytes:2**29,family:"llama",fields:{}}}}));
node.gpus.forEach((g,i)=>Object.assign(g,{name:i?"RTX 5090":"RTX 3090",memoryUsedMiB:i?72909:3686,
 memoryTotalMiB:i?81920:24576,memoryFreeMiB:i?9011:20890}));
const know=MACHINE_PICK.know.bind(MACHINE_PICK);
MACHINE_PICK.know=cells=>{
 for(const s of node.servers) if(cells.has(s.cellId)) Object.assign(cells.get(s.cellId),s.facts);
 know(cells);
};
const groups=[["speech","voice"],["ca1be0001"]].map((ids,i)=>({id:"g"+i,hostId:"box",cards:[i],
 on:!i, sliceMinutes:5,waitSeconds:10,cells:ids.map(cellId=>({cellId,mark:i?"held":"open"})),
 heldBy:i?[{cards:[1],name:"Qwen3.8 · Q4_K_XL",cellId:"c16061d59"}]:[]}));
ui.latestOnDemand={answer:{groups}};
const calls=[];
DRAWER_GROUPS.bind(document,{admin:()=>true,node:()=>node,write:async(...args)=>{calls.push(args);return {}},
 redraw:()=>draw(),facts:id=>MACHINE_PICK.cells.get(id)});
setState({models:[],artifacts:[],runners:[{id:"llama-server",icon:"🦙",formats:["gguf"]},
  {id:"speech",icon:"〽"},{id:"transcribe",icon:"🎧"},{id:"basalt",icon:"⛰"}]});
const panel=()=>document.querySelector(".machine-builds"), field=()=>panel().querySelector("input[type=search]");
const list=()=>panel().querySelector("[data-machine-legend]");
const row=id=>list().querySelector('[data-machine-pick="'+id+'"]');
const ids=()=>[...list().querySelectorAll("[data-machine-pick]")].filter(e=>e.getClientRects().length).map(e=>e.dataset.machinePick);
const type=q=>{field().value=q;field().dispatchEvent(new Event("input",{bubbles:true}))};
const next=()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))));
Object.assign(window,{panel,field,list,ids,row,type,next,calls,pick:MACHINE_PICK,groups});
"""


class PanelTest(RackTest):
    DENSE = '[data-build-density="compact"]'
    FULL = '[data-build-density="detail"]'

    def run(self):
        self.prepare(1432)
        self.output = os.getenv("BUILDS_SHOTS")
        c = self.c
        c.click("#machine-edge-builds .edge-label")
        self.settle()
        all_ids = ["speech", "voice", "ca1be0001", "c16061d59", "cb168c6cc", "sample"]
        assert c.eval("ids()") == all_ids, c.eval("ids()")
        controls = c.eval("[!!field(),panel().querySelectorAll('[data-build-density]').length,panel().querySelectorAll('[data-build-fold]').length]")
        print("Chrome 6 assemblies, search, density buttons and folds", controls)
        assert controls == [True, 2, 2], controls
        assert c.eval(f"""document.querySelector('{self.FULL}').ariaPressed""") == "true"
        assert c.eval("panel().innerText.includes('demo-node') && panel().innerText.includes('3/6')")
        c.click('.machine-builds [data-machine-pick="c16061d59"]')
        c.eval("patch();next()")
        assert c.eval("pick.cellId") == "c16061d59"
        self.menu_errors = []
        self.views()
        self.updates()
        self.screens()
        c.eval("""document.querySelector("[data-cell-details-command]").click();next()""")
        command = """[...document.querySelectorAll('.cell-details-command[open] [data-t="cell-line"]')].map(e=>[e.dataset.tId,e.textContent])"""
        saved = c.eval(command)
        assert len(saved)==1 and saved[0][0]=="c16061d59" and "Q4_K_XL" in saved[0][1], saved
        c.click("#machine-edge-builds .edge-label")
        self.settle()
        for q, expected in [("jEsD",all_ids[3:]),("large",["voice"]),("IQ3",["ca1be0001","sample"]),
                            ("168c",["cb168c6cc"]),("no-match",[]),("",all_ids)]:
            got = c.eval(f"type('{q}');ids()")
            assert got == expected, (q, got)
            assert c.eval("panel().querySelectorAll('[data-build-fold]').length") == 2
            assert c.eval("pick.cellId") == "c16061d59"
            assert c.eval("!panel().querySelector('[data-build-no-results]').hidden") == (q=="no-match")
        c.click('[data-build-fold="g1"]')
        c.eval("field().focus();type('QweN');field().setSelectionRange(1,3)")
        assert c.eval("""document.querySelector('[data-build-fold="g1"] [data-build-count]').innerText""") == "1/1"
        assert c.eval("""!!panel().querySelector('[data-t="on-demand-list-status"]').getClientRects().length""")
        for action in (self.DENSE, "patch()", "draw()", self.FULL):
            if action.startswith("["):
                c.click(action)
            else:
                c.eval(action)
            state = c.eval("[document.activeElement===field(),field().value,field().selectionStart,field().selectionEnd,pick.cellId,ids()]")
            assert c.eval(command) == saved
            assert state == [True,"QweN",1,3,"c16061d59",all_ids[3:]], (action,state)
        c.eval(f"""document.querySelector('{self.DENSE}').focus()""")
        c.key("Enter",13)
        assert c.eval("document.activeElement.dataset.buildDensity") == "compact"
        c.click(".machine-builds [data-drawer-close]")
        c.click("#machine-edge-builds .edge-label")
        assert c.eval("[field().value,ids(),pick.cellId]") == ["QweN",all_ids[3:],"c16061d59"]
        c.eval("type('');node.servers[4].facts.repo='Other/Variant';draw()")
        assert c.eval("type('other');ids()") == ["cb168c6cc"]
        self.long_labels()
        assert not self.menu_errors, self.menu_errors
        self.many()
        print("Chrome builds panel OK")

    def long_labels(self):
        c=self.c
        c.call("Emulation.setDeviceMetricsOverride",dict(width=360,height=640,deviceScaleFactor=1,mobile=False))
        c.eval("""type('');window.savedFacts=node.servers[0].facts;
          node.servers[0].facts={...savedFacts,model:"SuperLongModel-".repeat(9),quant:"IQ_123456789_XXS",
            fullName:"Lab/SuperLongModel-".repeat(9)};draw();list().scrollTop=0""")
        for mode in ("detail","compact"):
            c.eval(f"""panel().querySelector('[data-build-density="{mode}"]').click()""")
            self.settle()
            assert c.eval("""(()=>{
              const el=row('speech'),n=el.querySelector('.build-name'),q=el.querySelector('.build-quant'),d=el.querySelector('.build-data');
              return n.clientWidth>0 && n.scrollWidth>n.clientWidth && n.getBoundingClientRect().right<=q.getBoundingClientRect().left
                && q.getBoundingClientRect().right<=d.getBoundingClientRect().left && list().scrollWidth<=list().clientWidth
                && el.ariaLabel.includes('SuperLongModel-') && el.ariaLabel.includes('IQ_123456789_XXS')
            })()""")
            if self.output:
                self.shot(self.output,"long-"+mode)
            self.row_menu("speech", "long-"+mode)
        c.call("Emulation.setDeviceMetricsOverride",dict(width=1432,height=952,deviceScaleFactor=1,mobile=False))
        c.eval("node.servers[0].facts=savedFacts;draw()")
        self.settle()

    def many(self):
        c = self.c
        c.eval("""type('');node.servers.push(...Array.from({length:90},(_,i)=>({...node.servers[4],cellId:'extra'+i})));
          draw();next()""")
        result = c.eval("""(async()=>{
          const times=[],long=[],anchors=[],requests=calls.length,net=performance.getEntriesByType("resource").length;
          const watcher=new PerformanceObserver(s=>long.push(...s.getEntries().map(e=>e.duration)));
          watcher.observe({entryTypes:["longtask"]});
          const fixed=row("extra60");
          list().scrollTop=800;
          const anchor=()=>[...list().querySelectorAll('[data-machine-pick]')].find(e=>e.getBoundingClientRect().bottom>list().getBoundingClientRect().top);
          const id=anchor().dataset.machinePick;
          for(let i=0;i<20;i++){
            const start=performance.now();
            type(i%2?"Qwen":"Qw");
            panel().querySelector('[data-build-density="'+(i%2?"compact":"detail")+'"]').click();
            patch();
            await new Promise(resolve=>requestAnimationFrame(()=>resolve()));
            times.push(performance.now()-start);
            anchors.push(anchor()?.dataset.machinePick);
          }
          await next();watcher.disconnect();
          return [list().querySelectorAll("[data-machine-pick]").length, row("extra60")===fixed, calls.length-requests,
            performance.getEntriesByType("resource").length-net, id,[...new Set(anchors)],times,long];
        })()""")
        print("96 rows, same node, calls, resources, anchors, input-to-frame ms, long tasks ms",result)
        assert result[:4] == [96,True,0,0] and [result[4]] == result[5],result

    def shot(self, directory, name):
        self.c.eval("document.fonts.ready.then(next)")
        rect = self.c.eval("panel().getBoundingClientRect().toJSON()")
        clip = {k:rect[k] for k in ("x","y","width","height")}
        data = self.c.call("Page.captureScreenshot", {"clip":dict(clip, scale=1)})["data"]
        Path(directory, name + ".png").write_bytes(base64.b64decode(data))

    def settle(self):
        self.c.eval("Promise.all(document.getAnimations().filter(a=>a instanceof CSSTransition).map(a=>a.finished)).then(next)")

    def views(self):
        c = self.c
        directory = os.getenv("BUILDS_SHOTS")
        c.call("Input.dispatchMouseEvent", {"type":"mouseMoved","x":1,"y":1})
        for lang in ("ru","en","de","zh","es","ar"):
            c.eval(f"setLang('{lang}').then(()=>{{document.documentElement.dir='{('rtl' if lang=='ar' else 'ltr')}';draw()}})")
            for width,height in ((1432,952),(390,740),(360,640),(1440,300)) if lang=="ru" else ((360,640),):
                c.call("Emulation.setDeviceMetricsOverride",dict(width=width,height=height,deviceScaleFactor=1,mobile=False))
                for theme in (("dark","llm") if lang=="ru" else ("dark",)):
                    c.eval(f"document.documentElement.dataset.theme='{theme}'")
                    for density in ("detail","compact"):
                        c.eval(f"""document.querySelector('[data-build-density="{density}"]').click();list().scrollTop=0""")
                        self.settle()
                        name = f"{width}x{height}-{theme}-{lang}-{density}"
                        if directory:
                            self.shot(directory,name)
                            self.screenshot(name+"-page")
                        data = c.eval("""(()=>{
                          const bounds=panel().getBoundingClientRect();
                          const overflow=[panel(),list(),...panel().querySelectorAll('.build-line,.build-first,.build-fold,.build-controls,.machine-panel-head')]
                            .filter(e=>e.scrollWidth>e.clientWidth+1).map(e=>e.className);
                          const errors=[...list().querySelectorAll('[data-machine-pick]')].filter(e=>{
                            const q=e.querySelector('.build-quant')?.getBoundingClientRect(),n=e.querySelector('.build-name').getBoundingClientRect();
                            const d=e.querySelector('.build-data').getBoundingClientRect();
                            const clash=(a,b)=>a&&b&&Math.min(a.right,b.right)-Math.max(a.left,b.left)>1;
                            return !e.ariaLabel?.includes(e.dataset.machinePick)||!n.width||clash(q,n)||clash(q,d)||clash(n,d);
                          }).map(e=>e.dataset.machinePick);
                          return [overflow,errors,Math.round(bounds.left),Math.round(bounds.right),list().clientHeight,list().scrollHeight,field().ariaLabel];
                        })()""")
                        print(name,data,flush=True)
                        assert not any(data[:2]) and data[2]>=0 and data[3]<=width and data[4]>0 and data[-1],name
                        self.row_menu("sample", name)
        c.call("Emulation.setDeviceMetricsOverride",dict(width=1432,height=952,deviceScaleFactor=1,mobile=False))
        c.eval("setLang('ru').then(()=>{document.documentElement.dir='ltr';draw()})")
        c.eval(f"""document.querySelector('{self.FULL}').click();list().scrollTop=0""")
        self.settle()

    def row_menu(self, cell, name):
        """#733. A label in a short scrolling menu must still belong to its own button."""
        c = self.c
        toggle = f"row('{cell}').closest('.build-line').querySelector('[data-ui-menu-toggle]')"
        c.eval(f"{toggle}.scrollIntoView({{block:'center'}});{toggle}.focus()")
        for index in range(3):
            c.key("ArrowDown", 40)
            c.eval("next()")
            if index != 1 and ("x300" in name or name.startswith("long-")):
                self.screenshot(f"menu-{name}-{index}")
            data = c.eval(self.MENU_BOUNDS)
            print("menu", name, index, data, flush=True)
            assert data["focus"] == index and data["count"] == 3 and data["full"], name
            if index == 2 and "x300" in name:
                visible, content, offset = data["scroll"]
                if visible > 132 or content <= visible or not offset:
                    self.menu_errors.append((name, "last item did not scroll", data["scroll"]))
            if data["errors"] or not data["hits"]:
                self.menu_errors.append((name, index, data["errors"], data["hits"]))
        c.key("Escape", 27)
        assert c.eval(f"""document.activeElement==={toggle} && {toggle}.ariaExpanded==="false"
          && !calls.length && !writes.length"""), name

    MENU_BOUNDS = """(()=>{
      const menu=document.activeElement.closest(".ui-menu-list");
      const label=menu.closest(".build-line").querySelector("[data-machine-pick]").ariaLabel;
      const items=[...menu.querySelectorAll(".ui-menu-item")], focus=items.indexOf(document.activeElement);
      const bounds=menu.getBoundingClientRect(), viewport=list().getBoundingClientRect(), errors=[];
      const sizes=items.map(el=>el.getBoundingClientRect());
      let hits=0;
      for(const [i,el] of items.entries()){
        const box=sizes[i], walker=document.createTreeWalker(el,NodeFilter.SHOW_TEXT);
        if(i && box.top<sizes[i-1].bottom) errors.push("overlap "+i);
        while(walker.nextNode()){
          const range=document.createRange();
          range.selectNodeContents(walker.currentNode);
          for(const r of range.getClientRects()){
            if(r.top<box.top-1 || r.bottom>box.bottom+1 || r.left<box.left-1 || r.right>box.right+1)
              errors.push(["outside",i,r.top-box.top,r.bottom-box.bottom]);
            const top=Math.max(r.top,bounds.top+1,viewport.top), bottom=Math.min(r.bottom,bounds.bottom-1,viewport.bottom);
            if(bottom-top<2 || r.width<2) continue;
            const target=document.elementFromPoint(r.x+r.width/2,(top+bottom)/2);
            if(!el.contains(target)) errors.push(["wrong action",i]);
            else if(i===focus) hits++;
          }
        }
      }
      return {focus,count:items.length,full:items[0].textContent.includes(label),hits,errors,heights:sizes.map(r=>r.height),
        scroll:[menu.clientHeight,menu.scrollHeight,menu.scrollTop]};
    })()"""

    def updates(self):
        c=self.c
        c.eval("""window.first=row("speech");pick.cells.get("cb168c6cc").repo="Alpine/Qwen";
          node.servers[4].lastStop.at+=3600;patch();type("alp")""")
        assert c.eval("[ids(),first===row('speech'),row('cb168c6cc').innerText.includes('11:46')]") == [["cb168c6cc"],True,True]
        c.eval("""type('');node.servers.reverse();patch()""")
        assert c.eval("ids().slice(-2)") == ["sample","cb168c6cc"]
        c.eval("node.servers.reverse();draw()")
        menu = '[data-t="on-demand-list-menu"][data-t-id="g0"]'
        c.click(menu+" [data-ui-menu-toggle]")
        c.eval("patch();draw()")
        assert c.eval(f"""!document.querySelector('{menu} .ui-menu-list').hidden""")
        for button in (self.DENSE,self.FULL,".machine-builds [data-drawer-close]","#machine-edge-builds .edge-label"):
            c.click(button)
            self.settle()
        assert c.eval(f"""!document.querySelector('{menu} .ui-menu-list').hidden"""), "menu lost after density change or reopening"
        c.click(menu+' [data-od-list-press="figures"]')
        c.eval("""const edit=document.querySelector("[data-od-list-figure]");edit.focus();edit.value='7';
          edit.dispatchEvent(new Event("input",{bubbles:true}));patch();draw()""")
        assert c.eval("[document.activeElement.value,document.activeElement.dataset.odListFigure]")==["7","g0"]
        c.eval("""document.querySelector('[data-od-list-press="cancel"]').click();list().scrollTop=0""")
        c.eval("""row("speech").closest(".build-line").querySelector("[data-ui-menu-toggle]").click();draw()""")
        assert c.eval("""!row("speech").closest(".build-line").querySelector('.ui-menu-list').hidden""")
        c.eval("""row("speech").closest(".build-line").querySelector("[data-ui-menu-toggle]").click()""")
        assert c.eval("calls.length===0 && writes.length===0")

    def screens(self):
        c = self.c
        c.eval("Promise.all(document.getAnimations().filter(a=>a instanceof CSSTransition).map(a=>a.finished)).then(()=>true)")
        heights=[]
        for density in ("detail","compact"):
            c.eval(f"""document.querySelector('[data-build-density="{density}"]').click();next()""")
            if directory := os.getenv("BUILDS_SHOTS"):
                self.shot(directory, density)
            heights.append(c.eval('row("c16061d59").getBoundingClientRect().height'))
            assert c.eval('row("c16061d59").ariaPressed') == "true"
        assert heights[0] > heights[1],heights
        print("Row heights",heights)
        c.eval(f"""document.querySelector('{self.FULL}').click();next()""")


class Runner:
    def run(self):
        binary = Chrome.find()
        if not binary:
            print("SKIPPED: Chrome not found")
            return
        links = [line.replace('href="/css/', 'href="/static/css/') for line in
                 (ROOT / "static/index.html").read_text().splitlines() if 'href="/css/' in line]
        http.server.ThreadingHTTPServer.request_queue_size = 512
        with tempfile.TemporaryDirectory() as directory, http.server.ThreadingHTTPServer(("127.0.0.1", 0), BoardPage) as server:
            server.harness = Path(directory, "page.html")
            server.harness.write_text('<!doctype html><html><meta charset="utf-8">' + "".join(links)
                                      + PAGE.replace("setState({models:[],artifacts:[]});", FIXTURE)
                                      .replace("b.bind(document,{", "b.bind(document,{models:MACHINE_MODELS,"))
            server.daemon_threads = True
            threading.Thread(target=server.serve_forever, daemon=True).start()
            chrome = Chrome(binary)
            try:
                chrome.open(BoardPage.machine_url(server))
                PanelTest(chrome).run()
            finally:
                chrome.close()
                server.shutdown()


if __name__ == "__main__":
    Runner().run()
