#!/usr/bin/env python3
"""#733. Search and select builds on a local machine page with controlled builder facts."""
import base64
import http.server
import os
import tempfile
import threading
from itertools import groupby
from pathlib import Path

from test_js_machine_rack import BoardPage, Chrome, PAGE, ROOT, RackTest

FIXTURE = r"""
const {UI_MENUS}=await import("/static/js/ui-menus.js");
UI_MENUS.bind();
const {CELL_DETAILS}=await import("/static/js/cell-details-control.js");
CELL_DETAILS.bind(document);
CELL_SETTINGS.bind(document);
CELL_SETTINGS.lines.ask=async config=>({ok:true,tokens:["run",config.MODEL_FILE],sources:["service","service"],aliases:[null,null],command:"run "+config.MODEL_FILE});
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
groups[0].cells.forEach(cell=>cell.run={state:"running",card:0});
ui.latestOnDemand={answer:{groups}};
const calls=[];
DRAWER_GROUPS.bind(document,{admin:()=>true,node:()=>node,write:async(...args)=>{calls.push(args);await window.gate;if(window.refuse)throw window.refuse;return {}},
 refresh:async()=>patch(),redraw:()=>draw(),facts:id=>MACHINE_PICK.cells.get(id)});
setState({models:[],artifacts:[],runners:[{id:"llama-server",icon:"🦙",formats:["gguf"]},
  {id:"speech",icon:"〽"},{id:"transcribe",icon:"🎧"},{id:"basalt",icon:"⛰"}]});
const panel=()=>document.querySelector(".machine-builds"), field=()=>panel().querySelector("input[type=search]");
const list=()=>panel().querySelector("[data-machine-legend]");
const row=id=>list().querySelector('[data-machine-pick="'+id+'"]');
const ids=()=>[...list().querySelectorAll("[data-machine-pick]")].filter(e=>e.getClientRects().length).map(e=>e.dataset.machinePick);
const type=q=>{field().value=q;field().dispatchEvent(new Event("input",{bubbles:true}))};
const next=()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))));
Object.assign(window,{panel,field,list,ids,row,type,next,calls,pick:MACHINE_PICK,groups,view:DRAWER_GROUPS});
"""


class PanelTest(RackTest):
    def run(self):
        self.prepare(1432)
        self.output = os.getenv("BUILDS_SHOTS")
        c = self.c
        c.click("#machine-edge-builds .edge-label")
        self.settle()
        all_ids = ["speech", "voice", "ca1be0001", "c16061d59", "cb168c6cc", "sample"]
        assert c.eval("ids()") == all_ids, c.eval("ids()")
        controls = c.eval("""[!!field(),panel().querySelectorAll("[data-build-fold]").length,
          panel().querySelectorAll("[data-build-density],.build-controls,.build-short,.build-line .ui-menu").length,
          panel().hasAttribute("data-density"),panel().querySelectorAll(".build-line button").length]""")
        print("Chrome 6 assemblies, search, folds, obsolete controls, density, row buttons", controls)
        assert controls == [True, 2, 0, False, 6], controls
        # #737 review I-2: with the words of a state gone, the dot is what tells a failure from a stop. Computed colours, as the page paints them.
        dots = c.eval("""(()=>{const line=panel().querySelector('.build-line'),was=line.dataset.buildPhase,out={};
          for(const phase of ['failed','error','broken','stopped','unknown','starting','downloading','loading','warming','resolving','stopping','leaving','running']){
            line.dataset.buildPhase=phase;
            const dot=line.querySelector('.build-icon i'),look=getComputedStyle(dot);
            out[phase]=[look.backgroundColor,look.borderStyle,dot.offsetWidth,dot.offsetHeight]}
          line.dataset.buildPhase=was;return out})()""")
        print("Chrome dots by phase", dots)
        # #737 remark 9: with no words at all a state nobody knows may not look as «Stopped». Its ring is dotted, of the size of the others.
        assert dots["unknown"][1] == "dotted" != dots["stopped"][1] and dots["unknown"][2:] == dots["stopped"][2:] == [10, 10], dots
        assert dots["failed"] == dots["error"] == dots["broken"] != dots["stopped"], dots
        assert all(dots[k] == dots["starting"] != dots["stopped"] for k in ("downloading", "loading", "warming", "resolving", "stopping", "leaving")), dots
        assert len({str(dots[k]) for k in ("failed", "stopped", "unknown", "starting", "running")}) == 5, dots
        for cell in ("speech","voice","c16061d59"):
            assert c.eval(f"""(el=>{{
              const detail=el.querySelector('.build-data'), figure=detail.querySelector('.ui-legend-figure');
              const status=el.dataset.machinePick==="c16061d59"?"Работает":"Работает, готовность не подтверждена · GPU 0";
              return el.querySelector('.build-icon i').offsetWidth && figure.innerText.includes('ГиБ') &&
                detail.innerText===figure.innerText && el.title.includes(status) && el.ariaLabel.includes(status);
            }})(row('{cell}'))"""),cell
        assert c.eval("row('c16061d59').innerText.includes('jesdga · GPU 1') && !row('ca1be0001').innerText.includes('Остановлена')")  # #737: a build in a group says no state
        assert c.eval("panel().innerText.includes('demo-node') && panel().innerText.includes('3/6')")
        c.click('.machine-builds [data-machine-pick="c16061d59"]')
        c.eval("patch();next()")
        assert c.eval("pick.cellId") == "c16061d59"
        self.views()
        self.updates()
        self.menu()
        self.screens()
        # The ⋯'s «Launch command and details» shows the Settings node with the command unfolded (#752); the command is the controller's, so it comes a moment later.
        command = """[...document.querySelectorAll('.setting-command.is-open[data-t="cell-settings-line"]')].map(e=>[e.dataset.tId,e.querySelector("code")?.textContent||""])"""
        c.eval("""document.querySelector("[data-cell-details-command]").click();next()""")
        saved = c.eval(f"""(async()=>{{for(let i=0;i<250&&!{command}.some(([,said])=>said);i++)await new Promise(done=>setTimeout(done,20));return {command}}})()""")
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
        # #737: another assembly holds the card of g1. Nobody refused its switch, so neither its foot nor its head says a word of it.
        assert c.eval("""[panel().querySelector('[data-t="on-demand-list-end"][data-t-id="g1"]').innerText,
          panel().querySelectorAll('[data-t="on-demand-list-switch-refused"]').length]""") == ["", 0]
        for action in ("patch()", "draw()"):
            c.eval(action)
            state = c.eval("[document.activeElement===field(),field().value,field().selectionStart,field().selectionEnd,pick.cellId,ids()]")
            assert c.eval(command) == saved
            assert state == [True,"QweN",1,3,"c16061d59",all_ids[3:]], (action,state)
        c.click(".machine-builds [data-drawer-close]")
        c.click("#machine-edge-builds .edge-label")
        assert c.eval("[field().value,ids(),pick.cellId]") == ["QweN",all_ids[3:],"c16061d59"]
        c.eval("type('');node.servers[4].facts.repo='Other/Variant';draw()")
        assert c.eval("type('other');ids()") == ["cb168c6cc"]
        self.long_labels()
        self.phase_changes()
        self.refusal()
        self.refusal_fits()
        self.enter_saves()
        self.many()
        print("Chrome builds panel OK")

    def enter_saves(self):
        """Enter in a group's figure field. A taken Save leaves the keyboard on the group's «…», not on the drawer's tab label; a refused one
        keeps the keyboard in the panel with what was typed."""
        c = self.c
        toggle = '[data-t="on-demand-list-menu"][data-t-id="g0"] [data-ui-menu-toggle]'
        c.eval("document.activeElement.blur();type('');view.figures('g0',true);next()")
        self.settle()
        typed = """(()=>{const field=panel().querySelector('[data-od-list-figure="g0"][name="sliceMinutes"]');
          field.focus();field.value='7';field.dispatchEvent(new Event("input",{bubbles:true}))})()"""
        asked = c.eval("calls.length")
        c.eval(typed)
        # Enter sends the form by its carriage return, as a real keyboard's does.
        c.key("Enter", 13, text="\r")
        c.eval("next()")
        self.settle()
        held = c.eval(f"""[document.activeElement.matches('{toggle}'),document.activeElement===document.querySelector('#machine-edge-builds .edge-label'),
          !!panel().querySelector('[data-t="on-demand-list-panel"]'),calls.length-{asked}]""")
        print("Chrome Enter save", held)
        assert held == [True, False, False, 1], held
        # A refusal keeps the keyboard in the panel: the hand that typed keeps its figures.
        c.eval("window.refuse=new Error('сеть недоступна');view.figures('g0',true);next()")
        self.settle()
        c.eval(typed)
        c.key("Enter", 13, text="\r")
        c.eval("next()")
        self.settle()
        kept = c.eval(f"""[document.activeElement.dataset.odListFigure,document.activeElement.value,
          panel().querySelector('[data-od-list-figure="g0"][name="sliceMinutes"]').value,
          document.activeElement.matches('{toggle}'),calls.length-{asked}]""")
        print("Chrome Enter refused", kept)
        assert kept == ["g0", "7", "7", False, 2], kept
        c.eval("window.refuse=null;view.listWords.clear();view.figures('g0',false);next()")
        self.settle()

    def long_labels(self):
        c=self.c
        c.call("Emulation.setDeviceMetricsOverride",dict(width=360,height=640,deviceScaleFactor=1,mobile=False))
        c.eval("""type('');window.savedFacts=node.servers[0].facts;
          node.servers[0].facts={...savedFacts,model:"SuperLongModel-".repeat(9),quant:"IQ_123456789_XXS",
            fullName:"Lab/SuperLongModel-".repeat(9)};draw();list().scrollTop=0""")
        self.settle()
        assert c.eval("""(()=>{
          const el=row('speech'),n=el.querySelector('.build-name'),q=el.querySelector('.build-quant'),d=el.querySelector('.build-data');
          return n.clientWidth>0 && n.scrollWidth>n.clientWidth && n.getBoundingClientRect().right<=q.getBoundingClientRect().left
            && q.getBoundingClientRect().right<=d.getBoundingClientRect().left && list().scrollWidth<=list().clientWidth
            && el.ariaLabel.includes('SuperLongModel-') && el.ariaLabel.includes('IQ_123456789_XXS')
        })()""")
        if self.output:
            self.shot(self.output,"long")
        c.call("Emulation.setDeviceMetricsOverride",dict(width=1432,height=952,deviceScaleFactor=1,mobile=False))
        c.eval("node.servers[0].facts=savedFacts;draw()")
        self.settle()

    def phase_changes(self):
        c = self.c
        c.eval("type('');selectCell('c16061d59');next()")
        for lang in ("en","de","zh","es","ar","ru"):
            c.eval(f"setLang('{lang}').then(()=>{{draw();return next()}})")
            assert c.eval("""(()=>{
              const phase=document.querySelector('.launch-path-phase.is-running');
              return !!phase.querySelector('.launch-path-lamp.is-on') && !!phase.querySelector('b').innerText &&
                !phase.querySelector('.launch-path-says') && phase.offsetHeight===phase.querySelector('b').offsetHeight &&
                !!document.querySelector('.launch-path-foot [data-t="cell-details-more"][data-t-id="c16061d59"]') && !!document.querySelector('.launch-path-switch.is-power');
            })()"""),lang
        for state in ("running", "stopped", "loading", "running"):
            c.eval(f'node.servers[3].phase=node.servers[3].status="{state}";patch();next()')
            phase, lamp, word, message, spare = c.eval("""(()=>{
              const el=document.querySelector(".launch-path-phase"), label=el.querySelector("b");
              return [el.dataset.tState, !!el.querySelector(".launch-path-lamp.is-on"), label.innerText,
                      el.querySelector(".launch-path-says")?.innerText, el.offsetHeight-label.offsetHeight];
            })()""")
            print("phase", phase, lamp, word, message, spare)
            if state == "running":
                assert (phase,lamp,word,message,spare) == ("running",True,"Работает",None,0)
            else:
                assert phase == ("starting" if state=="loading" else state) and message

    #: The heading of group g1 as a person sees it: the boxes of its parts and of every row, what the «!» and the switch say, who has the keyboard.
    HEAD = r"""(()=>{
      const top=panel().querySelector('[data-t="on-demand-list-group"][data-t-id="g1"]'), q=s=>top.querySelector(s);
      const at=el=>{if(!el)return null;const r=el.getBoundingClientRect();return [r.left,r.top,r.right,r.bottom].map(v=>Math.round(v*10)/10)};
      const toggle=q('.ui-switch'), mark=q('.on-demand-list-refusal'), hint=getComputedStyle(toggle,'::before');
      return {line:at(q('.on-demand-list-line')),name:at(q('.on-demand-list-cap')),word:at(q('.on-demand-list-switch > span')),toggle:at(toggle),menu:at(q('.ui-menu > button')),
        mark:at(mark),says:mark&&[mark.innerText,mark.title,mark.ariaLabel],on:toggle.ariaChecked,title:toggle.title,hint:hint.content==="none"?null:hint.content,
        rows:[...list().children].filter(el=>!el.hidden).map(at),foot:panel().querySelector('[data-t="on-demand-list-end"][data-t-id="g1"]').innerText,scroll:list().scrollTop,
        held:document.activeElement?.dataset?.t||document.activeElement?.tagName,voice:panel().querySelector('[data-t="on-demand-list-voice"]').textContent}})()"""
    TOGGLE = '[data-t="on-demand-list-switch"][data-t-id="g1"]'
    HELD = "Группа g1 не может занять карту. Карту держит сборка вне группы (GPU 1: Qwen3.8 · Q4_K_XL)."
    SHARED = "Карта GPU 1 общая. При включении группа займёт её."
    REFUSE = """window.refuse=Object.assign(new Error("raw"),{data:{key:"onDemandCardsHeld",params:{group:"g1",held:"GPU 1: Qwen3.8 · Q4_K_XL"}}})"""

    #: The hint of the switch of g1 as it is seen, null for none: how far under the heading's line it begins, how much of it is in sight, how tall it is.
    HINT = r"""(()=>{
      const toggle=panel().querySelector('[data-t="on-demand-list-switch"][data-t-id="g1"]'), look=getComputedStyle(toggle,'::before');
      if(look.content==='none')return null;
      const hit=document.createElement('style');hit.textContent='.ui-switch::before{pointer-events:auto!important}';document.head.append(hit);
      const line=toggle.closest('.on-demand-list-line').getBoundingClientRect(), seen=[];
      for(let y=Math.ceil(line.bottom);y<innerHeight;y++)if(document.elementFromPoint(line.left+line.width/2,y)===toggle)seen.push(y);
      hit.remove();
      const tall=['height','paddingTop','paddingBottom','borderTopWidth','borderBottomWidth'].reduce((sum,side)=>sum+parseFloat(look[side]),0);
      return [Math.round(seen[0]-line.bottom),seen.length,Math.round(tall)]})()"""

    @staticmethod
    def stood(head):
        return {key: head[key] for key in ("line", "name", "word", "toggle", "menu", "rows", "scroll", "on", "foot")}

    def refusal(self):
        """#737 remark 9: a refused switch wears an «!» and no words. Nothing moves; the reason is for the pointer, the keyboard and a screen reader."""
        c = self.c
        c.eval("setLang('ru').then(()=>{document.documentElement.dir='ltr';document.activeElement.blur();type('');list().scrollTop=0;draw();return next()})")
        c.eval(self.REFUSE)
        self.settle()
        before = c.eval(self.HEAD)
        assert before["mark"] is None and before["title"] == self.SHARED and before["hint"] is None and not before["voice"], before
        # The mouse: the switch goes back, the mark comes, no word of the reason is on the screen, the keyboard stands on the switch.
        c.click(self.TOGGLE)
        c.eval("next()")
        self.settle()
        after = c.eval(self.HEAD)
        print("Chrome refused switch", after["mark"], after["says"], after["toggle"], after["held"])
        assert self.stood(after) == self.stood(before), (before, after)
        assert after["says"] == ["!", self.HELD, self.HELD] and after["title"] == self.HELD + "\n" + self.SHARED, after
        assert after["name"][2] <= after["mark"][0] and after["mark"][2] <= after["word"][0], after
        assert after["line"][1] <= after["mark"][1] and after["mark"][3] <= after["line"][3], after
        assert after["held"] == "on-demand-list-switch" and after["hint"] is None, after
        assert "не может занять карту" not in c.eval("list().innerText"), "the reason is no text of the list"
        # A screen reader: the mark and the switch have the reason, and the one region that speaks says it once — a drawing of the page leaves it empty.
        tree = c.call("Accessibility.getFullAXTree")["nodes"]
        said = {role: [((n.get("name") or {}).get("value"), (n.get("description") or {}).get("value")) for n in tree if (n.get("role") or {}).get("value") == role and not n["ignored"]]
                for role in ("image", "switch", "alert")}
        assert any(name == self.HELD for name, _ in said["image"]) and any((why or "").startswith(self.HELD) for _, why in said["switch"]), said
        assert after["voice"] == self.HELD and len(said["alert"]) == 1, (after["voice"], said["alert"])
        if self.output:
            self.shot(self.output, "refused")
        c.eval("patch();draw();next()")
        self.settle()
        again = c.eval(self.HEAD)
        assert again["mark"] == after["mark"] and again["voice"] == "", again
        # The keyboard: a second refusal says its own reason, and the hint a pointer reads stands under the heading while the keyboard is on the switch.
        c.eval("window.refuse=new Error('<сеть> недоступна')")
        c.key(" ", 32)
        c.eval("next()")
        self.settle()
        keyed = c.eval(self.HEAD)
        assert self.stood(keyed) == self.stood(before) and keyed["says"][1:] == ["<сеть> недоступна"] * 2, keyed
        assert keyed["held"] == "on-demand-list-switch" and "<сеть> недоступна" in (keyed["hint"] or ""), keyed
        if self.output:
            self.shot(self.output, "refused-keyboard")
        c.key("Tab", 9)
        assert c.eval(self.HEAD)["hint"] is None
        # A heading at the lower edge of a low list: the keyboard brings the whole hint into sight, and the mouse moves nothing.
        c.call("Emulation.setDeviceMetricsOverride", dict(width=1440, height=300, deviceScaleFactor=1, mobile=False))
        self.settle()
        edge = f"""(()=>{{const top=panel().querySelector('{self.TOGGLE}').closest('.on-demand-list-top'),l=list();
          document.activeElement.blur();l.scrollTop=0;l.scrollTop=top.getBoundingClientRect().bottom-l.getBoundingClientRect().bottom;return next().then(()=>l.scrollTop)}})()"""
        stands = c.eval(edge)
        c.click(self.TOGGLE)
        c.eval("next()")
        self.settle()
        moused = [c.eval(self.HINT), c.eval("list().scrollTop")]
        keyed = []
        for start, press in (('[data-build-fold="g1"]', ("Tab", 9)), (self.TOGGLE, (" ", 32))):
            c.eval(edge)
            c.eval(f"panel().querySelector('{start}').focus({{preventScroll:true}})")
            c.key(*press)
            c.eval("next()")
            self.settle()
            keyed.append(c.eval(self.HINT))
        print("Chrome hint at the lower edge", stands, moused, keyed)
        assert moused == [None, stands] and all(hint and hint[0] <= 1 and hint[1] >= hint[2] - 1 for hint in keyed), (stands, moused, keyed)
        c.call("Emulation.setDeviceMetricsOverride", dict(width=1432, height=952, deviceScaleFactor=1, mobile=False))
        # The figures of the group open under its heading: the hint stays by the switch, over them.
        c.eval("view.figures('g1',true);next()")
        self.settle()
        c.eval(f"panel().querySelector('[data-build-fold=\"g1\"]').focus()")
        c.key("Tab", 9)
        c.eval("next()")
        self.settle()
        over = c.eval(self.HINT)
        assert over and over[0] <= 1 and over[1] >= over[2] - 1, over
        c.eval("view.figures('g1',false);next()")
        # The answer comes while the menu of the group stands open and its figures are typed: both stay, and so does the keyboard.
        menu = '[data-t="on-demand-list-menu"][data-t-id="g1"]'
        c.eval("view.figures('g1',true);next()")
        c.eval("window.gate=new Promise(done=>window.release=done);void 0")
        c.click(self.TOGGLE)
        c.eval("""(()=>{const field=panel().querySelector('[data-od-list-figure="g1"]');field.focus();field.value='7';field.dispatchEvent(new Event("input",{bubbles:true}))})()""")
        waits = c.eval("[!!panel().querySelector('.on-demand-list-refusal'),panel().querySelector('" + self.TOGGLE + "').disabled]")
        c.eval("window.gate=null;release();next()")
        kept = c.eval("[document.activeElement.dataset.odListFigure,document.activeElement.value,!!panel().querySelector('.on-demand-list-refusal')]")
        assert waits == [False, True] and kept == ["g1", "7", True], (waits, kept)
        c.eval("view.figures('g1',false);next()")
        c.eval("window.gate=new Promise(done=>window.release=done);void 0")
        c.click(self.TOGGLE)
        c.click(menu + " [data-ui-menu-toggle]")
        c.eval("window.gate=null;release();next()")
        assert c.eval(f"[document.querySelector('{menu} .ui-menu-list').hidden,!!panel().querySelector('.on-demand-list-refusal')]") == [False, True]
        c.key("Escape", 27)
        # Another person switches the group on: the mark goes with the next reading, no page loaded, and stays away when the group is off again.
        for on in (True, False):
            c.eval(f"groups[1].on={str(on).lower()};patch();next()")
            self.settle()
            other = c.eval(self.HEAD)
            assert other["mark"] is None and other["line"] == before["line"] and other["on"] == str(on).lower() and not other["voice"], other
        self.refusal_edges()
        # The next press takes the mark away before its answer, and an accepted one leaves none.
        c.eval("view.switchGroup('g1').then(next)")
        assert c.eval(self.HEAD)["mark"]
        c.eval("window.refuse=null;view.switchGroup('g1').then(next)")
        assert c.eval(self.HEAD)["mark"] is None

    def refusal_edges(self):
        """#772: a finger on the mark and Tab to the switch reveal the reason, even in a short list."""
        c = self.c
        c.call("Emulation.setDeviceMetricsOverride", dict(width=1440, height=300, deviceScaleFactor=1, mobile=False))
        c.eval("setLang('de').then(()=>{window.refuse=new Error('Belegt: '+'Example Graphics Workstation Edition '.repeat(6));return view.switchGroup('g1').then(next)})")
        mark = '.on-demand-list-refusal'
        c.eval(f"panel().querySelector('{mark}').scrollIntoView({{block:'center'}})")
        self.settle()
        x, y, right, bottom = c.eval(self.HEAD)["mark"]
        c.call("Emulation.setTouchEmulationEnabled", {"enabled": True})
        c.call("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": (x+right)/2, "y": (y+bottom)/2}]})
        c.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
        c.eval("next()")
        self.settle()
        assert c.eval("getComputedStyle(panel().querySelector('.on-demand-list-refusal'),'::before').content.includes('Belegt')")
        c.call("Emulation.setTouchEmulationEnabled", {"enabled": False})
        c.eval("panel().querySelector('[data-build-fold=g1]').focus()")
        c.key("Tab", 9)
        self.settle()
        assert c.eval(self.HINT_VISIBLE), "the switch hint is clipped at the bottom of the list"
        c.call("Emulation.setDeviceMetricsOverride", dict(width=1432, height=952, deviceScaleFactor=1, mobile=False))
        c.eval("setLang('ru').then(draw)")

    HINT_VISIBLE = r"""(()=>{
      const toggle=panel().querySelector('[data-t="on-demand-list-switch"][data-t-id="g1"]');
      const hit=document.createElement('style');hit.textContent='.ui-switch::before{pointer-events:auto!important}';document.head.append(hit);
      const line=toggle.closest('.on-demand-list-line').getBoundingClientRect(), look=getComputedStyle(toggle,'::before');
      const height=['height','paddingTop','paddingBottom','borderTopWidth','borderBottomWidth'].reduce((s,k)=>s+parseFloat(look[k]),0);
      let seen=0;
      for(let y=0;y<innerHeight;y++)if(document.elementFromPoint(line.left+line.width/2,y)===toggle)seen++;
      hit.remove();return look.content.includes('Belegt') && seen>=height-1;
    })()"""

    def refusal_fits(self):
        """#737 remark 9: in a narrow or a low drawer, with a long name of the card, in any language and either direction the mark pushes nothing."""
        c = self.c
        c.eval(self.REFUSE)
        c.eval("window.shortName=node.gpus[1].name;document.activeElement.blur()")
        for width, height in ((1432, 900), (1120, 713), (390, 740), (1440, 300)):
            c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=height, deviceScaleFactor=1, mobile=False))
            for lang, way in (("ru", "ltr"), ("ar", "ltr"), ("ar", "rtl"), ("de", "ltr")):
                for name in ("shortName", "'RTX PRO 6000 Blackwell Max-Q Workstation Edition'"):
                    c.eval(f"node.gpus[1].name={name};setLang('{lang}').then(()=>{{document.documentElement.dir='{way}';view.listWords.clear();draw();list().scrollTop=0;return next()}})")
                    self.settle()
                    before = c.eval(self.HEAD)
                    c.eval("view.switchGroup('g1').then(next)")
                    c.eval("list().scrollTop=0")
                    self.settle()
                    after = c.eval(self.HEAD)
                    where = (width, height, lang, way, name)
                    assert self.stood(after) == self.stood(before), (where, before, after)
                    order = [after[part] for part in ("name", "mark", "word", "toggle", "menu")]
                    order = order if way == "ltr" else [[-box[2], box[1], -box[0], box[3]] for box in order]
                    if width <= 445:
                        # On phones the card and menu share the first line. The switch and its refusal are below both.
                        card, *order, menu = order
                        assert card[2] <= menu[0] + .1 and abs(sum(card[1::2]) - sum(menu[1::2])) <= 2, (where, card, menu)
                        assert max(card[3], menu[3]) <= min(box[1] for box in order) + .1, (where, card, menu, order)
                    assert all(a[2] <= b[0] + .1 for a, b in zip(order, order[1:])), (where, "one after another, none over another", order)
                    middle = [(box[1] + box[3]) / 2 for box in (order if width <= 445 else order[1:])]
                    assert max(middle) - min(middle) <= 1, (where, "on one line", order)
        c.call("Emulation.setDeviceMetricsOverride", dict(width=1432, height=952, deviceScaleFactor=1, mobile=False))
        c.eval("node.gpus[1].name=shortName;window.refuse=null;view.listWords.clear();setLang('ru').then(()=>{document.documentElement.dir='ltr';draw();return next()})")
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
                    c.eval("list().scrollTop=0")
                    self.settle()
                    name = f"{width}x{height}-{theme}-{lang}"
                    if directory:
                        self.shot(directory,name)
                        self.screenshot(name+"-page")
                    data = c.eval("""(()=>{
                      const bounds=panel().getBoundingClientRect();
                      const overflow=[panel(),list(),...panel().querySelectorAll('.build-line,.build-first,.build-fold,.machine-panel-head')]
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
        c.call("Emulation.setDeviceMetricsOverride",dict(width=1432,height=952,deviceScaleFactor=1,mobile=False))
        c.eval("setLang('ru').then(()=>{document.documentElement.dir='ltr';draw()})")
        c.eval("list().scrollTop=0")
        self.settle()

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
        for button in (".machine-builds [data-drawer-close]","#machine-edge-builds .edge-label"):
            c.click(button)
            self.settle()
        assert c.eval(f"""!document.querySelector('{menu} .ui-menu-list').hidden"""), "menu lost after reopening"
        c.key("Escape",27)
        assert c.eval(f"""document.activeElement===document.querySelector('{menu} [data-ui-menu-toggle]') &&
          document.querySelector('{menu} .ui-menu-list').hidden""")
        c.key(" ",32)
        c.click(menu+' [data-od-list-press="figures"]')
        c.eval("""const edit=document.querySelector("[data-od-list-figure]");edit.focus();edit.value='7';
          edit.dispatchEvent(new Event("input",{bubbles:true}));patch();draw()""")
        assert c.eval("[document.activeElement.value,document.activeElement.dataset.odListFigure]")==["7","g0"]
        c.eval("""document.querySelector('[data-od-list-press="cancel"]').click();list().scrollTop=0""")
        c.eval("""row("speech").focus();draw()""")
        assert c.eval("document.activeElement===row('speech')")
        assert c.eval("calls.length===0 && writes.length===0")

    def menu(self):
        """#737 remark 10: the group's menu is two lines and the line between them. Opened at the lower edge of a low list it comes into sight whole, and a
        drawing of the page leaves the keyboard on the line it stands on."""
        c = self.c
        menu = '[data-t="on-demand-list-menu"][data-t-id="g1"]'
        seen = f"""(()=>{{const box=list().getBoundingClientRect();
          return [...panel().querySelectorAll('{menu} .ui-menu-list > *')].map(el=>{{
            const r=el.getBoundingClientRect(),hit=document.elementFromPoint(r.x+r.width/2,r.y+r.height/2);
            return [el.innerText,r.height>0&&r.top>=box.top-1&&r.bottom<=box.bottom+1&&el.contains(hit)]}})}})()"""
        whole = [["Отрезок и ожидание…", True], ["", True], ["Удалить группу…", True]]
        c.call("Emulation.setDeviceMetricsOverride", dict(width=1440, height=300, deviceScaleFactor=1, mobile=False))
        self.settle()
        edge = f"""(()=>{{const top=panel().querySelector('{menu}').closest('.on-demand-list-top'),l=list();document.activeElement.blur();
          l.scrollTop=0;l.scrollTop=top.getBoundingClientRect().bottom-l.getBoundingClientRect().bottom;return next()}})()"""
        for how in ("mouse", "keyboard"):
            c.eval(edge)
            if how == "mouse":
                c.click(menu + " [data-ui-menu-toggle]")
            else:
                c.eval(f"panel().querySelector('{menu} [data-ui-menu-toggle]').focus({{preventScroll:true}})")
                c.key(" ", 32)
            c.eval("next()")
            lines = c.eval(seen)
            print("Chrome group menu at the lower edge", how, lines)
            assert lines == whole, (how, lines)
            for press in ("figures", "delete"):
                c.key("Tab", 9)
                c.eval("patch();draw();next()")
                held = c.eval("[document.activeElement.dataset.odListPress,document.activeElement.dataset.odListGroup,document.activeElement.checkVisibility()]")
                assert held == [press, "g1", True], (how, press, held)
            c.key("Escape", 27)
            assert c.eval(f"document.activeElement===panel().querySelector('{menu} [data-ui-menu-toggle]') && panel().querySelector('{menu} .ui-menu-list').hidden")
        self.double_press(menu, edge)
        c.call("Emulation.setDeviceMetricsOverride", dict(width=1432, height=952, deviceScaleFactor=1, mobile=False))
        c.eval("list().scrollTop=0")
        self.settle()
        assert c.eval("calls.length===0 && writes.length===0")

    def double_press(self, menu, edge):
        """The list brings the menu under the pointer that opened it. Where the second click of a double press falls is told by how far over the list's edge
        the group's head stands: on the line between two items of the menu, on an item, on the button again. It presses nothing: the menu opens and shuts, as
        where the list stands still. That line is one pixel high, so the head is moved by one pixel at a time, from where its button is only half in sight."""
        c = self.c
        c.eval("""window.fell=[];window.asked=0;window.ask=view.ask;view.ask=async()=>{asked++;return false};
          document.addEventListener("click",e=>{const at=e.target.closest("[data-od-list-press],[data-ui-menu-toggle],.ui-menu-list");
            fell.push([e.detail,e.target.matches(".ui-menu-sep")?"between":at?.dataset.odListPress||(at?.matches("button")?"button":at?"list":"")])},{capture:true});1""")
        seconds = []
        for rise in range(-12, 140):
            c.eval(edge)
            c.eval(f"list().scrollTop+={rise};fell.length=0;next()")
            at = c.eval(f"(r=>[r.x+r.width/2,r.y+r.height/2])(panel().querySelector('{menu} [data-ui-menu-toggle]').getBoundingClientRect())")
            if not c.eval(f"!!document.elementFromPoint({at[0]},{at[1]})?.closest('[data-ui-menu-toggle]')"):
                break  # the head went over the upper edge of the low list: nobody can press its button there
            for count in (1, 2):
                for kind in ("mousePressed", "mouseReleased"):
                    c.call("Input.dispatchMouseEvent", dict(type=kind, x=at[0], y=at[1], button="left", clickCount=count))
            c.eval("next()")
            said = c.eval(f"[fell,asked,!!panel().querySelector('.on-demand-list-panel'),panel().querySelector('{menu} .ui-menu-list').hidden]")
            assert said[1:] == [0, False, True] and [one[0] for one in said[0]] == [1, 2] and said[0][0][1] == "button", (rise, said)
            seconds.append(said[0][1][1])
        c.eval("view.ask=ask;1")
        print("Chrome double press at the lower edge", [(word, len(list(those))) for word, those in groupby(seconds)])
        assert {"between", "figures", "button"} <= set(seconds), seconds

    def screens(self):
        c = self.c
        c.eval("Promise.all(document.getAnimations().filter(a=>a instanceof CSSTransition).map(a=>a.finished)).then(()=>true)")
        assert c.eval('row("c16061d59").ariaPressed') == "true"
        heights=c.eval("ids().map(id=>row(id).getBoundingClientRect().height)")
        print("Row heights",heights)
        assert max(heights[:2]) <= heights[2], heights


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
