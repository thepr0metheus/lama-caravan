#!/usr/bin/env python3
"""#733. Read drawer captions and search keys from real machine rows, with no browser or service."""
from test_js_builds_drawer import PREAMBLE, run

FACTS = PREAMBLE.replace('id:"box",servers,gpus:', 'id:"box",servers,role:"host",waiting:!!said?.waiting,gpus:').replace("const rows = map.rack", """
  for (const s of servers) Object.assign(cells.get(s.cellId), s.facts);
  const rows = map.rack""") + r"""
const facts = {model:"River-Two",repo:"Anna/River-Two-Full",quant:"Q4_K",fullName:"Anna/River-Two-Full · Q4_K"};
const copies = [cell("abc17","stopped",{facts}),cell("abc19","stopped",{facts:{...facts,quant:"IQ3",repo:"Max/River",fullName:"Max/River · IQ3"}})];
const builds = p => p.rows.filter(r=>r.pick);
// What a person sees of a row, what stands at its right, and what its hint and its accessible name say.
const seen = html => html.replace(/<[^>]*>/g,"|").split("|").map(x=>x.trim()).filter(Boolean).join(" ");
const right = row => seen(row.html.split('<span class="build-data">')[1].split("</button>")[0]);
const said = row => ["aria-label","title"].map(key => row.html.split("<button ").find(tag=>tag.includes("build-pick")).split(key+'="')[1].split('"')[0]);
"""
PINS = [
    ("running_labels", r"""const g=group("one",["a","b"]);
       g.cells.forEach((cell,i)=>cell.run={state:i?"ready":"running",card:0});
       const rows=builds(page(["a","b","c"].map(id=>cell(id,"running",{facts,gpuMem:{0:1024}})),read([g])));""",
     r"""rows.map(r=>{
       const pick=r.html.split("<button ").find(tag=>tag.includes("build-pick"));
       return [r.status,["aria-label","title"].every(key=>pick.includes(key+'="') &&
         pick.split(key+'="')[1].split('"')[0].includes(r.status)),r.html.includes("ui-legend-when"),
         r.html.includes("build-short"),r.html.includes("ui-menu"),r.html.includes("build-number")]})""",
     '[["Running, readiness unconfirmed · GPU 0",true,false,false,false,true],'
        '["Ready · GPU 0",true,false,false,false,true],["Running",true,false,false,false,true]]',
     "#738: keep process details on the pick, distinguish identical copies and omit the visible running caption and menu"),
    ("joint_counts", """const {MachineBuildsPanel}=await import("../static/js/machine-builds-panel.js");
      const show=(state, mixed=false)=>{
        const g=group("one",["a"]);
        g.cells[0].run={state,card:null};
        const a=cell("a","running");
        const servers=[a,a,cell("virtual","running",{virtual:true}),cell("slot","reserved")];
        if(mixed) servers.push(cell("outside","running"),cell("idle"));
        const p=page(servers,read([g]));
        const node={...p.groups.node,online:true};
        const band=new MachineBand(node,{groups:p.groups});
        return [MachineBuildsPanel.summary(node,band.counts()),band.title(),band.counts().failed.length];
      };""",
     """[show("unknown"),show("leaving"),show("unknown",true),show("ready"),show("running"),show("failed"),show("stopped")]""",
     '''[["box · Checking 1","Checking 1",0],["box · Checking 1","Checking 1",0],
       ["box · Running 1/3 · Checking 1","Assemblies running: 1 of 3 · Checking 1",0],
       ["box · Running 1/1","Assemblies running: 1 of 1",0],["box · Running 1/1","Assemblies running: 1 of 1",0],
       ["box · Running 0/1","Assemblies running: 0 of 1",1],["box · Running 0/1","Assemblies running: 0 of 1",0]]''',
     "both headers read unique builds, explicit run beats a late running report"),
    ("menu_in_sight", r"""const {MachineBuildsPanel}=await import("../static/js/machine-builds-panel.js");
      // The list ends at 300 px and stands scrolled by 40. A press of a group's «…» leaves its menu open down to `bottom`, or closes it.
      const pressed=(bottom,open=true)=>{
        const heard=[], menu={getBoundingClientRect:()=>({bottom})};
        const list={scrollTop:40,getBoundingClientRect:()=>({bottom:300}),querySelector:sel=>open&&sel===".ui-menu-list:not([hidden])"?menu:null};
        MachineBuildsPanel.bind({addEventListener:(name,fn,first)=>{if(name==="click"&&!first)heard.push(fn)}});
        const toggle={closest:sel=>sel==="[data-machine-legend]"?list:null};
        heard.forEach(fn=>fn({target:{closest:sel=>sel==="[data-ui-menu-toggle]"?toggle:null}}));
        return list.scrollTop;
      };""",
     "[pressed(396.4),pressed(300),pressed(210),pressed(396.4,false)]",
     "[137,40,40,40]",
     "#737: a menu opened under the list's lower edge comes up whole; one in sight, or closed by the press, moves nothing"),
    ("joint_holder", """const check=(id,queue)=>{
        const g=group("one",["a"]), other=group("other",[],[1]);
        g.cells[0].run={state:"unknown",card:null};
        g.cells[0].queue=queue;
        other.heldBy=[{cellId:id,name:"HolderName",cards:[1]}];
        const p=page([cell("a","running",{gpuMem:{0:512}})],read([g,other]));
        return [p.html.includes("HolderName"), builds(p)[0].member.state];
      };""",
     """[check("a"),check("other"),check("a",{waiting:2}),check("a",{running:1})]""",
     '''[[false,"stand"],[false,"stand"],[false,"waiting"],[false,"stand"]]''',
     "#737 remark 9: the drawer names no assembly that holds a group's card, whoever it is; a build of the group keeps what its own requests say"),
    ("server_run", r"""const observe=(state,card,error=null)=>{
        const g=group("target",["a"],[1]);
        Object.assign(g.cells[0],{mark:"open",run:{state,card,error,revision:"rev"}});
        const row=builds(page([cell("a","running")],{answer:{transferVersion:1,groups:[g]}}))[0];
        return [row.status,row.html.includes("&lt;failure&gt;")];
      };""",
     """[observe("unknown",null),observe("stopped",null),observe("starting",1),observe("running",0),
         observe("ready",1),observe("failed",null,"<failure>"),observe("leaving",0,"<failure>")]""",
     '''[["Unknown",false],["Stopped",false],["Starting · GPU 1",false],["Running, readiness unconfirmed · GPU 0",false],
        ["Ready · GPU 1",false],["Failed",true],["giving the card up · GPU 0",true]]''',
     "#734: the process comes from run, never from mark, the target GPU or an older running machine report"),
    ("member_quiet", r"""const visible=(state,error)=>{
        const g=group("target",["a"],[1]);
        Object.assign(g.cells[0],{mark:"open",run:{state,card:1,error,revision:"rev"}});
        return seen(builds(page([cell("a","running")],{answer:{transferVersion:1,groups:[g]}}))[0].html);
      };
      const idle=()=>{ // #737 remark 5: a stopped build of a group, no report of its process at all
        const g=group("target",["a"],[1]);
        return seen(builds(page([cell("a","stopped")],{answer:{transferVersion:1,groups:[g]}}))[0].html);
      };
      const outside=builds(page([cell("o","stopped")],read([])))[0];""",
     """[visible("starting",null),visible("failed","<failure>"),visible("ready",null),visible("stopped",null),idle(),
         seen(outside.html),said(outside).map(a=>a.includes("Stopped"))]""",
     '''["⟦grip⟧ ◌ Copy ≈1.0 GiB","⟦grip⟧ ◌ Copy ≈1.0 GiB","⟦grip⟧ ◌ Copy ≈1.0 GiB","⟦grip⟧ ◌ Copy ≈1.0 GiB","⟦grip⟧ ◌ Copy",
         "◌ Copy ≈1.0 GiB",[true,true]]''',
     "#737 remarks 3, 5 and 9: a build, in any state (also Stopped), of an on-demand group or of none, says no state at the right and nothing under its name; its hint and its accessible name do"),
    ("quiet_everywhere", r"""const states=["stopped","downloading","starting","resolving","warming","loading","stopping","running","error","broken","never-heard-of"];
      const copy={downloadedBytes:3*2**30,totalBytes:4*2**30};
      const check=(row)=>[row.phase,row.status,right(row)===row.figure,seen(row.html).includes(row.status.split(" ")[0]),said(row).every(a=>a.includes(row.status))];
      const outside=states.map(s=>check(builds(page([cell("a",s,s==="downloading"?copy:{})],read([])))[0]));
      const waiting=[[],[group("one",["a"])]].map(groups=>check(builds(page([cell("a","running")],{...read(groups),waiting:true}))[0]));""",
     """[...outside,...waiting]""",
     '''[["stopped","Stopped",true,false,true],["downloading","Downloading the model 75%",true,false,true],["starting","Starting",true,false,true],
         ["resolving","Starting",true,false,true],["warming","Loading the model",true,false,true],["loading","loading",true,false,true],
         ["stopping","Stopping",true,false,true],["running","Running",true,false,true],["error","Failed",true,false,true],
         ["broken","Not answering",true,false,true],["unknown","Unknown",true,false,true],
         ["unknown","Waiting for a report: none since the controller started",true,false,true],["unknown","Waiting for a report: none since the controller started",true,false,true]]''',
     "#737 remark 9: at the right of a row stands its size and nothing else, whatever its state; the state stays in the hint and in the accessible name, a download with its percent"),
    ("quiet_members", r"""const check=(state)=>{
        const g=group("one",["a"]);
        g.cells[0].run={state,card:state==="unknown"?null:0,error:state==="failed"?"no memory":null};
        const [row]=builds(page([cell("a","running")],read([g])));
        return [row.phase,row.status,right(row)===row.figure,seen(row.html).includes(row.status.split(" ")[0]),said(row).every(a=>a.includes(row.status))];
      };""",
     """["stopped","starting","running","ready","failed","leaving","unknown"].map(check)""",
     '''[["stopped","Stopped · GPU 0",true,false,true],["starting","Starting · GPU 0",true,false,true],
         ["running","Running, readiness unconfirmed · GPU 0",true,false,true],["running","Ready · GPU 0",true,false,true],
         ["failed","Failed · GPU 0",true,false,true],["leaving","giving the card up · GPU 0",true,false,true],["unknown","Unknown",true,false,true]]''',
     "#737 remark 9: the same of a build of a group, by each word its group has for its process"),
    ("member_no_room", r"""const g=group("target",["a"],[1]);
       Object.assign(g.cells[0],{mark:"held",waits:{reason:"no-room",card:1}});
       const [row]=builds(page([cell("a","stopped")],{answer:{transferVersion:1,groups:[g]}}));
       const text=row.html.replace(/<[^>]*>/g,"|"), button=row.html.split("<button ").find(x=>x.includes("build-pick"));
       const attrs=["aria-label","title"].map(k=>button.split(k+'="')[1].split('"')[0]);""",
     """[row.member.words,/no room/i.test(text),attrs.map(a=>/no room/i.test(a))]""", '["no room",false,[false,false]]',
     "#737 remark 6: a build of a group that has no room on its card says «no room» nowhere: not under its name, not in its accessible name or hint"),
    ("unlisted_quiet", r"""const g=group("target",["a","z"],[1]);
       Object.assign(g.cells[0],{mark:"held",waits:{reason:"no-room",card:0}});
       Object.assign(g.cells[1],{gone:"removed from the fleet"});
       const p=page([],{answer:{transferVersion:1,groups:[g]}});
       const line=p.html.split("data-od-list-why").length-1;""",
     """[/no room|waits:/i.test(p.html),p.html.includes('data-od-list-mode="cycle"'),p.html.includes('on-demand-list-model">a<'),line,p.html.includes("gone from the fleet")]""",
     '[false,false,true,1,true]',
     "#737 review I-1: a build the group knows and the machine does not list says only its name (no «no room», no cycling, no hint); the row of a build gone from the fleet keeps its words (#335)"),
    ("late_before_scout", """const g=group("one",["a"]);g.cells[0].run={state:"ready",card:0};
       const p=page([cell("a","running")],{...read([g]),waiting:true});""",
     """[builds(p)[0].phase,builds(p)[0].status===builds(p)[0].when.words,p.counts.running]""", '["unknown",true,0]',
     "a first report is still needed even if the group snapshot contains ready"),
    ("report", """const p=page([cell("a","running")],{...read([]),waiting:true});""",
     """builds(p).map(r=>[r.phase,r.figure,r.status===r.when.words])""", '[["unknown","",true]]',
     "pending host report gives neither a live status nor a memory number"),
    ("partial", """const p=page([cell("a","warming",{gpuMem:{0:1024},gpuIndexes:[0,1]})],read([]),"",2048);""",
     """builds(p).map(r=>[r.phase,r.figure])""", '[["warming","≥1.0 GiB"]]',
     "a warming process with one of two reported cards shows a partial measurement"),
    ("path", """const p=page([cell("non","stopped",{facts:{model:"Ice-Blue",libraryFile:"Ice-Blue/Lab/Q4/file.gguf"}})],read([]));""",
     """builds(p).map(r=>[r.build.author,r.build.name,r.build.quant])""", '[["Lab","Ice-Blue",""]]',
     "library author is confirmed by the path, quant is not guessed"),
    ("motion", """const p=page([cell("a","running",{facts:{motion:"stop"}}),cell("b","stopped",{facts:{motion:"start"}})],read([]));""",
     """builds(p).map(r=>r.phase)""", '["stopping","starting"]', "pending start and stop precede stale phases"),
    ("test_labels_and_filter", "const rows=builds(page(copies,read([])));",
     """["ann","rIvEr-T","Q4_","bc19","ABC1","two-full","missing"].map(q=>
      rows.filter(r=>r.search?.includes(q.toLowerCase())).map(r=>r.tId))""",
     '[["abc17"],["abc17","abc19"],["abc17"],["abc19"],["abc17","abc19"],["abc17"],[]]',
     "author, short and full name, quant, fragment and prefix of assembly number"),
    ("labels", "const p=page(copies,read([]));",
     """builds(p).map(r=>[r.build?.name,r.build?.author,r.build?.quant,r.build?.full])""",
     '[["River-Two","Anna","Q4_K","Anna/River-Two-Full · Q4_K"],["River-Two","Max","IQ3","Max/River · IQ3"]]',
     "separate author, name without truncating hyphens, quant and full label"),
    ("escape", """const p=page([cell("c","stopped",{facts:{model:'<img src=x>',repo:'Bad"/A',quant:"<b>4</b>"}})],read([]));""",
     """[p.html.includes("&lt;img"),p.html.includes("<img src=x>"),p.html.includes("<b>4</b>")]""",
     '[true,false,false]', "escape both markup and attributes"),
    ("copies", """const p=page([cell("one","stopped",{facts}),cell("two","stopped",{facts})],read([]));""",
     """builds(p).map(r=>r.build?.number)""", '["one","two"]', "identical copies with no date carry visible numbers"),
    ("memory", """const p=page([cell("a"),cell("b","stopping"),cell("c","stopped",{facts:{fit:null}})],read([group("g",["a"])]));""",
     """builds(p).map(r=>r.figure)""", '["≈1.0 GiB","",""]',
     "group members retain estimates, no guessed figure while stopping or with no fit"),
]
if __name__ == "__main__":
    raise SystemExit(run("builds rows", "_js_builds_rows_probe.mjs", FACTS, PINS, "topology-activity"))
