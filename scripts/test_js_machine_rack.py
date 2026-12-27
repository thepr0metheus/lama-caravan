#!/usr/bin/env python3
"""#698. Render the machine page, its real launch panel and drag handlers against an isolated plan service."""
import base64
import http.server
import os
import tempfile
import threading
import time
import traceback
from pathlib import Path

from rack_bars import RackBars
from rack_commit import RackCommit
from rack_drop import RackDrop
from rack_targets import RackTargets
from rack_transfer import RackTransfer
from rack_joint import RackJoint
from rack_confirm import RackConfirm
from rack_identity import RackIdentity
from rack_health import DiskHealthTest
from rack_limits import RackLimits
from rack_unmeasured import RackUnmeasured
from test_js_build_focus import BoardPage, Chrome, ROOT

PAGE = r"""
<body><main class="app-view topology-view active"><section class="topology-board">
<div class="topology-column topology-server-column"><div class="topology-lanes nodes-on">
<section class="lane-servers board-col"><div class="board-col-body">
<div class="machine-cards"><div id="topologyLlamaServers" class="topology-stack nodes-mode"></div></div>
</div></section></div></div></section></main>
<div id="topologyProxies" hidden></div><!-- a drawing put off to the end of a press is the whole page's (#764), and it writes this lane too -->
<script type="module">
try {
const {BOARD_VIEW} = await import("/static/js/board-view.js");
BOARD_VIEW.mark();
const {MACHINE_PICK, MachineHeadLive, MachinePanes} = await import("/static/js/machine-head.js");
const {MACHINE_BUILD:b} = await import("/static/js/machine-build.js");
const {MachineDrag, MACHINE_PLAN} = await import("/static/js/machine-plan.js");
const {NodesLane} = await import("/static/js/nodes-lane.js");
const {MachineLane} = await import("/static/js/machine-lane.js");
const {setState,setTopology} = await import("/static/js/state.js");
const {drawNodeTelemetry} = await import("/static/js/charts.js");
const {CELL_SETTINGS} = await import("/static/js/cell-settings.js");
const {MachineDrawer} = await import("/static/js/machine-drawer.js");
const {setLang,initLanguage} = await import("/static/js/i18n.js");
await initLanguage();
await setLang("ru");
const G=2**30, disk={device:"nvme0n1",totalBytes:916*G,freeBytes:183*G};
const server={clientId:"box",cellId:"c1",phase:"stopped",status:"stopped",slotConfig:{MODEL_FILE:"Model/Q4.gguf"},engineId:"E1"};
const node={id:"box",name:"Test",online:true,servers:[server],
  cpu:{ram:{totalGb:128,usedGb:40},loadPct:20},
  gpus:[0,1].map(index=>({index,name:"NVIDIA RTX "+index,memoryTotalMiB:24576,memoryUsedMiB:512,memoryFreeMiB:21000,utilizationGpuPct:10,powerDrawW:70,history:[[1,384,8,60],[2,512,10,70]]})),
  modelCache:{keep:1,dir:"/disk/cache",managedBytes:85*G,disk,work:{dir:"/disk/work",chosen:true,modelsBytes:648*G,disk}}};
setState({models:[],artifacts:[]});
setTopology({nodes:[node]});
const charts=[];
MACHINE_PICK.bind(document,{openChart:key=>charts.push(key)});
const root=document.querySelector("#topologyLlamaServers"), live=new MachineHeadLive();
// Drawn as the page draws it (topology-render.js): the settings of a saved build are told of every drawing.
const mounted=()=>CELL_SETTINGS.mounted();
const draw=()=>{
  MachinePanes.replace(root, BOARD_VIEW.isMachine ? NodesLane.nodesLaneHtml(BOARD_VIEW.machine) : MachineLane.machinesLaneHtml(), mounted);
  b.mounted(document);
  drawNodeTelemetry();
};
const patch=()=>{live.patch(root,MachineLane.machineHeadOf(node),mounted);drawNodeTelemetry()};
const report=()=>{node.gpus[0].memoryFreeMiB--;patch()};
let resolve, writes=[], requests=[];
const write=async(path,body)=>{
  if(path.endsWith("save-config")){
    writes.push(body);
    if(window.delaySave) return new Promise(done=>window.saveReply=done);
    return {ok:true};
  }
  if(!body.train) return null;
  requests.push(body);
  return new Promise(done=>{window.pendingPlan=resolve=answer=>{
    if (window.revised && answer.train) {
      answer.train.memory.cards[0].freeMiB--;
      answer.train.config.revised=true;
    }
    done(answer);
  }});
};
const finish=(error=false,count=1)=>{
  const change=requests.at(-1).placement, card=change?.card??0;
  const parts=Array.from({length:count},(_,i)=>({kind:"part",aliasId:"wave"+i,name:i?"Long component ".repeat(6):"Experts",
    part:i?{}:{unit:"ГиБ"},bytes:72*G,now:change&&!i?change:{place:"ram"},places:[{place:"card",card:1,may:true,takesValue:false},{place:"ram",may:true,takesValue:true},{place:"ssd",may:false,error:"Not supported"}]}));
  resolve(error?{error:"Calculation failed. ".repeat(20)}:{parts,train:{engineId:"E1",config:{...server.slotConfig,card},values:{wave0:change?.value??"30"},
    changes:change?[change]:[],changedBytes:30*G,layout:window.running?{cards:[1],primary:1,modes:[]}:{cards:[0],primary:0,modes:[]},
    memory:{modelBytes:113202019848,residentExpertsBytes:30*G,ramWeightsBytes:30*G,ramCacheBytes:0,
      cards:window.running
        ? [{card:1,weightsBytes:1.38*G,cacheBytes:3*G,totalBytes:4.38*G,shortGiB:4.24,freeMiB:142}]
        : [{card:0,weightsBytes:22*G,cacheBytes:G,totalBytes:23*G,shortGiB:2,freeMiB:21000}]}}});
};
b.read="read"; b.warnings={}; b.sets=[];
b.bind(document,{admin:()=>true,write,trainNode:()=>node,patch,redraw:draw,saved:()=>window.saved?.(),notes:()=>({texts:{},unread:false})});
const {FoldPeek}=await import("/static/js/card-fold.js");
MachineDrawer.bind(document,FoldPeek.layerAbove);
const {ON_DEMAND} = await import("/static/js/on-demand-view.js");
new MachineDrag().bind(document,{aside:ON_DEMAND.drop,name:id=>MACHINE_PICK.nameOf(id),node:()=>node,cells:()=>MACHINE_PICK.cells,parts:(id,key)=>b.carryOf(id,key),patch});
draw();
Object.assign(window,{charts,draw,patch,report,finish,writes,requests,b,node,selectCell:(id)=>{b.inspect(id);draw()},setLang});
} catch(e){window.problem=e.stack}
</script>
"""


class RackTest:
    def __init__(self, chrome):
        self.c = chrome
        self.output = os.getenv("RACK_SHOTS")

    def screenshot(self, name):
        if self.output:
            data = self.c.call("Page.captureScreenshot")["data"]
            Path(self.output, f"{name}.png").write_bytes(base64.b64decode(data))

    def measure(self, step):
        result = self.c.eval("""(()=>{
          const rect=s=>document.querySelector(s)?.getBoundingClientRect();
          const lanes=[...document.querySelectorAll('.machine-rack-lanes .ui-lane')];
          const panel=rect('[data-machine-train]');
          return [rect('.machine-build')?.top, panel?.height,rect('.machine-rack-lanes')?.height,
            lanes.map(el=>el.offsetHeight),panel?.top>=lanes.at(-1).getBoundingClientRect().bottom,
            rect('.ui-lane-line')?.width,rect('.ui-lane-bar')?.width,rect('.machine-rack-lanes')?.width];
        })()""")
        print(self.width, step, result)
        self.screenshot(f"{self.width}-{step}")
        if step == "empty":
            self.initial = result
        else:
            assert result == self.initial, (step, result, self.initial)

    def clock(self):
        c = self.c
        c.eval("window.g=b.train.gauge;window.firstTimer=g.timer;draw()")
        assert c.eval("g.timer===firstTimer && g.seconds===5")
        c.eval("""(()=>{const select=document.querySelector('[data-rack-period]');
                        select.value=3;select.dispatchEvent(new Event('change',{bubbles:true}))})()""")
        assert c.eval("g.seconds===3 && g.timer!==firstTimer")
        page = c.call("Target.getTargetInfo")["targetInfo"]["targetId"]
        other = c.call("Target.createTarget", {"url": "about:blank"}, session=False)["targetId"]
        for _ in range(30):
            if c.eval("document.hidden"):
                break
            time.sleep(.05)
        assert c.eval("document.hidden")
        time.sleep(3.1)
        assert c.eval("g.index") == 0
        c.call("Target.activateTarget", {"targetId": page}, session=False)
        c.call("Target.closeTarget", {"targetId": other}, session=False)
        for _ in range(80):
            if c.eval("g.index===2"):
                break
            time.sleep(.05)
        assert c.eval("!document.hidden && g.index===2")
        c.click('[data-rack-step="-1"]')
        assert c.eval("g.index===1 && document.querySelectorAll('.rack-open').length===4")
        assert c.eval("[...document.querySelectorAll('.rack-open')].filter(el=>el.offsetHeight).length===1")
        c.click('[data-rack-step="-1"]')
        assert c.eval("g.index===0 && writes.length===0 && requests.length===0")

    def file_updates(self):
        c = self.c
        c.eval("""window.fileFact={file:"model/a.gguf",bytes:8,inUse:false,lastRun:null};
          node.modelCache.inventory=[{name:"model",files:[fileFact.file],bytes:8,fileFacts:[fileFact]}];patch()""")
        c.click('[data-t-id="cache"] .ui-lane-head')
        for change, expected in [("", "—"), ("lastRun=new Date(2026,11,14,12).getTime()/1000", "14.12.2026"),
                                 ("inUse=true", "в работе"), ("inUse=false", "14.12.2026"), ("lastRun=null", "—")]:
            if change:
                c.eval("fileFact." + change + ";patch()")
            assert c.eval("document.querySelector('.rack-detail tbody td:last-child').textContent") == expected
            assert c.eval("document.activeElement.hasAttribute('data-rack-close') && !writes.length && !requests.length")
        c.key("Escape", 27)
        c.eval("delete node.modelCache.inventory;patch()")

    def prepare(self, width, mobile=False):
        self.width = width
        c = self.c
        c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=810, deviceScaleFactor=1, mobile=mobile))
        for _ in range(100):
            if c.eval("!!window.problem || !!window.draw"):
                break
            time.sleep(.1)
        assert c.eval("!!window.draw"), c.eval("window.problem")

    def memory_total(self, machine):
        self.prepare(1440)
        scope = ".machine-map-totals" if machine else ".machine-glance"
        for lang, unit, board in (("ru", "ГиБ", "ГБ"), ("en", "GiB", "GB")):
            self.c.eval(f"setLang('{lang}').then(draw)")
            url, actual, total = self.c.eval(f"""(async () => {{
              const el = document.querySelector('{scope} [data-node-metric-val="box:vram"]');
              const rect = el?.getBoundingClientRect();
              const visible = el?.checkVisibility({{opacityProperty:true, visibilityProperty:true}})
                && document.elementFromPoint(rect.x + rect.width/2, rect.y + rect.height/2) === el;
              return [location.href, (await import('/static/js/i18n.js')).lang, visible ? el.innerText : null];
            }})()""")
            print(url, actual, total)
            self.screenshot(f"total{scope}-{lang}")
            expected = "1.0 / 48.0 " + (unit if machine else board)
            assert (actual, total) == (lang, expected), (url, actual, total, lang, expected)

    def run(self, width):
        self.prepare(width)
        c = self.c
        if width == 1440:
            self.clock()
        self.file_updates()
        self.measure("empty")
        c.eval("selectCell('c1')")
        self.measure("loading")
        c.eval("finish()")
        self.measure("first")
        assert self.initial[4] and len(self.initial[3]) == 4
        assert self.initial[5] == self.initial[6]
        if width >= 1400:
            assert self.initial[2:4] == [214, [40]*4]
        assert c.eval("document.querySelector('.train-head').title.includes('105,4\u00a0ГиБ')")
        assert c.eval("document.querySelector('.rack-now').innerText") == "20,5\u00a0ГиБ"
        assert c.eval("document.querySelector('.train-step input').placeholder==='30' && document.querySelector('.train-step').innerText.includes('ГиБ')")
        c.click('[data-rack-step="0"]')
        c.key("ArrowLeft", 37)
        assert c.eval("b.train.gauge.index") == 4
        self.measure("power")
        c.click('[data-t-id="gpu-0:power"]')
        assert c.eval("charts.at(-1)") == "node:box:power"
        c.key("ArrowRight", 39)
        assert c.eval("b.train.gauge.index") == 0
        c.click("[data-rack-menu]")
        c.eval("document.querySelector('select[data-rack-period]').focus()")
        c.key("ArrowRight", 39)
        assert c.eval("b.train.gauge.index") == 0
        c.eval("document.activeElement.blur()")
        c.click('[data-t-id="cache"] .ui-lane-head')
        assert c.eval("document.querySelector('.rack-detail').innerText.includes('163,0\u00a0ГиБ')")
        self.measure("disk")
        c.key("Escape", 27)
        assert c.eval("!document.querySelector('.rack-detail')")
        c.eval("report()")
        self.measure("refresh")
        c.eval("finish(false,12)")
        self.measure("long")
        assert c.eval("document.querySelectorAll('[data-wagon]').length") == 13
        c.eval("document.querySelector('.train-wagons').scrollLeft=100")
        for _ in range(3):
            c.eval("report();finish(false,12)")
        assert c.eval("document.querySelector('.train-wagons').scrollLeft") == 100
        assert c.eval("b.train.gauge.paused && b.train.gauge.index===0")
        c.eval("document.querySelector('.train-wagons').scrollLeft=0")
        self.measure("reports")
        wagon = '[data-wagon="wave0"]'
        target = '[data-t-id="gpu-1"] .ui-lane-line'
        c.click(wagon + " strong")
        c.click('[data-t-id="cache"] .ui-lane-line')
        assert c.eval("b.train.failure") == "Not supported"
        self.measure("forbidden")
        c.click('[data-train-action="cancel"]')
        self.drag(wagon + " strong", target)
        assert c.eval("requests.at(-1).placement?.card") == 1
        self.measure("drag")
        c.eval("finish(true)")
        assert c.eval("document.querySelector('.train-commit [role=alert]').textContent.includes('Calculation failed')")
        self.measure("error")
        c.click('[data-train-action="cancel"]')
        self.measure("cancel")
        c.click(wagon + " strong")
        c.click(target)
        assert c.eval("b.train.pending")
        c.eval("finish()")
        self.measure("moved")
        c.click('[data-train-action="cancel"]')
        c.eval("finish()")
        assert c.eval("!b.train.draft && writes.length===0")
        c.eval("document.querySelector('[data-wagon=wave0]').focus()")
        c.key("Enter", 13)
        c.eval("document.querySelector('[data-t-id=gpu-1] .ui-lane-head').focus()")
        c.key("Enter", 13)
        assert c.eval("b.train.pending")
        c.eval("finish()")
        self.measure("keyboard")
        c.eval("report()")
        # Apply keeps keyboard focus while the new plan is pending, so the editor blocks presses with aria-disabled.
        assert c.eval("""document.querySelector('[data-t="machine-train-apply"]').ariaDisabled === 'true' &&
          !!document.querySelector('[data-train-action="cancel"]') && !!document.querySelector('[data-t-state="weighing"]')""")
        c.click('[data-t="machine-train-apply"]')
        assert c.eval("writes.length") == 0
        c.eval("finish()")
        assert c.eval("writes.length===0 && !!b.train.draft")
        c.click('[data-train-action="save"]')
        assert c.eval("writes.length===1 && writes[0].config.card===1")
        self.measure("saved")
        c.eval("selectCell('')")
        self.measure("cleared")
        c.eval("setLang('de').then(draw)")
        assert c.eval("document.querySelector('[data-rack-name]').innerText") == "Frei"
        c.eval("selectCell('c1');finish(false,12)")
        self.measure("de")
        c.eval("document.querySelector('[data-train-value=wave0]').focus()")
        c.key("2", 50)
        c.key("4", 52)
        c.eval("report();finish(false,12)")
        c.eval("draw()")
        assert c.eval("document.activeElement.dataset.trainValue==='wave0' && document.activeElement.value==='24'")
        c.key("Enter", 13)
        assert c.eval("requests.at(-1).placement?.value==='24'")
        c.eval("finish(false,12)")
        self.measure("budget")
        c.click('[data-train-action="cancel"]')
        c.eval("finish(false,12)")
        assert c.eval("writes.length===1")
        self.steady_head()
        c.eval("document.querySelector('[data-machine-head]').remove()")
        assert c.eval("!b.train.gauge.events")

    def steady_head(self):
        """#694. Include the chevron inside the menu button, not just its fixed grid cell."""
        c = self.c
        boxes = []
        for value in (9.9, 100, None, 0, 55):
            c.eval(f"window.reading={value if value is not None else 'null'}")
            c.eval("""node.temperatures=reading===null?[]:[{sensor:"chip",part:reading>50?"card":"network",tempC:reading}];
              node.gpus.forEach(g=>Object.assign(g,{utilizationGpuPct:reading,powerDrawW:reading*5,
                memoryTotalMiB:65536,memoryUsedMiB:reading*512}));draw()""")
            boxes.append(c.eval("""[...document.querySelectorAll('.machine-map-totals,.machine-map-total,.machine-tools,'+
              '.rack-switch button,[data-rack-menu] svg,.rack-ticks,.ui-lane-metrics')].map(el=>{
              const r=el.getBoundingClientRect();return [r.x,Math.round(r.y+r.height/2),r.width]})"""))
            c.click('[data-rack-step="1"]')
        assert all(box == boxes[0] for box in boxes), boxes

    def mouse(self, kind, target):
        x, y = self.c.eval(f"""(()=>{{const r=document.querySelector('{target}').getBoundingClientRect();
          return [r.x+r.width/2,r.y+r.height/2]}})()""")
        self.c.call("Input.dispatchMouseEvent", dict(type=kind, x=x, y=y, button="left",
                    buttons=int(kind != "mouseReleased"), clickCount=1))

    def drag(self, wagon, target):
        self.mouse("mousePressed", wagon)
        self.mouse("mouseMoved", target)
        self.mouse("mouseReleased", target)


class RackReview(RackTest):
    """Regressions with a report or a plan response between separate physical pointer events."""
    wagon = '[data-wagon="wave0"] strong'
    gpu = '[data-t-id="gpu-1"] .ui-lane-line'
    ram = '[data-t-id="ram"] .ui-lane-line'
    save = '[data-train-action="save"]'
    cancel = '[data-train-action="cancel"]'

    def run(self, width, case):
        self.prepare(width)
        c = self.c
        c.click('[data-rack-step="0"]')
        if self.output:
            self.output = Path(self.output, case)
            self.output.mkdir(exist_ok=True)
        if case == "health":
            return DiskHealthTest(c).run(width)
        if case.startswith("visual"):
            return self.visual(case)
        if case == "picker":
            return self.picker()
        if case == "forecast":
            return self.forecast()
        if case == "copies":
            return self.copies()
        if case == "controls":
            return self.controls()
        if case == "covered":
            c.eval("""node.servers.push({...node.servers[0],cellId:'c2',status:'running',phase:'running',
              slotConfig:{MODEL_FILE:'Other/a.gguf'},gpuMem:{0:8192}});
              Object.assign(node.gpus[0],{memoryUsedMiB:8192,memoryFreeMiB:16384});draw()""")
        c.eval("selectCell('c1');finish()")
        if case == "chart":
            self.chart()
        if case == "disk":
            return self.disk()
        self.measure("empty")
        c.click(self.wagon)
        c.click(self.gpu)
        c.eval("finish(false,12)")
        assert c.eval("!!b.train.draft && writes.length===0")
        if case == "chart":
            self.chart()
        elif case == "covered":
            self.covered()
        elif case == "stale":
            self.stale()
        elif case.startswith("hold"):
            self.hold(case)
        else:
            self.press(case)
        self.measure("end")

    def forecast_marks(self, previous_ram=None):
        marks = self.c.eval("""[...document.querySelectorAll('.rack-left')]
          .filter(left=>left.querySelector('svg,[role=img]') || left.title==='Предыдущий прогноз')
          .map(left=>{
            const icon=left.querySelector('[role=img] > svg.caravan-icon[data-icon=refresh]');
            return [left.closest('[data-t-id]').dataset.tId, left.textContent.trim(), left.title,
              icon?.parentElement.getAttribute('aria-label'), left.querySelectorAll('svg').length,
              !!icon?.querySelector('path[d]') && icon.getBoundingClientRect().width>=12 && left.scrollWidth<=left.clientWidth+1];
          }).sort()""")
        label = "Предыдущий прогноз"
        expected = [["gpu-1", "1,0\u00a0ГиБ", label, label, 1, True], ["ram", previous_ram, label, label, 1, True]]
        assert marks == (expected if previous_ram else []), marks

    def picker(self):
        c = self.c
        c.eval("""(async()=>{
          const {MachinePlan}=await import('/static/js/machine-plan.js');
          b.assembly.fix({host:'box',runner:'basalt',file:'pack.basalt',values:{}});
          b.launch=()=>b.assembly.read();
          b.plan=new MachinePlan();
          b.train.config=async()=>({build:{laid:()=>({config:{},values:{},engineId:"E33"})}});
          b.mountTrain(document);
        })()""")
        c.eval("pendingPlan({key:'trainExplicit',error:'choose'})")
        targets = c.eval("""[...document.querySelectorAll('.train-head b,.train-head strong,[data-train-action=main],[data-train-action=retry]')]
          .map(el=>{const r=el.getBoundingClientRect();return !!el.innerText && [.15,.5,.85].every(k=>
            el.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height*k)))})""")
        assert targets == [True] * 5, targets
        self.screenshot(f"picker-{self.width}")
        c.click('[data-train-action="retry"]')
        assert c.eval("requests.length===2 && !requests.at(-1).placement")
        c.eval("pendingPlan({key:'trainExplicit',error:'choose'})")
        c.click('[data-train-action="main"][value="1"]')
        assert c.eval("requests.at(-1).placement.cards[0]===1 && !writes.length")

    def forecast(self):
        """A report can arrive in the middle of a delayed answer for a fixed placement."""
        c = self.c
        c.eval("""(async()=>{
          const {PlaceEstimate}=await import('/static/js/launch-path-state.js');
          const {LaunchStage}=await import('/static/js/launch-stage.js');
          b.assembly.fix({host:'box',runner:'llama-server',file:'x.gguf',values:{budget:'30'}});
          b.launch=()=>b.assembly.read();
          b.launchAliases=()=>null;
          const {MachinePlan}=await import('/static/js/machine-plan.js');
          b.plan=new MachinePlan();
          b.plan.set('new',{fields:{ENV:'CUDA_VISIBLE_DEVICES=1'}},{target:'1'});
          // This case owns its synthetic stage and mounts each report explicitly.
          b.redraw=()=>{};
          b.train.config=async launch=>({build:{laid:fields=>({config:fields,values:launch.values,engineId:"E1"})}});
          b.drawn.estimate=new PlaceEstimate({verdict:'fits',cards:[{index:1,gb:7}],ramUnknown:true});
          document.querySelector('.machine-build').innerHTML=LaunchStage.placeHtml({
            builder:b,facts:{planned:true,canStart:true,admin:true},choice:'',estimate:b.drawn.estimate});
          node.gpus[1].memoryFreeMiB=8192;
          window.tickPlan=()=>{node.cpu.ram.usedGb++;node.gpus[1].memoryUsedMiB=24576-node.gpus[1].memoryFreeMiB;b.mountTrain(document)};
          window.weigh=(margin=6074)=>{
            const G=2**30;
            return {needVsBound:{said:'fits',needMiB:44167,roomMiB:1024,boundMiB:45191+margin},
              train:{ramShortGiB:0,config:{...b.plan.fields},values:{budget:"30"},engineId:"E1",layout:{cards:[1],primary:1},memory:{ramWeightsBytes:30*G+2114*2**20,ramDenseBytes:2114*2**20,
                residentExpertsBytes:30*G,cards:[{card:1,weightsBytes:7*G,totalBytes:7*G,freeMiB:node.gpus[1].memoryFreeMiB,shortGiB:node.gpus[1].memoryFreeMiB==null?null:Math.max(0,7-node.gpus[1].memoryFreeMiB/1024)}]}}};
          };
          window.figures=()=>['.launch-estimate > span','[data-t-id=ram] .rack-left','[data-t-id=ram] .train-caption',
            '[data-t-id=gpu-1] .rack-left','[data-t-id=gpu-1] .train-caption'].map(s=>document.querySelector(s)?.textContent);
          tickPlan();
        })()""")
        c.eval("pendingPlan(weigh());b.train.gauge.index=1;b.train.gauge.toggle(true);window.focused=document.activeElement;void 0")
        self.measure("empty")
        first = c.eval("figures()")
        self.forecast_marks()
        assert all(first) and "32,06" in first[0] and first[1] == "5,93\u00a0ГиБ", first
        observed = []
        for step in ("used", "used-again", "third-report"):
            c.eval("tickPlan()")
            self.measure(step)
            self.forecast_marks(first[1])
            observed.append(c.eval("figures()"))
        print("previous", first, "during refresh", observed)
        assert c.eval("focused===document.activeElement && !document.querySelector('.rack-menu').hidden")
        c.key("Escape", 27)
        c.eval("window.focused=document.activeElement;void 0")
        self.measure("visible")
        self.forecast_marks(first[1])
        for values in observed:
            assert all(values) and all("32,06" in values[i] for i in (0, 2)) and first[1] in values[1], values
            assert first[3] in values[3] and "7,0" in values[4] and "Предыдущий" in values[0], values
            assert all("Предыдущий" in values[i] for i in (2, 4)), values
        assert c.eval("requests.length===2 && focused.matches('[data-rack-menu]')")
        c.eval("pendingPlan(weigh(4096))")
        self.measure("more-pending")
        self.forecast_marks("4\u00a0ГиБ")
        assert c.eval("requests.length===3 && figures()[0].includes('Предыдущий')")
        c.eval("pendingPlan(weigh(3072))")
        self.measure("fresh")
        self.forecast_marks()
        assert c.eval("figures()[1]==='3\u00a0ГиБ' && !figures()[0].includes('Предыдущий') && focused===document.activeElement")
        for free, verdict in ((6144,"none"),(8192,"card"),(None,"unknown"),(6144,"none"),(8192,"card")):
            c.eval(f"node.gpus[1].memoryFreeMiB={free if free else 'null'};tickPlan()")
            assert c.eval("b.train.refreshing && !b.train.ready(b.plan) && b.plan.trainPlace().verdict==='unknown'")
            c.eval("pendingPlan(weigh())")
            result = c.eval("""[b.plan.trainPlace().verdict,b.train.ready(b.plan),
              document.querySelector('[data-t-id=gpu-1] .rack-warning').textContent]""")
            assert result[:2] == [verdict, verdict != "none"], result
            assert ("Не хватает" in result[2]) == (verdict == "none"), result
            assert ("Нет замера" in result[2]) == (free is None), result
        c.eval("tickPlan()")
        c.eval("pendingPlan({error:'refused'})")
        self.measure("failed")
        self.forecast_marks()
        assert c.eval("!figures()[0].includes('32,06') && !figures()[2] && !writes.length")
        c.eval("b.mountTrain(document)")
        c.eval("pendingPlan(weigh())")
        assert c.eval("figures()[1]==='5,93\u00a0ГиБ'")
        c.eval("tickPlan()")
        c.eval("window.late=pendingPlan;b.plan.fields.ENV='CUDA_VISIBLE_DEVICES=0';b.mountTrain(document)")
        c.eval("late(weigh())")
        self.measure("changed")
        self.forecast_marks()
        assert c.eval("!figures()[2] && !figures()[0].includes('32,06')")
        c.eval("b.assembly.release();b.mountTrain(document);pendingPlan(weigh())")
        self.measure("released")
        self.forecast_marks()
        assert c.eval("!figures()[2] && !figures()[0].includes('32,06') && !writes.length")

    def controls(self):
        c = self.c
        self.measure("empty")
        c.click("[data-train-builds]")
        assert c.eval("document.querySelector('#machine-edge-builds').dataset.open==='pinned'")
        c.key("Escape", 27)
        c.click("[data-rack-menu]")
        assert c.eval("document.activeElement.dataset.rackChoice==='0'")
        assert c.eval("[...document.querySelector('[data-rack-period]').options].map(o=>Number(o.value))") == [3, 5, 10, 15]
        c.eval("""(()=>{const period=document.querySelector('[data-rack-period]');period.focus();period.value='15';
          period.dispatchEvent(new Event('change',{bubbles:true}));draw()})()""")
        assert c.eval("b.train.gauge.seconds===15 && document.activeElement.hasAttribute('data-rack-period')")
        c.click('[data-rack-choice="1"]')
        assert c.eval("document.activeElement.hasAttribute('data-rack-menu') && b.train.gauge.index===1")
        c.eval("window.running=true;Object.assign(node.servers[0],{phase:'running',status:'running'});selectCell('c1');finish()")
        assert c.eval("b.train.gauge.paused && b.train.gauge.seconds===15 && b.train.gauge.index===1")
        assert c.eval("[...document.querySelectorAll('.rack-left')].map(el=>el.textContent)") == ["20,5\u00a0ГиБ", "—", "—", "—"]
        c.eval("document.querySelector('[data-train-cards]').focus()")
        c.key(" ", 32)
        assert c.eval("document.activeElement.dataset.trainAction==='main' && !b.train.selected")
        c.eval("report();finish()")
        assert c.eval("document.activeElement.dataset.trainAction==='main' && !writes.length")
        self.measure("cards")
        c.key("Escape", 27)
        assert c.eval("document.activeElement.hasAttribute('data-train-cards')")
        c.click("[data-train-cards]")
        c.click('[data-train-action="main"][value="0"]')
        assert c.eval("requests.at(-1).placement.cards.join(',')==='0' && !writes.length")
        c.eval("finish()")
        c.key("Escape", 27)
        c.click('[data-train-action="cancel"]')
        c.eval("finish()")
        c.click('[data-train-adjust][value="1"]')
        assert c.eval("requests.at(-1).placement.value==='31' && !writes.length")
        c.eval("finish()")
        c.click(self.cancel)
        c.eval("finish()")
        assert c.eval("!b.train.draft && !writes.length && document.querySelector('.train-step input').placeholder==='30'")
        self.measure("discarded")

    def copies(self):
        c = self.c
        c.eval("""(async()=>{
          const {DiskActions}=await import('/static/js/disk-actions.js');
          const {ModelDisk}=await import('/static/js/model-disk.js');
          const {t}=await import('/static/js/i18n.js');
          const file='speech/q/m.gguf', bytes=1621350154;
          const row=inUse=>({name:'speech/q',bytes,files:[file],inUse:true,loading:false,held:false,complete:true,
            fileFacts:[{file,bytes,inUse,lastRun:null}]});
          const cache=node.modelCache;
          cache.disk.mount='/disk';
          Object.assign(cache,{reserveBytes:20*2**30,inventory:[row(false)],off:false,modelsBytes:bytes,madeBytes:0});
          Object.assign(cache.work,{inventory:[row(true)],modelsBytes:bytes,madeBytes:0});
          DiskActions.bind(document,{disk:()=>ModelDisk.of(node,'',true),source:()=>null});
          window.flip=()=>{
            for (const shelf of [cache,cache.work]) {
              const fact=shelf.inventory[0].fileFacts[0];
              fact.inUse=!fact.inUse;
            }
            ModelDisk.patch(document,node);
            patch();
          };
          window.states=key=>{
            const rows=[...document.querySelectorAll('.ds-row')];
            return rows.length===2 && rows[0].dataset.diskPart===key+'/speech/q' &&
              rows.every((el,i)=>el.classList.contains('ds-used')===(i===0) &&
                el.querySelector('summary span:last-child').textContent===t(i?'diskProtected':'cacheQuantInUse') &&
                el.scrollWidth<=el.clientWidth+1) && !document.querySelector('[data-work-quant-delete]');
          };
          draw();
        })()""")
        for lang in ("ru","en","de","es","ar","zh"):
            c.eval(f"setLang('{lang}').then(draw)")
            c.click("#machine-edge-disk .edge-label")
            assert c.eval("states('work')"), lang
            c.eval("document.querySelector('.ds-row summary').focus()")
            c.key(" ", 32)
            assert c.eval("document.querySelector('.ds-row').open")
            self.measure("empty")
            self.measure("active-"+lang)
            c.eval("flip()")
            assert c.eval("states('cache') && document.activeElement.closest('details')?.dataset.diskPart==='work/speech/q'"), lang
            self.measure("protected-"+lang)
            c.key(" ", 32)
            assert c.eval("![...document.querySelectorAll('.ds-row')].some(el=>el.open)")
            c.eval("flip()")
            assert c.eval("states('work') && !writes.length && !requests.length")
            c.key("Escape", 27)
            assert c.eval("document.activeElement.matches('#machine-edge-disk .edge-label')")
            self.measure("copies-"+lang)

    def disk(self):
        c = self.c
        for free, gap in ((9, 211), (0, 220), (183, 37), (220, 0), (None, None)):
            amount = "undefined" if free is None else f"{free}*2**30"
            c.eval(f"b.train.current.train.memory.modelBytes=200*2**30;node.modelCache.disk.freeBytes={amount};draw()")
            c.click('[data-t-id="cache"] .ui-lane-head')
            words = c.eval("document.querySelector('.rack-detail').innerText")
            print("disk", free, gap, words.splitlines()[-1])
            if gap:
                assert f"не хватит {gap},0\u00a0ГиБ" in words
            else:
                assert "не хватит" not in words
            if free is not None:
                assert f"примерно {max(0, free-20)},0\u00a0ГиБ" in words
            else:
                assert "Размер неизвестен" in words
            self.measure("empty" if free == 9 else str(free))
            c.key("Escape", 27)

    def stale(self):
        c = self.c
        c.eval("report();finish(true)")
        assert c.eval("b.train.stale")
        self.mouse("mousePressed", self.wagon)
        self.mouse("mouseMoved", self.ram)
        c.eval("window.late=window.pendingPlan")
        c.key("Escape", 27)
        self.mouse("mouseReleased", self.ram)
        c.eval("""document.querySelector('[data-train-action="save"]')?.click();b.train.save();late({error:'late'})""")
        assert c.eval("writes.length===0 && b.train.refreshing"), c.eval("[writes.length,b.train.stale,b.train.refreshing]")
        c.eval("finish(true)")
        assert c.eval("b.train.stale && !writes.length")
        c.click('[data-train-action="retry"]')
        c.eval("window.revised=true;finish()")
        assert c.eval("!b.train.stale && b.train.changed && !writes.length")
        self.measure("rechecked")
        c.click(self.save)
        assert c.eval("writes.length===1 && writes[0].config.revised")

    def hold(self, case):
        c = self.c
        # A save already requested by the editor waits for a newer report. A new press is disabled meanwhile.
        c.eval("window.delaySave=true;report();void b.train.save()")
        self.mouse("mousePressed", self.wagon)
        c.eval("window.oldCarry=b.train.carry('c1','wave0');finish()")
        assert c.eval("b.train.saving && writes.length===1")
        self.measure("saving")
        if case == "holdLate":
            c.eval("saveReply({ok:true})")
        self.mouse("mouseMoved", self.ram)
        if case == "holdEscape":
            c.key("Escape", 27)
        self.mouse("mouseReleased", self.ram)
        c.eval("finish()")
        if case != "holdLate":
            c.eval("saveReply({ok:false,error:'refused'})" if case == "holdFailure" else "saveReply({ok:true})")
        c.eval("oldCarry.hover('ram');oldCarry.drop();oldCarry.abort()")
        assert c.eval("!b.train.saving && !b.train.pending && writes.length===1 && requests.length===3"), c.eval(
            "[b.train.saving,b.train.pending,writes.length,requests.length]")
        if case == "holdFailure":
            assert c.eval("!!b.train.draft && !!b.train.failure")
        else:
            assert c.eval("!b.train.draft && b.train.current.train.config.card===1")

    def press(self, case):
        c = self.c
        target = self.cancel if case == "cancel" else self.save
        self.mouse("mousePressed", target)
        c.eval("report()")
        assert c.eval("writes.length===0 && !!b.train.draft")
        if case in ("cancel", "changed"):
            c.eval("window.revised=true")
        c.eval("finish()")
        if case == "replace":
            c.eval("draw()")
        assert c.eval("writes.length===0 && !!b.train.draft")
        self.measure("pressed")
        self.mouse("mouseReleased", self.ram if case == "outside" else target)
        if case == "cancel":
            assert c.eval("!b.train.draft && writes.length===0")
        elif case in ("changed", "outside"):
            assert c.eval("!!b.train.draft && writes.length===0")
            c.click(self.save)
            assert c.eval("writes.length===1 && !!writes[0].config.revised===!!window.revised")
        else:
            assert c.eval("!b.train.draft && writes.length===1")

    def covered(self):
        c = self.c
        button = '[data-machine-pick="c2"].ui-lane-blk'
        c.click(button)
        assert c.eval("b.inspected==='c1' && !!b.train.draft && !!document.querySelector('.rack-detail')"), c.eval(
            "[b.inspected,!!b.train.draft,!!document.querySelector('.rack-detail')]")
        self.measure("detail")
        c.key("Escape", 27)
        c.eval("""document.querySelector('[data-machine-pick="c2"].ui-lane-blk').focus()""")
        assert c.eval("!document.activeElement.matches('.ui-lane-blk')")
        c.eval("selectCell('')")
        c.click(button)
        assert c.eval("b.inspected==='c2' && !writes.length")

    def chart(self):
        c = self.c
        before = c.eval("[requests.length,!!b.train.draft]")
        c.click('[data-rack-step="-1"]')
        c.click(self.wagon)
        c.click('[data-t-id="gpu-1:power"] .ui-lane-metric-val')
        c.eval("""document.querySelector('[data-t-id="gpu-1:power"]').click()""")
        assert c.eval("[requests.length,!!b.train.draft]") == before and c.eval(
            "charts.slice(-2).join(',')==='node:box:power,node:box:power' && b.train.selected==='wave0' && !writes.length")
        c.click(self.wagon)
        c.click('[data-rack-step="1"]')

    def visual(self, case):
        c = self.c
        c.eval("""(async()=>{
          const {ON_DEMAND}=await import('/static/js/on-demand-view.js');
          const name='Long model name in a group with a long assembly label';
          ON_DEMAND.read=()=>({state:'read',answer:{groups:[{id:'grp',on:true,hostId:'box',cards:[1],sliceMinutes:5,waitSeconds:10,
            cells:[{cellId:'c1',output:'mm:c1',name,mark:'open',lastRun:{state:'unmeasured'}}],
            switch:{state:'steady',holders:[{cellId:'c1',since:800}],history:[]}}]}});
          Object.assign(node.servers[0],{phase:'running',status:'running',model:name,gpuMem:{1:31949},ramBytes:42.8*2**30});
          Object.assign(node.gpus[1],{name:'NVIDIA GeForce RTX 5090',temperatureC:46,memoryUsedMiB:32400,memoryTotalMiB:32542,memoryFreeMiB:142});
          node.cpu.ram={totalGb:60.5,usedGb:49.9,availableGb:10.6};
          node.modelCache.disk.mount='/mnt/fast';
          window.running=true;draw();
        })()""")
        self.measure("empty")
        c.eval("selectCell('c1')")
        self.measure("loading")
        c.eval("finish()")
        self.measure("train")
        if case == "visualName":
            side = c.eval("""(()=>{const s=document.querySelector('[data-t-id=gpu-1] .ui-lane-side');
              return [s.innerText,s.clientWidth,s.scrollWidth]})()""")
            assert c.eval("""(()=>{const n=document.querySelector('[data-t-id=gpu-1] .ui-lane-label');
              return n.innerText==='GPU 1' && n.scrollWidth<=n.clientWidth})()""")
            assert side[0].startswith("RTX 5090") and side[1] >= side[2] > 0, side
            assert c.eval("""document.querySelector('[data-t-id=cache] .ui-lane-head').innerText.includes('/mnt/fast')""")
            c.click('[data-rack-step="-1"]')
            assert c.eval("""(()=>{const chart=document.querySelector('[data-t-id="gpu-1:power"] .ui-lane-metric-spark');
              const r=chart.getBoundingClientRect(),name=document.querySelector('[data-t-id=gpu-1] .ui-lane-head');
              return r.width>0 && r.x>=name.getBoundingClientRect().right && r.right<=innerWidth})()""")
            self.measure("graph")
            c.click('[data-t-id="cache"] .ui-lane-head')
            assert c.eval("""['/disk/cache','/disk/work'].every(t=>document.querySelector('.rack-detail').innerText.includes(t))""")
            c.key("Escape", 27)
            return
        for step in ("current", "repeated"):
            if step == "repeated":
                c.eval("report();finish();draw()")
            self.measure(step)
            for lane, size in (("gpu-1", "31,2"), ("ram", "42,8")):
                assert c.eval(f"""(()=>{{const lane=document.querySelector('[data-t-id={lane}]');
                  const bar=lane.querySelector('.ui-lane-bar');
                  return getComputedStyle(bar).opacity==='1' && getComputedStyle(bar).visibility==='visible' &&
                    bar.innerText.includes('{size}') && !!bar.querySelector('.ui-lane-blk--other') &&
                    bar.querySelector('button strong').innerText.includes('Long model name') &&
                    bar.querySelector('button span').scrollWidth<=bar.querySelector('button span').clientWidth}})()"""), lane
        c.click('[data-t-id="gpu-1"] .ui-lane-head')
        assert c.eval("""['Long model name','31,2\u00a0ГиБ','1,4\u00a0ГиБ','KV'].every(t=>document.querySelector('.rack-detail').innerText.includes(t))""")
        self.measure("parts")
        c.key("Escape", 27)
        c.click(self.wagon)
        c.click(self.gpu)
        c.eval("finish()")
        self.measure("draft")
        assert c.eval("""!!b.train.draft && !!document.querySelector('.is-forecast .train-length')
          && getComputedStyle(document.querySelector('[data-t-id=gpu-1] .ui-lane-bar')).visibility==='visible'""")
        c.click(self.cancel)
        c.eval("finish()")
        self.measure("cancelled")
        assert c.eval("writes.length===0")


class RackTouch(RackReview):
    """Chrome can send click to a replacement control after pointerup."""
    cases = ("alias", "aliasFail", "aliasTouch", "aliasChanged", "aliasTouchDenied", "aliasTouchCell", "aliasSets",
             "aliasBefore", "aliasFailAfter", "aliasFile",
             "changed", "late", "keyboard", "otherCell", "retry", "lateRetry", "same", "redraw",
             "ordinary", "cancel", "abort", "outside")

    def touch(self, kind, point=None):
        self.c.call("Input.dispatchTouchEvent", dict(type=kind, touchPoints=[point] if point else []))

    def point(self, selector):
        return self.c.eval(f"""(()=>{{const r=document.querySelector('{selector}').getBoundingClientRect();
          return {{x:r.x+r.width/2,y:r.y+r.height/2}}}})()""")

    def aliases(self, case):
        """#694. The catalog completes between native press and release, or just outside them."""
        c = self.c
        c.eval("window.readSets=" + str("Sets" in case).lower())
        c.eval("""(async()=>{
          const {AliasCatalogReader}=await import("/static/js/build-values.js");
          // The page asked the engine IDs at its first drawing, for the marks of its list of models (#720), and this page has no
          // controller to answer: the reading is made unasked again, so that the one this case times is the builder's own.
          AliasCatalogReader.PAGE.data=null;AliasCatalogReader.PAGE.asking=null;b.idsAsked=null;
          AliasCatalogReader.PAGE.call=()=>new Promise((ok,no)=>{
            window.fileCatalog=()=>ok({aliases:[{id:"aux",name:"File",template:{type:"file"},commands:{E1:{places:{ram:["x"]}}}}]});
            window.catalog=fail=>fail?no(new Error("offline")):ok({aliases:[{id:"wave0",name:"Experts"}],
              engineIds:[{number:"E1",engine:"llama-server",version:{kind:"package"},resolvedVersion:"b91234"}],
              groups:[],roles:[],unread:0});
          });
          if (window.readSets) {
            b.read="";
            b.ask=async()=>({sets:[],warnings:{}});
            b.aliases=()=>AliasCatalogReader.PAGE.read();
            window.setsReady=b.readOnce();
          }
          node.servers.push({...node.servers[0],cellId:"c2"});
          selectCell("c1");finish();
        })()""")
        if "File" in case:
            c.eval("""b.train.current.train.values.aux="aux.gguf";
              window.catalog=window.fileCatalog""")
        reply = "catalog(" + str("Fail" in case).lower() + ");Promise.all([b.idsAsked,window.setsReady])"
        engine = "document.querySelector('[data-build-step=engine] strong').textContent"
        assert c.eval(engine) == "llama.cpp"
        if "Before" in case:
            c.eval(reply)
        c.eval("""window.pressed=document.querySelector('[data-wagon=wave0] strong');
          window.clicks=0;document.addEventListener('click',e=>{if(e.target.closest('[data-wagon]')) clicks++},true)""")
        touch = "Touch" in case
        point = self.point(self.wagon)
        if touch:
            self.touch("touchStart", point)
        else:
            self.mouse("mousePressed", self.wagon)
        if "Before" not in case and "After" not in case:
            c.eval(reply)
        if not any(key in case for key in ("Fail", "After", "File")):
            assert c.eval(engine) == "E1 · llama.cpp b91234"
        assert not c.eval("b.train.selected")
        if "Changed" in case:
            c.eval("window.revised=true;report();finish()")
        if "Denied" in case:
            c.eval("b.train.current.parts[0].places[0].may=false;b.train.draw()")
        if "Cell" in case:
            c.eval("selectCell('c2');finish()")
        if "Cell" not in case and "Changed" not in case and "Denied" not in case:
            assert c.eval("pressed.isConnected")
        if touch:
            self.touch("touchEnd")
        else:
            c.call("Input.dispatchMouseEvent", dict(type="mouseReleased", **point, button="left", clickCount=1))
        result = c.eval("[clicks,b.train.selected,writes.length]")
        print(case, self.width, result)
        if any(key in case for key in ("Changed","Denied","Cell")):
            assert not result[1] and not result[2], result
            if "Cell" not in case:
                assert c.eval("document.querySelector('.train-commit').innerText.includes('Выберите вагон ещё раз')")
            return
        assert result == [1, "wave0", 0], result
        if "File" in case:
            assert c.eval("!!document.querySelector('[data-wagon=aux]')")
        c.click(self.gpu)
        if "After" in case:
            c.eval(reply)
        assert c.eval("requests.at(-1).placement?.card===1")
        assert c.eval("b.train.aliases.length") == (0 if "Fail" in case else 1)
        c.eval("finish()")
        assert c.eval("!!b.train.draft && !writes.length")

    def run(self, width, mobile, case):
        c = self.c
        self.prepare(width, mobile)
        c.call("Emulation.setTouchEmulationEnabled", dict(enabled=True, maxTouchPoints=1))
        if self.output:
            self.output = Path(self.output, "mobile" if mobile else "touch", case)
            self.output.mkdir(parents=True, exist_ok=True)
        assert c.eval("innerWidth") == width
        c.click('[data-rack-step="0"]')
        if case.startswith("alias"):
            return self.aliases(case)
        if case == "otherCell":
            c.eval("node.servers.push({...node.servers[0],cellId:'c2',slotConfig:{MODEL_FILE:'Other/a.gguf'}});draw()")
        self.measure("empty")
        c.eval("selectCell('c1');finish()")
        c.click(self.wagon)
        c.click(self.gpu)
        c.eval("finish(false,12)")
        assert c.eval("!!b.train.draft && !writes.length")
        c.eval("""window.events=[];
          for(const type of ['pointerdown','pointercancel','pointerup','click'])
            window.addEventListener(type,e=>events.push([type,e.pointerType,e.pointerId,
              e.target.closest('[data-train-action]')?.dataset.trainAction,b.inspected,b.train.revision,writes.length]),true)""")
        point = self.point(self.cancel if case == "cancel" else self.save)
        if case == "outside":
            point["x"] = c.eval("""document.querySelector('[data-train-action="save"]').getBoundingClientRect().left+3""")
        self.touch("touchStart", point)
        if case != "ordinary":
            c.eval("report()")
        assert c.eval("writes.length===0 && !!b.train.draft")
        if case in ("changed", "keyboard", "cancel"):
            c.eval("window.revised=true;finish()")
            assert c.eval("b.train.changed && document.querySelector('.train-commit').innerText.includes('План изменился')")
        elif case in ("late", "lateRetry"):
            # Finish after the release listener has run, while Chrome still owes the native click.
            reply = "window.revised=true;finish()" if case == "late" else "finish(true)"
            c.eval(f"window.addEventListener('pointerup',()=>{{{reply}}},{{once:true}})")
        elif case == "otherCell":
            c.eval("selectCell('c2');finish()")
            c.eval("void b.train.preview({kind:'part',aliasId:'wave0',place:'card',card:1})")
            c.eval("finish()")
            assert c.eval("b.inspected==='c2' && !!b.train.draft")
        elif case == "retry":
            c.eval("finish(true)")
        elif case != "ordinary":
            c.eval("finish()")
            if case == "redraw":
                c.eval("draw()")
        assert c.eval("writes.length===0 && !!b.train.draft")
        count = c.eval("requests.length")
        self.measure("pressed")
        if case == "outside":
            self.touch("touchMove", {**point, "x": point["x"] - 7})
        self.touch("touchCancel" if case == "abort" else "touchEnd")
        self.measure("released")
        events = c.eval("events")
        print("touch", width, mobile, case, events, c.eval("[writes.length,requests.length,!!b.train.draft,b.train.changed]"))
        assert events[0][:2] == ["pointerdown", "touch"]
        if case == "abort":
            assert [e[0] for e in events] == ["pointerdown", "pointercancel"]
        else:
            assert [e[0] for e in events] == ["pointerdown", "pointerup", "click"]
            assert events[0][1:3] == events[-1][1:3]
        if case in ("ordinary", "same", "redraw"):
            assert c.eval("writes.length===1 && writes[0].cellId==='c1' && !b.train.draft")
            return
        if case == "cancel":
            assert c.eval("!b.train.draft && !writes.length")
            return
        assert c.eval("writes.length===0 && !!b.train.draft")
        assert c.eval("requests.length") == count
        if case in ("retry", "lateRetry"):
            assert c.eval("b.train.stale && !b.train.refreshing")
            self.touch("touchStart", self.point('[data-train-action="retry"]'))
            self.touch("touchEnd")
            assert c.eval("requests.length") == count + 1 and not c.eval("writes.length")
            return
        if case in ("changed", "keyboard", "late"):
            assert c.eval("b.train.changed && document.querySelector('.train-commit').innerText.includes('План изменился')")
        if case == "keyboard":
            c.eval("""document.querySelector('[data-train-action="save"]').focus()""")
            c.call("Input.dispatchKeyEvent", dict(type="keyDown", key="Enter", code="Enter", windowsVirtualKeyCode=13, text="\r"))
            c.call("Input.dispatchKeyEvent", dict(type="keyUp", key="Enter", code="Enter", windowsVirtualKeyCode=13))
            assert c.eval("events.at(-1)[0]==='click' && events.at(-1)[1]===''")
        else:
            self.touch("touchStart", self.point(self.save))
            assert not c.eval("writes.length")
            self.touch("touchEnd")
        self.measure("confirmed")
        stored = c.eval("writes.map(w=>[w.cellId,w.config.card,!!w.config.revised])")
        print("confirm", width, mobile, case, stored)
        assert stored == [
            ["c2" if case == "otherCell" else "c1", 1, case in ("changed", "keyboard", "late")]]


class Runner:
    def run(self, review=False, touch=False, health=False, drop=False, transfer=False, targets=False, commit=False, limits=False, bars=False, unmeasured=False):
        binary = Chrome.find()
        if not binary:
            print("SKIPPED: Chrome not found")
            return
        links = [line.replace('href="/css/', 'href="/static/css/') for line in
                 (ROOT / "static/index.html").read_text().splitlines() if 'href="/css/' in line]
        http.server.ThreadingHTTPServer.request_queue_size = 512
        with tempfile.TemporaryDirectory() as directory, http.server.ThreadingHTTPServer(("127.0.0.1", 0), BoardPage) as server:
            server.harness = Path(directory, "page.html")
            viewport = '<meta name="viewport" content="width=device-width, initial-scale=1">' if touch or commit or limits or bars or unmeasured else ""
            overlay = ""
            if transfer:
                index = (ROOT / "static/index.html").read_text()
                start = index.index('<div id="confirmOverlay"')
                overlay = index[start:index.index('<aside class="edge-drawer', start)]
            server.harness.write_text('<!doctype html><html>' + viewport + "".join(links) + PAGE + overlay)
            threading.Thread(target=server.serve_forever, daemon=True).start()
            chrome = Chrome(binary)
            try:
                if commit:
                    RackCommit.run_cases(lambda: RackTest(chrome), BoardPage.machine_url(server), only=os.getenv("RACK_CASES", "").split())
                    return
                if limits or bars or unmeasured:
                    (RackLimits if limits else RackBars if bars else RackUnmeasured).run_cases(lambda: RackTest(chrome), BoardPage.machine_url(server))
                    return
                if targets:
                    RackTargets(RackTest(chrome)).run_cases(BoardPage.machine_url(server))
                    return
                if transfer:
                    RackTransfer(RackTest(chrome)).run(BoardPage.machine_url(server))
                    RackJoint(RackTest(chrome)).run(BoardPage.machine_url(server))
                    RackConfirm(RackTest(chrome)).run(BoardPage.machine_url(server))
                    RackIdentity(RackTest(chrome)).run(BoardPage.machine_url(server))
                    return
                if drop:
                    for width, height in ((1432, 952), (1432, 480), (390, 640)):
                        chrome.open(BoardPage.machine_url(server))
                        rack = RackTest(chrome)
                        rack.prepare(width)
                        RackDrop(rack).run(width, height)
                        chrome.call("Page.close")
                    return
                if review or touch or health:
                    failures = []
                    cases = RackTouch.cases if touch else (
                        "stale", "hold", "holdEscape", "holdFailure", "holdLate", "cancel", "apply",
                        "replace", "changed", "outside", "covered", "chart", "disk", "copies", "controls", "picker", "forecast", "visualName", "visualFill")
                    for case in (("health",) if health else cases):
                        widths = (1409, 390, 320) if case.startswith("visual") else (1440, 390)
                        if case == "picker": widths = (1432, 390)
                        if case.startswith("alias") or case == "health":
                            widths = (1440, 1024, 390)
                        devices = [(w, False) for w in widths] + ([(390, True)] if touch else [])
                        for width, mobile in devices:
                            chrome.open(BoardPage.machine_url(server))
                            try:
                                if touch:
                                    RackTouch(chrome).run(width, mobile, case)
                                else:
                                    RackReview(chrome).run(width, case)
                                print("OK", case, width, "mobile" if mobile else "desktop")
                            except Exception as error:
                                traceback.print_exc()
                                failures.append((case, width, mobile, str(error)))
                            finally:
                                chrome.call("Page.close")
                    assert not failures, failures
                    return
                for machine, url in ((True, BoardPage.machine_url(server)), (False, f"http://127.0.0.1:{server.server_port}/")):
                    chrome.open(url)
                    RackTest(chrome).memory_total(machine)
                    chrome.call("Page.close")
                for width in (1440, 1409, 1024, 390):
                    chrome.open(BoardPage.machine_url(server))
                    RackTest(chrome).run(width)
            finally:
                chrome.close()
                server.shutdown()


if __name__ == "__main__":
    Runner().run(limits=True)
    Runner().run(bars=True)
    Runner().run(unmeasured=True)
    Runner().run(commit=True)
    Runner().run(drop=True)
    Runner().run(targets=True)
    Runner().run(transfer=True)
    Runner().run(health=True)
    Runner().run(touch=True)
    Runner().run(review=True)
    Runner().run()
