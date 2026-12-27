#!/usr/bin/env python3
"""#733. Read drawer captions and search keys from real machine rows, with no browser or service."""
from test_js_builds_drawer import PREAMBLE, run

FACTS = PREAMBLE.replace('id:"box",servers,gpus:', 'id:"box",servers,role:"host",waiting:!!said?.waiting,gpus:').replace("owners:g=>used", "when:said?.when,owners:g=>used").replace("waiting:!!said?.waiting", "waiting:!!said?.waiting,online:said?.online").replace("const rows = map.rack", """
  for (const s of servers) Object.assign(cells.get(s.cellId), s.facts);
  const rows = map.rack""") + r"""
const facts = {model:"River-Two",repo:"Anna/River-Two-Full",quant:"Q4_K",fullName:"Anna/River-Two-Full · Q4_K"};
const copies = [cell("abc17","stopped",{facts}),cell("abc19","stopped",{facts:{...facts,quant:"IQ3",repo:"Max/River",fullName:"Max/River · IQ3"}})];
const builds = p => p.rows.filter(r=>r.pick);
const WHEN = {lang:"en",now:Date.UTC(2026,11,24,22,13,54),timeZone:"UTC"};
// The thin spaces a range of a language is written with are the format's own, and change with it.
const plain = text => text.replace(/[\u2009\u202f\u00a0]/g," ");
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
    ("clipped_first_row", r'''const {MachineBuildsPanel}=await import("../static/js/machine-builds-panel.js");
      const scrolled = (visible, height=40) => {
        const row = {offsetTop:0, offsetHeight:40, dataset:{legendKey:"k"}};
        const list = {children:[row], scrollTop:40-visible};
        const panel = {querySelector:s=>s==="[data-machine-legend]"?list:null};
        const held = MachineBuildsPanel.remember(panel);
        row.offsetHeight=height;
        MachineBuildsPanel.scroll(panel,held);
        return list.scrollTop;
      };''',
     '[scrolled(1),scrolled(2),scrolled(3),scrolled(1,22)]', '[39,38,37,19]',
     "#772: keep the same clipped edge, retaining a visible anchor if the row shrinks"),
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
    ("member_checked", r"""const check=(state,said)=>{
        const g=group("one",["a"]);
        Object.assign(g.cells[0],{run:{state,card:0},check:said});
        const [row]=builds(page([cell("a","running")],read([g])));
        return [row.phase,row.status,seen(row.html).includes("check"),told(row,row.status)];
      };
      const told=(row,words)=>said(row).every(a=>a.includes(words));""",
     """[check("running",{passes:3}),check("running",{passes:0}),check("starting",{passes:3}),check("ready",{passes:null}),check("leaving",{passes:3}),
         check("stopped",{passes:3}),check("running",undefined)]""",
     '''[["running","Running · a check is running: loop × 3 · GPU 0",false,true],["running","Running · a check is running, without loop · GPU 0",false,true],
         ["starting","Starting · a check is running: loop × 3 · GPU 0",false,true],["running","Ready · a check is running · GPU 0",false,true],
         ["leaving","giving the card up · GPU 0",false,true],["stopped","Stopped · GPU 0",false,true],
         ["running","Running, readiness unconfirmed · GPU 0",false,true]]''',
     "#778: a build a check of the nominations has says so in its hint and its accessible name, with the passes of a run that is not its own; the row itself says no state (#737)"),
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
    # #737, the time a build of a group works. It is 24.12.2026, 22:13:54 UTC by the controller's clock.
    ("times", r"""const g=(run)=>{const one=group("one",["a"]);one.cells[0].run=run;return read([one])};
      const row=(phase,extra,run,over={})=>builds(page([cell("a",phase,{facts,...extra})],{...g(run),when:WHEN,...over}))[0];
      const at=(h,m,s=0,day=24)=>Date.UTC(2026,11,day,h,m,s)/1000, stop=(over)=>({lastStop:{state:"known",at:at(18,10),...over}});
      const meta=(r)=>seen(r.html.split('class="build-meta"')[1].split('<span class="build-data">')[0].replace(/^[^>]*>/,""));""",
     r"""[row("running",{startedAt:at(18,10)},{state:"ready",card:0}),row("running",{startedAt:at(6,6,58,21)}),row("running",{startedAt:at(22,13,30)},{state:"running",card:0}),
         row("stopped",stop({from:at(18,9)})),row("stopped",stop({from:at(23,55,0,23),at:at(0,10)}),{state:"stopped",card:null}),row("stopped",stop({from:at(9,0,0,21)})),row("stopped",stop({}))].map(meta).map(plain)""",
     '["Anna since 06:10 PM · 4 h 3 min","Anna since Dec 21 · 3 d 16 h","Anna since 10:13 PM · under a minute",'
     '"Anna Dec 24 · 06:09–06:10 PM","Anna Dec 24 · 11:55 PM–12:10 AM","Anna Dec 21 – 24","Anna Dec 24 · 06:10 PM"]',
     "#737 remark 11, points 1–4: a build of a group says after its author since when and for how long it works, and one that stands when it worked last; of a run whose beginning nobody heard only its end"),
    ("no_times", r"""const g=(run)=>{const one=group("one",["a"]);one.cells[0].run=run;return read([one])};
      const row=(phase,extra,run,over={})=>builds(page([cell("a",phase,{facts,...extra})],{...g(run),when:WHEN,...over}))[0], NOW=WHEN.now/1000, ran={startedAt:NOW-600}, stopped={lastStop:{state:"known",at:NOW-60,from:NOW-600}};
      const meta=(r)=>seen(r.html.split('class="build-meta"')[1].split('<span class="build-data">')[0].replace(/^[^>]*>/,""));""",
     r"""[row("running",ran,undefined,{online:false}),row("running",ran,{state:"unknown",card:null}),row("starting",ran),row("warming",ran),row("downloading",{}),row("stopping",ran),row("running",ran,{state:"starting",card:0}),
         row("running",ran,{state:"leaving",card:0}),row("error",{...ran,...stopped}),row("running",{...ran,...stopped},{state:"failed",card:0}),row("broken",ran),row("running",{}),row("stopped",{lastStop:{state:"never"}}),
         row("stopped",{lastStop:{state:"unknown",heard:NOW-900}}),row("stopped",{}),row("running",ran,undefined,{waiting:true})].map(meta)""",
     '["Anna","Anna","Anna","Anna","Anna","Anna","Anna","Anna","Anna","Anna","Anna","Anna","Anna","Anna","Anna","Anna"]',
     "#737 remark 11, points 4 and 5: no time where the machine is not heard, the model starts, stops or fell, its beginning is not known, it never ran, or its last run ended in a silence"),
    ("whole_times", r"""const g=group("one",["a"]), NOW=WHEN.now/1000;
      const hint=(phase,extra)=>said(builds(page([cell("a",phase,{facts,...extra})],{...read([g]),when:WHEN}))[0]).map(one=>plain(one).split("\n")[0].split(" · ").slice(4));""",
     r"""[hint("running",{startedAt:NOW-4*3600}),hint("stopped",{lastStop:{state:"known",at:NOW-60,from:NOW-3660}}),hint("stopped",{lastStop:{state:"known",at:NOW-60}})]""",
     '[[["Anna","since 06:13 PM","4 h","≈1.0 GiB","Running since December 24, 2026 at 6:13 PM"],["Anna","since 06:13 PM","4 h","≈1.0 GiB","Running since December 24, 2026 at 6:13 PM"]],'
     '[["Anna","Dec 24","09:12–10:12 PM","≈1.0 GiB","Last ran December 24, 2026, 9:12 – 10:12 PM, 1 h"],["Anna","Dec 24","09:12–10:12 PM","≈1.0 GiB","Last ran December 24, 2026, 9:12 – 10:12 PM, 1 h"]],'
     '[["Anna","Dec 24","10:12 PM","≈1.0 GiB","Stopped since December 24, 2026 at 10:12 PM"],["Anna","Dec 24","10:12 PM","≈1.0 GiB","Stopped since December 24, 2026 at 10:12 PM"]]]',
     "#737 remark 11, point 6: the hint and the accessible name of a row say the whole days and hours"),
    ("outside_as_before", r"""const NOW=WHEN.now/1000, one=(phase,extra)=>builds(page([cell("a",phase,{facts,...extra})],{...read([]),when:WHEN}))[0];
      const meta=(r)=>r.html.split('class="build-meta"')[1].split('<span class="build-data">')[0].replace(/^[^>]*>/,"").replace("</span></span>","");""",
     r"""[one("running",{startedAt:NOW-600}),one("stopped",{lastStop:{state:"known",at:NOW-60,from:NOW-600}})].map(r=>[meta(r),r.live===undefined])""",
     '[["Anna",true],["Anna · Dec 24 · 10:12 PM",true]]',
     "#737 remark 11, decision 8 of the sheet: a build of no group stays as it was, whatever the controller says of its last run"),
    ("time_grows_in_place", r"""const {RackLegend}=await import("../static/js/ui-parts.js");
      const g=group("one",["a"]), NOW=WHEN.now/1000, at=(later,over={})=>builds(page([cell("a","running",{facts,startedAt:NOW-600,...over})],{...read([g]),when:{...WHEN,now:WHEN.now+later*1000}}))[0];
      const now=at(0), later=at(60), another=at(60,{gpuMem:{0:2048}}), stands=builds(page([cell("a","stopped",{facts,lastStop:{state:"known",at:NOW-60,from:NOW-600}})],{...read([g]),when:WHEN}))[0];
      const drawn=(row)=>{const log=[], attr={"aria-label":said(row)[0]}, part=(kept)=>new Proxy(kept,{set:(o,k,v)=>{log.push(k+"="+v);o[k]=v;return true}});
        const time=part({textContent:row.build.extra}), pick=Object.assign(part({title:said(row)[1]}),{getAttribute:k=>attr[k],setAttribute:(k,v)=>{log.push(k);attr[k]=v}}); log.length=0;
        const emoji={dataset:{fit:""}};
        return {log,emoji,querySelectorAll:sel=>sel===".build-emoji[data-fit]"&&"fit" in emoji.dataset?[emoji]:[],querySelector:sel=>sel===".build-when time"?time:sel===".build-pick"?pick:null}};
      const el=drawn(now), fits=()=>"fit" in el.emoji.dataset; now.live.write(el); const none=[...el.log,fits()]; later.live.write(el);""",
     r"""[now.html===later.html,RackLegend.sumOf(now)===RackLegend.sumOf(later),RackLegend.sumOf(now)===RackLegend.sumOf(another),none,el.log.map(w=>w.split("=")[0]),el.log[0],fits(),stands.live===undefined]""",
     '[false,true,false,[true],["textContent","aria-label","title"],"textContent=since 10:03 PM · 11\u00a0min",false,true]',
     "#737: the time that grows makes no other row of it: it is written into the row that stands, and only when a minute passed; and the emoji beside it are measured again then (#792); negative: what else the row says still draws it anew; one that stands has nothing to write"),
    ("winners", r"""const {BUILD_EMOJI}=await import("../static/js/build-emoji.js"), {setLang}=await import("../static/js/i18n.js"), was=WHEN.lang; await setLang("en");
      const g=group("one",["a"]), rows=()=>builds(page([cell("a","stopped",{facts}),cell("b","running",{facts})],read([g]))), plain=rows().map(said), before=rows().map(r=>r.html.includes("build-emoji"));
      const N=(id,emoji,own)=>({id,emoji,own,compared:9});
      BUILD_EMOJI.take({nominations:[N("all","🧠",true),N("front","🎨",false),N("logic","🧩",true)], builds:{a:[{nomination:"all",place:1},{nomination:"front",place:1},{nomination:"logic",place:2}],b:[{nomination:"all",place:2}]}});
      const [a,b]=rows(), told=said(a), inside=a.html.split('<span class="build-data">')[1].split("</button>")[0]; BUILD_EMOJI.take({nominations:[],builds:{}});""",
     r"""[before,seen(inside),told[0],told[1]===plain[0][1],b.html.includes("build-emoji"),said(b)[0]===plain[1][0],rows().map(said).join()===plain.join()]""",
     '[[false,false],"≈1.0 GiB 🧠 🎨 +0","Anna/River-Two-Full · Q4_K · a · Stopped · Anna · ≈1.0 GiB · 1st place: Overall intelligence, Frontend. 2nd place: Logic · When it was last stopped is not known",true,false,true,true]',
     "#792: under the size of a build stand the emoji of what it is first in, and its accessible name says all its places; its hint says none, and a build that is first in nothing is as it was"),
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
