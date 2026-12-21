#!/usr/bin/env python3
"""#733. Machine drawer rows come from this machine, independent of the model in the builder."""
from _js_pins import run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
globalThis.__stubValues = { "topology-activity.ACTIVITY_SEEN": new Set() };
const { MachineMap, MachineBand } = await import("../static/js/machine-head.js");
const { OnDemandView } = await import("../static/js/on-demand-view.js");
const { setState } = await import("../static/js/state.js");
setState({ models: [] });
const reset = () => { globalThis.__fetchCalls.length = 0; };
const cell = (cellId, phase = "stopped", extra = {}) => ({cellId, phase, ...extra});
const group = (id, ids, cards = [0]) => ({id, hostId:"box", on:true, cards,
  cells:ids.map(cellId => ({cellId, mark:"held"})), sliceMinutes:5, waitSeconds:10});
const sample = [cell("b"),cell("g0a","running"),cell("g1a"),cell("r","running"),cell("g0b"),cell("a")];
const pair = [group("first",["g0b","g0a"]),group("next",["g1a"],[1])];
pair[0].cells[1].mark = "open";
const read = groups => ({answer:{groups}});
const page = (servers=sample, said=read(pair), picked="", used=0) => {
  const node = {id:"box",servers,gpus:[0,1].map(index=>({index,name:"RTX "+index,memoryTotalMiB:24576,memoryUsedMiB:index?0:used}))};
  const cells = new Map(servers.map(s=>[s.cellId,{key:s.cellId, name:"Copy", listed:s.cellId==="r"?"Other":"Copy",
    group:MachineMap.groupOf(s.phase),fit:{how:"spread",bytes:2**30,source:"files",family:"llama",fields:{}}}]));
  cells.set("new",{name:"Draft"}); cells.set("foreign",{host:"elsewhere"});
  const view = new OnDemandView({node:()=>node, read:()=>said, admin:()=>true});
  const groups = view.list(node);
  const map = new MachineMap(node,{cells,groups,picked,owners:g=>used && !g.index?[{name:"Xorg",mib:1024}]:[]});
  map.workspace = true;
  const rows = map.rack.legend(map.lanes());
  return {rows, ids:rows.filter(r=>r.pick).map(r=>r.tId), captions:rows.filter(r=>r.caption).map(r=>r.caption.key),
    counts:new MachineBand(node).counts(), html:map.legendHtml(rows), groups};
};
"""

PINS = [
    ("test_all_machine_builds", "", '["","Other","Copy"].map(p=>page(sample,read(pair),p).ids)',
     '[["g0a","g0b","g1a","r","b","a"],["g0a","g0b","g1a","r","b","a"],["g0a","g0b","g1a","r","b","a"]]',
     "six unique assemblies in group order, then running and both stopped copies for any model choice"),
    ("many", r"""
      const cells = Array.from({length:96},(_,i)=>cell("c"+i,i%4===0?"running":"stopped"));
      const other = {...group("other",["c7"]),hostId:"elsewhere"};
      const p=page(cells,read([group("both",["c1","c2"],[0,1]),other]));
      const wanted = ["c1","c2", ...cells.filter(s=>s.phase==="running").map(s=>s.cellId),
        ...cells.slice(3).filter(s=>s.phase==="stopped").map(s=>s.cellId)];
      """, '[p.ids.length,new Set(p.ids).size,p.ids.join()===wanted.join(),p.counts.running,p.counts.cells,p.html.includes("GPU 1"),__fetchCalls.length]',
     '[96,96,true,24,96,true,0]', "all 96 exactly once including a namesake on another host, both cards and no calls"),
    ("states", r"""
      const phases = ["stopped","broken","warming","loading","stopping","running","error","resolving","downloading","starting","reserved","?"];
      const p = page(phases.map(f=>cell(f,f)),read([]));
      """, '''[p.ids,p.counts.running,p.counts.cells,p.rows.filter(r=>r.phase).map(r=>r.phase),p.html.includes("Reserved"),
               p.html.includes("data-machine-pick=\\"reserved\\"")]''',
     '''[["running","warming","loading","stopping","resolving","downloading","starting","stopped","broken","error","?"],1,11,
         ["running","warming","loading","stopping","resolving","downloading","starting","stopped","broken","error","unknown"],true,false]''',
     "only running counts as running, in-flight phases precede idle and failed, reserve cannot be carried"),
    ("stop-status", "", """page([cell("a"),cell("b","stopped",{lastStop:{state:"never"}})],read([]))
        .rows.filter(r=>r.pick).map(r=>[r.when.words,r.when.title])""",
     '[["Stopped","When it was last stopped is not known"],["Stopped","not started yet"]]',
     "a missing stop date does not replace the actual phase, never and unknown stay distinct"),
    ("incomplete", r"""
      const partial={...group("a",["a"]),cells:null};
      const broken={id:"bad",hostId:"box",unreadable:"invalid"};
      const readings=[null,{answer:null,error:"timeout"},{answer:{}},read([partial]),read([broken]),read([{id:"orphan"}]),
                      read("malformed"),{answer:{ok:false,groups:[]}}];
      """, '''readings.map(s=>{const p=page([cell("a")],s);return [p.captions,p.ids,p.groups.carriable]})''',
     '['+','.join(['[["membership-unknown"],["a"],false]']*8)+']',
     "missing, failed, partial and unreadable membership never means outside groups"),
    ("partial", r"""
      const p=page([cell("a"),cell("b")],read([group("known",["a"]),{...group("partial",[],[1]), cells:null}]));
      """, """[p.ids,p.groups.carriable,p.html.includes('data-t-state="empty"'),p.html.includes("Outside groups"),
                p.html.includes('data-t-id="known"'),p.html.includes('data-t-id="partial"')]""",
     '[["a","b"],false,false,false,true,true]', "partial group keeps known headings without claiming the group is empty"),
    ("empty", "", '''[page([],read([])).ids,page([cell("a")],read([])).captions,
        page([],read([group("empty",[])])).html.includes("on-demand-list-group")]''',
     '[[],["outside"],true]', "known empty membership, empty machine and empty group"),
    ("conflict", r"""
      const p=page([cell("a"),cell("b")],read([group("left",["a"]),group("right",["a"],[1])]));
      """, '''[p.ids,p.captions,p.groups.carriable,p.html.includes("in more than one group"),p.html.includes("ui-legend-grip")]''',
     '[["a","b"],["membership-unknown"],false,true,false]', "conflicting membership is explicit and has no drag handles"),
    ("records", r"""
      const g=group("one",["gone","unlisted"]);
      g.cells[0].gone="deleted";
      const p=page([cell("only"),cell("only"),cell("")],read([g]));
      """, '''[p.ids,p.html.includes('data-od-leave="gone"'),p.html.includes('data-t-id="unlisted"'),p.counts.cells]''',
     '[["only"],true,true,1]', "gone and unlisted records retain their service rows, repeated IDs count once"),
    ("processes", r"""
      const p=page([],read([]),"",4096);
      const others = p.rows.filter(r=>r.t==="machine-map-legend-other");
      """, '''[p.captions,p.counts.cells,p.ids,others.map(r=>[r.name,r.figure,!!r.title,!!r.grip,!!r.pick]),
        page([],read([])).captions.includes("other-processes")]''',
     '''[["outside","other-processes"],0,[],[["other processes","3.0 GiB",true,false,false],["Xorg","1.0 GiB",true,false,false]],false]''',
     "a machine with only Xorg and unassigned memory retains both non-interactive figures"),
    ("threshold", "", 'page([],read([]),"",2047).rows.filter(r=>r.t==="machine-map-legend-other").map(r=>r.name)',
     '["Xorg"]', "1024 MiB shown, 1023 MiB of unnamed memory stays on its lane only"),
    ("measured", "", 'page([cell("r","running",{gpuMem:{0:2048}})],read([]),"",3072).rows.filter(r=>r.pick).map(r=>r.figure)',
     '["2.0 GiB"]', "a reported piece is not a forecast"),
    ("estimate", "", '''page([cell("r","running"),cell("s")],read([])).rows.filter(r=>r.pick).map(r=>r.figure)''',
     '["≈1.0 GiB","≈1.0 GiB"]', "fallback fit with no measured pieces remains a forecast"),
]

if __name__ == "__main__":
    raise SystemExit(run("machine builds", "_js_builds_drawer_probe.mjs", PREAMBLE, PINS, "topology-activity"))
