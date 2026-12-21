#!/usr/bin/env python3
"""#659. Exercise the real drag, projection, alias form and mixed queue with synthetic responses."""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import "./_js_globals.mjs";
const en = (await import("../static/js/i18n/en.js")).default;
const say = (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, n) => (vars[n] === undefined ? `{${n}}` : vars[n]));
globalThis.__stubReturns = { "i18n.t": say, "i18n.errorWords": (e) => (e?.key && en[e.key] ? say(e.key, e.params || {}) : String(e?.error || "")) };
const {ShelfLanes,MachineMap}=await import("../static/js/machine-head.js");
const {OnDemandGroup} = await import("../static/js/on-demand.js");
const {AliasRoles} = await import("../static/js/alias-roles.js");
const {AliasEditor} = await import("../static/js/alias-editor.js");
const assert = (await import("node:assert/strict")).default;
const {MachineTrain} = await import("../static/js/machine-train.js");
const {AliasDraft} = await import("../static/js/alias-draft.js");
const {AliasCatalog} = await import("../static/js/alias-catalog.js");
const {BuildAliasValues, AliasLineWords} = await import("../static/js/build-values.js");
const {OnDemandMember} = await import("../static/js/on-demand-list.js");
const {OnDemandView} = await import("../static/js/on-demand-view.js");
const {MachineDrag, MachinePlan} = await import("../static/js/machine-plan.js");
const G = 2 ** 30;
const node = {id:"box", gpus:[0,1].map(index => ({index,memoryTotalMiB:24576})), cpu:{ram:{totalGb:64}}};
const volume={device:"nvme0n1",totalBytes:916*G,freeBytes:183*G};
const shelves=(a,b)=>ShelfLanes.of({modelCache:{dir:"/models",keep:1,disk:a,managedBytes:85*G,work:{dir:"/ssd",chosen:true,modelsBytes:648*G,disk:b}}}).lanes();
const shared=shelves(volume,volume);
assert.equal(shared.length,1);
assert.equal(shared[0].blocks.reduce((sum,item)=>sum+item.value,0),733);
assert.equal(shelves(volume,{...volume,device:"other"}).length,2);
const anonymous={totalBytes:G,freeBytes:G};
assert.equal(shelves(anonymous,anonymous).length,2);
const {RackGauge}=await import("../static/js/rack-gauge.js");
const {RackHealth}=await import("../static/js/rack-health.js");
const health = drives => new RackHealth(drives).html().match(/class="rack-health"[^>]*>([^<]*)/)[1];
for (const [wear,expected] of [[0,"100%"],[17,"83%"],[100,"0%"],[101,"0%"],[255,"0%"],[256,"—"],[-1,"—"],[null,"—"]]) {
  assert.equal(health([{percent_used:wear}]),expected);
}
assert.equal(health([{percent_used:17},{percent_used:28}]),"72%");
assert.equal(health([{}, {percent_used:0}]),"—");
assert.equal(health(undefined),"—");
assert.equal(health([]),"—");
const sata=new RackHealth([{serial:"<demo>",temperature:295.15,badSectors:0}]).html();
assert.ok(sata.includes("22.0 °C") && sata.includes("Bad sectors</dt><dd><bdi>0") && sata.includes("&lt;demo&gt;"));
assert.ok(sata.includes("Wear</dt><dd><bdi>—"));
assert.equal(RackGauge.room(volume.freeBytes),163*G);
assert.equal(RackGauge.shortage(volume.freeBytes,200*G),37*G);
assert.equal(RackGauge.shortage(null,200*G),null);
assert.equal(RackGauge.shortage(9*G,null),null);
for (const [free,gap] of [[9,211],[0,220],[183,37],[220,0]]) assert.equal(RackGauge.shortage(free*G,200*G),gap*G);
assert.equal(RackGauge.room(G),0);
assert.equal(RackGauge.size(113202019848),"105.4 GiB");
assert.notEqual(RackGauge.size(1),"0 GiB");
const measured=new MachineMap({gpus:[{index:0,memoryTotalMiB:100,memoryUsedMiB:40,memoryFreeMiB:0}],
  cpu:{ram:{totalGb:32,usedGb:12,availableGb:9}}}).lanes();
assert.deepEqual(measured.map(l=>l.freeBytes),[0,9*G]);
assert.equal(new MachineMap({}).lanes()[0].freeBytes,null);
for(const [used,free,label] of [[32062,142,"142 MiB"],[31946,258,"258 MiB"],[32062,0,"0.0 GiB"],[32062,null,"≈545 MiB"],[null,null,"—"]]){
  const [lane]=new MachineMap({gpus:[{index:1,memoryTotalMiB:32607,memoryUsedMiB:used,memoryFreeMiB:free}]}).lanes();
  assert.ok(RackGauge.facts(lane).includes(">"+label+"</span>"),label);
}
assert.equal(shelves({...volume,mount:"/disk"},{...volume,mount:"/disk",device:"other"}).length,2);
assert.equal(shelves({...anonymous,mount:"/disk"},{...anonymous,mount:"/disk"}).length,1);
assert.equal(RackGauge.room(null),null);
assert.equal(RackGauge.size(142*2**20),"142 MiB");
assert.equal(RackGauge.size(0),"0.0 GiB");
assert.equal(RackGauge.size(.05*2**20),"<1 MiB");
assert.equal(RackGauge.size(-.5*G),"-512 MiB");
assert.equal(RackGauge.size(null),say("trainUnknown"));
const {RackFace}=await import("../static/js/rack-face.js");
const {CaravanIcon}=await import("../static/js/caravan-icons.js");
for (const [role,glyph] of Object.entries({card:"gpu",ram:"ram",disk:"models",part:"quants",prev:"previous",next:"right",down:"down",pause:"pause",play:"start",minus:"minus",plus:"add"})) {
  assert.equal(RackFace.icon(role),CaravanIcon.html(glyph,0,"rack-icon"));
}
assert.ok(RackFace.icon("train").includes('viewBox="0 0 28 22"'));
assert.equal(RackFace.power(27.7),"27.7 W");
assert.equal(RackFace.percent(0),"0.0%");
assert.equal(RackFace.percent(null),"—");
const {CardFigures}=await import("../static/js/card-figures.js");
for (const [used,total,word] of [[0,0,"—"],[1,4,"25.0%"],[9,60.5,"14.9%"],[0,8,"0.0%"],[1,4096,"<0.1%"],[null,8,"—"]]) {
  assert.equal(CardFigures.memory(used,total,RackFace.percent),word);
  const element={closest:()=>true};
  RackFace.writeMetric(element,format=>CardFigures.memory(used,total,format),"",null);
  assert.equal(element.textContent,word);
}
const current={model:"Demo-Mini-Q4",quant:"Q4",runner:"Runner",libraryFile:"Demo/a/Q4/x.gguf"};
assert.equal(RackFace.name(current,"long"),"Demo · Q4 · Runner");
assert.equal(RackFace.name(current,"long",true),"Runner · RAM");
assert.equal(RackFace.name(null,"custom-name"),"custom-name");
assert.equal(RackFace.name({...current,model:"Another-Name-Basalt",runner:"Other"},"fallback"),"Another-Name-Basalt · Q4 · Other");
assert.equal(RackFace.name({...current,model:"Another-Name-Basalt",runner:""},"fallback"),"Another-Name-Basalt · Q4");
assert.equal(RackFace.name({...current,model:"Another-Q40",runner:"Engine A"},"fallback"),"Another-Q40 · Q4 · Engine A");
assert.equal(RackFace.name({...current,model:"",runner:"Engine A"},"fallback"),"fallback");
assert.equal(RackFace.name({...current,quant:""},"plain"),"plain");
const inventory=[
  {name:"Demo/a/Q4",files:[current.libraryFile],bytes:105.43*G,inUse:true},
  {name:"Demo/b/Q4",files:["Demo/b/Q4/x.gguf"],bytes:533.78*G}];
const diskMap = (extra={},cache={}) => {
  const disk={...volume,totalBytes:915.56*G,freeBytes:182.54*G};
  const map=new MachineMap({modelCache:{dir:"/cache",keep:1,disk,managedBytes:84.98*G,...cache,
    work:{dir:"/ssd",chosen:true,modelsBytes:639.21*G,disk,inventory,...extra}}},{cells:new Map([["cell",current]])});
  map.inspected="cell";
  return map;
};
const diskViews = map => map.lanes().filter(lane=>lane.shelf).map(lane=>lane.diskView);
const machine=diskMap(), [diskView]=diskViews(machine);
assert.deepEqual(diskView.blocks.map(p=>[p.tone,p.value.toFixed(2)]),
  [["current","105.43"],["models","533.78"],["cache","84.98"],["service","8.83"],["free","162.54"],["reserve","20.00"]]);
assert.ok(diskView.table().indexOf("Demo/b/")<diskView.table().indexOf("Demo/a/"));
assert.match(diskView.table(),/639\.2 GiB/);
machine.inspected="";
assert.equal(diskViews(machine)[0].blocks[0].value,639.21);
assert.equal(diskViews(diskMap({inventory:[{...inventory[0],files:[current.libraryFile,"two"]}]}))[0].blocks[0].tone,"models");
assert.equal(diskViews(diskMap({}, {copies:{files:[current.libraryFile]}}))[0].blocks[0].tone,"models");
assert.deepEqual(diskViews(diskMap({disk:{...volume,device:"other"}})).map(d=>d.blocks[0].tone),["cache","current"]);
{
// The two inventories can describe the same relative path on different shelves.
const [first, second] = [current.libraryFile,"Demo/a/Q4/y.gguf"];
const at = Date.UTC(2026,11,14,12)/1000;
const group = {name:"Demo/a/Q4",files:[first,second],bytes:100*G,inUse:true,
  fileFacts:[{file:second,bytes:40*G,inUse:true,lastRun:at},{file:first,bytes:60*G,inUse:false,lastRun:at}]};
const unsafe = "a/with <tag>&.gguf";
const cacheRow = {name:"Cache",files:[first,unsafe],bytes:85*G,
  fileFacts:[{file:first,bytes:85*G,inUse:false,lastRun:null},{file:unsafe,bytes:0,inUse:false,lastRun:0}]};
const [both]=diskViews(diskMap({inventory:[group]},{inventory:[cacheRow],copies:{files:[first]}}));
assert.deepEqual(both.files.map(f=>[f.name,f.bytes]),[["/cache/"+first,85*G],["/ssd/"+first,60*G],[second,40*G],[unsafe,0]]);
assert.equal(both.blocks[0].tone,"models");
assert.ok(both.table().includes("12/14/2026") && both.table().includes("&lt;tag&gt;&amp;") && !both.table().includes("<tag>"));
assert.equal(both.table().split("12/14/2026").length,2);
assert.ok(!both.table().includes("1970") && both.table().includes("0.0 GiB"));
assert.equal(both.files[2].state,say("machineShelfInUse"));
const [cacheDisk,workDisk]=diskViews(diskMap({inventory:[group],disk:{...volume,device:"other"}},{inventory:[cacheRow]}));
assert.equal(cacheDisk.files.length,2);
assert.equal(workDisk.files.length,2);
assert.ok(!cacheDisk.table().includes("12/14/2026"));
assert.deepEqual([cacheDisk,workDisk].map(d=>d.blocks[0].tone),["cache","models"]);
const [,onlyWork] = diskViews(diskMap({inventory:[group],disk:{...volume,device:"other"}},{inventory:[]}));
assert.equal(onlyWork.blocks[0].value,60);
assert.equal(workDisk.files[0].state,"12/14/2026");
const single = {name:"Cache",files:[first],bytes:60*G,lastAttempt:at+86400,
  fileFacts:[{file:first,bytes:60*G,inUse:false,lastRun:at}]};
const [cacheOnly]=diskViews(diskMap({inventory:null,models:[{name:second,bytes:40*G}]},
  {inventory:[single],copies:{files:["stale.gguf"]}}));
assert.deepEqual(cacheOnly.files.map(f=>f.name),[first,second]);
assert.equal(cacheOnly.files[0].state,"12/14/2026");
assert.equal(cacheOnly.blocks[0].value,60);
assert.equal(cacheOnly.blocks[2].value.toFixed(2),"24.98");
const [mixed] = diskViews(diskMap({inventory:[group]},{copies:{files:["old.gguf"]}}));
assert.equal(mixed.files.at(-1).name,"old.gguf");
assert.equal(mixed.files.at(-1).bytes,null);
const [legacy] = diskViews(diskMap({inventory:[{...group,fileFacts:undefined,lastRun:at}],models:[{name:first,bytes:60*G}]},{inventory:[cacheRow]}));
assert.equal(legacy.files.find(f=>f.name===second).bytes,null);
assert.ok(!legacy.table().includes("2026"));
const partial={...group,fileFacts:[{file:"absent",bytes:123,inUse:true,lastRun:at},{file:second,bytes:null,inUse:false,lastRun:null}]};
const [unknown]=diskViews(diskMap({inventory:[partial]}));
assert.ok(unknown.files.every(f=>f.bytes===null && !f.state));
assert.ok(!unknown.table().includes("1970"));
}
const gauge=new RackGauge();
gauge.tick();assert.equal(gauge.index,2);
gauge.step(-1);assert.equal(gauge.index,1);
gauge.step(-1);gauge.opened=true;gauge.tick();assert.equal(gauge.index,1);
gauge.step(-1);
for(let i=0;i<5;i++) gauge.step(1);
assert.equal(gauge.index,0);
gauge.step(-1);assert.equal(gauge.index,4);
gauge.step(1);assert.equal(gauge.index,0);
gauge.paused=true;gauge.tick();assert.equal(gauge.index,0);
const cell = {id:"c1", title:"demo", server:{slotConfig:{source:"synthetic"},engineId:"E1",slotValues:{retain:"keep"},cacheModels:true}};
const panel = {querySelector:()=>({removeAttribute:()=>{panel.innerHTML=panel.innerHTML.replace(/<button [^>]*data-train-action="save".*?<\/button>/,"")}})};
const root = {querySelector: (selector) => selector === "[data-machine-train]" ? panel : null, querySelectorAll: () => []};
const at = {place:"card",card:1};
const answer = {parts:[
  {kind:"part",aliasId:"wave",name:"A & B",bytes:G,now:{place:"ram"},places:[{...at,may:true},{place:"ssd",may:false,error:"cannot stream wave"}]},
  {kind:"part",aliasId:"unused",name:"No measurement",bytes:null,now:{place:"ram"}},
  {kind:"projector",bytes:2*G,now:at},{kind:"draft",bytes:G,now:{place:"ram"}},
  {kind:"engram",bytes:null,now:{place:"disk"}},{kind:"meta",bytes:0,now:{place:"disk"}}],
  train:{engineId:"E1",config:{source:"synthetic"},values:{retain:"keep"},changes:[],memory:{modelBytes:10*G,
    ramWeightsBytes:2*G,ramCacheBytes:0,share:.7,cards:[{card:0,weightsBytes:3*G,partsBytes:0,cacheBytes:0,totalBytes:3*G,freeMiB:4096},
      {card:1,weightsBytes:6*G,partsBytes:2*G,cacheBytes:G,totalBytes:9*G,shortGiB:1.75}]},
    layout:{cards:[1,0],primary:1,mode:"layer",modes:["layer","row"],adjustable:true,shares:[2,1]}}};
answer.parts.push({kind:"ple",role:"lazy-mode",bytes:0,places:[{place:"ram",may:false,key:"trainNoPlaces",params:{engine:"E7"}}]});
const proposal = structuredClone(answer);
proposal.parts[0].now = at;
proposal.train.values.wave = {...at,value:"4"};
proposal.train.config = {fromControllerOnly:true};
proposal.train.changes = [{aliasId:"wave",to:at}];
proposal.train.changedBytes = G;
{
  const asks=[];
  const target=new MachineTrain({write:(path,body,signal)=>new Promise(done=>asks.push({path,body,signal,done}))});
  const plan=value=>({launch:{runner:"basalt",values:{budget:value}},fields:{gpu:1},engineId:"E9",
    config:async launch=>({build:{laid:fields=>({config:fields,values:launch.values})}})});
  const place=value=>target.mount(root,null,node,[],plan(value));
  await place("30");await Promise.resolve();
  await place("auto");await Promise.resolve();
  assert.equal(asks.length,2);
  assert.equal(asks[1].path,"/api/cell-ram-plan");
  assert.deepEqual(asks[1].body,{hostId:"box",engineId:"E9",train:true,config:{gpu:1},values:{budget:"auto"}});
  asks[1].done(proposal);await Promise.resolve();
  asks[0].done(answer);await Promise.resolve();
  assert.equal(target.place.answer,proposal);
  const update=async (delta=0,host="box",offset={})=>{
    await target.mount(root,null,{...node,id:host,cpu:{ram:{totalGb:64,usedGb:delta}}},[],{...plan("auto"),...offset});
    await Promise.resolve();
  };
  const reply=async (request,value)=>{request.done(value);await Promise.resolve();await Promise.resolve();};
  await update(1);await update(2);await update(3);
  assert.equal(target.place.answer,proposal,"the previous placement remains until the next report is weighed");
  assert.equal(target.place.stale,true);
  assert.equal(asks.length,3);
  await reply(asks[2],answer);
  assert.equal(asks.length,4);
  assert.equal(target.place.stale,true);
  await reply(asks[3],proposal);
  assert.equal(target.place.stale,false);
  await update(4);
  await reply(asks.at(-1),{error:"refused"});
  assert.equal(target.place.answer,null);
  const failed=asks.length;
  await update(4);
  assert.equal(asks.length,failed+1);
  await reply(asks.at(-1),answer);
  for(const [host,changes] of [["other",{}],["other",{cellId:"c1"}],["other",{cellId:"c2"}],
      ["other",{cellId:"c2",fields:{gpu:0}}],["other",{cellId:"c2",fields:{gpu:0},engineId:"E10"}],
      ["other",{...plan("15"),cellId:"c2",fields:{gpu:0},engineId:"E10"}]]){
    const prior=asks.at(-1);
    await update(4,host,changes);
    assert.notEqual(asks.at(-1),prior);
    assert.equal(target.place.answer,null);
    await reply(asks.at(-1),proposal);
    assert.equal(target.place.answer,proposal);
  }
  await update(5);
  const late=asks.at(-1);
  await update(6,"elsewhere");
  await reply(asks.at(-1),proposal);
  assert.ok(late.signal.aborted);
  await reply(late,answer);
  assert.equal(target.place.answer,proposal);
  // Expire a silent controller without depending on the speed of the test machine.
  const schedule=globalThis.setTimeout;
  let expire;
  try {
    globalThis.setTimeout=callback=>{expire=callback};
    await update(7,"elsewhere");
  } finally { globalThis.setTimeout=schedule; }
  const silent=asks.at(-1);
  assert.equal(target.place.stale,true);
  expire();
  assert.ok(silent.signal.aborted);
  assert.equal(target.place.answer,null);
  await update(7,"elsewhere");
  await reply(asks.at(-1),proposal);
  await reply(silent,answer);
  assert.equal(target.place.answer,proposal);
  await target.mount(root,null,node);
  assert.equal(target.place.answer,null);
}
{
  const own={...cell,server:{...cell.server,ownLine:{modelField:"SOURCE"}}};
  const marker={trainUnsupported:"E1",needVsBound:{said:"needUnweighed"}};
  for(const [saved,reply,unsupported] of [[own,marker,true],[cell,marker,false],[own,{},false],
      [own,{...marker,trainUnsupported:"E2"},false],[own,{...marker,error:"failure"},false]]) {
    const test=new MachineTrain({write:async()=>reply});
    await test.mount(root,saved,node);
    assert.equal(test.unsupported,unsupported);
    assert.equal(panel.innerHTML.includes("retry"),!unsupported);
    if(unsupported) assert.match(panel.innerHTML,/parts/);
  }
}
let release = null, late = false, refuse = false, writes = [];
const train = new MachineTrain({write:async (path,body)=>{
  if (path.endsWith("save-config")) { writes.push(body);return {ok:true}; }
  if (!body.placement) return answer;
  if (refuse) throw {error:"no layers on this card"};
  if (late) return new Promise(done=>{release=done});
  assert.deepEqual(body.placement,{kind:"part",aliasId:"wave",...at});
  return proposal;
}});
await train.mount(root,cell,node);
const original = panel.innerHTML;
assert.match(original,/A &amp; B/);
assert.match(original,/No measurement[\s\S]*?Size unknown/);
assert.equal(train.carry("c1","engram"),null);
assert.equal(train.carry("c1","meta"),null);
assert.equal(train.carry("c1","ple"),null);
assert.ok(original.includes(say("trainNoPlaces",{engine:"E7"})));
assert.doesNotMatch(original,/data-machine-part-kind="train:ple"/);
assert.equal(train.view().pieces("ram").some(item=>item.index===2),false);
assert.equal(train.view().pieces("0")[0].bytes,3*G);
assert.equal(train.view().pieces("1")[0].bytes,6*G);
assert.match(train.view().strip("1"),/1\.8 GiB/);
assert.doesNotMatch(original,/tensor/);
{
  const pack=train.view();
  const dense=2114*2**20;
  pack.memory={...pack.memory,ramDenseBytes:dense,residentExpertsBytes:30*G,ramWeightsBytes:30*G+dense};
  pack.bound={said:"fits",needMiB:44167,boundMiB:51265,roomMiB:1024};
  for(const word of ["32.06 GiB","30 GiB","2.06 GiB","5.93 GiB"]) assert.ok(pack.strip("ram").includes(word),word);
  assert.equal(pack.remaining("ram"),"5.93 GiB");
  pack.bound={...pack.bound,said:"above",boundMiB:45190};
  assert.equal(pack.remaining("ram"),"-1 MiB");
  pack.bound.roomMiB=null;
  assert.equal(pack.remaining("ram"),say("rackNoPlan"));
  pack.memory.ramWeightsBytes=41*G;
  assert.doesNotMatch(pack.strip("ram"),/41 GiB|32.06 GiB/);
  assert.match(pack.strip("ram"),/inconsistent/i);
  assert.equal(pack.pieces("ram").length,0);
  pack.bound={said:"fits",needMiB:44167,boundMiB:51265,roomMiB:1024};
  assert.equal(pack.remaining("ram"),say("rackNoPlan"));
  pack.memory.ramWeightsBytes=null;
  pack.memory.residentExpertsBytes=null;
  assert.match(pack.strip("ram"),/2.06 GiB/);
  assert.match(pack.strip("ram"),/unknown/i);
  pack.memory.residentExpertsBytes=0;
  pack.memory.ramWeightsBytes=dense;
  assert.match(pack.strip("ram"),/0 GiB/);
}
const view=train.view();
const running=train.view();running.inspection={...cell,holds:true};
assert.equal(running.warning("1"),"");
assert.equal(running.remaining("1"),say("rackNoPlan"));
running.forecast=true;
running.memory=structuredClone(running.memory);
Object.assign(running.memory.cards[1],{releaseMiB:512,freeMiB:8703,shortGiB:1/1024});
assert.match(running.warning("1"),/1 MiB/);
assert.match(running.warning("1"),/512 MiB/);
assert.equal(running.remaining("1"),"-1 MiB");
Object.assign(running.memory.cards[0],{releaseMiB:0,freeMiB:142,totalBytes:null,shortGiB:7.25299100857228});
assert.match(running.warning("0"),/Short by 7\.3 GiB/);
assert.doesNotMatch(running.warning("0"),/Replacement frees|use by this copy is unknown/);
assert.equal(running.remaining("0"),say("rackNoPlan"));
Object.assign(running.memory.cards[0],{totalBytes:128*2**20,shortGiB:0});
assert.equal(running.remaining("0"),"14 MiB");
running.memory.cards[1].releaseMiB=null;
assert.match(running.warning("1"),/unknown/i);
assert.equal(running.remaining("1"),say("rackNoPlan"));
assert.equal(view.remaining("0"),"1.0 GiB");
assert.equal(view.remaining("ram"),say("rackNoPlan"));
assert.deepEqual(view.modelChange("main","0"),{kind:"model",cards:[0,1],mode:"layer",shares:[1,2]});
assert.deepEqual(view.modelChange("mode","row"),{kind:"model",cards:[1,0],mode:"row",shares:[2,1]});
assert.deepEqual(view.modelChange("share","65").shares,[65,35]);
assert.equal("shares" in view.modelChange("auto"),false);
assert.deepEqual(view.modelChange("single"),{kind:"model",cards:[1]});
assert.deepEqual(view.modelChange("ram"),{kind:"model",place:"ram"});
const pack = structuredClone(answer);
pack.train.layout = {cards:[1],primary:1,modes:[],partners:[{card:0,modes:["peer"],adjustable:true}]};
assert.deepEqual(train.view(pack).modelChange("second","0"),{kind:"model",cards:[1,0],mode:"peer"});
assert.match(train.view(pack).controls(), /data-train-action="second"[^>]*>GPU 0<\/button>/);
pack.train.layout.partners=[{card:0,reason:"missing confirmation"}];
assert.match(train.view(pack).controls(), /data-train-action="second"[^>]* disabled[^>]*>GPU 0<\/button>[^<]*<[^>]+>missing confirmation</);
assert.throws(()=>train.view(pack).modelChange("second","0"),/missing confirmation/);
pack.train.layout={cards:[1,0],primary:1,modes:["auto"],adjustable:false};
assert.doesNotMatch(train.view(pack).controls(),/type="range"/);
assert.deepEqual(train.view(pack).modelChange("main","0"),{kind:"model",cards:[0,1]});
assert.equal(train.view({...answer,parts:answer.parts.slice(0,4)}).files().reduce((n,row)=>n+row.bytes,0),13*G);

// Use #504's document handlers. A late hover cannot reappear after Escape or replace a different cell's proposal.
const events = {};
let under;
const doc = {documentElement:{classList:{add(){},remove(){}}},body:{appendChild(){}},createElement:()=>({style:{},classList:{toggle(){}},remove(){}}),
  addEventListener:(name,fn)=>events[name]=fn,elementFromPoint:()=>under,querySelector:()=>null};
const drag=new MachineDrag(new MachinePlan());
drag.bind(doc,{cells:()=>new Map([["c1",{group:"bench"}]]),node:()=>node,parts:(id,key)=>train.carry(id,key),nextFrame:()=>0});
const take=()=>{
  const grip={dataset:{machinePart:"c1",machinePartKind:"wave"}};
  events.pointerdown({button:0,clientX:10,clientY:200,target:{closest:sel=>sel==="[data-machine-part]"?grip:null}});
};
const over=async (id)=>{
  under={closest:sel=>sel===(id==="cache"?'[data-t="machine-map-shelf"]':'[data-t="machine-map-lane"]')?{dataset:{tId:id}}:null};
  events.pointermove({buttons:1,clientX:100,clientY:20,preventDefault(){}});
  await Promise.resolve();
};
take();await over("cache");events.pointerup({});
assert.match(panel.innerHTML,/cannot stream wave/);
await train.save();assert.equal(writes.length,0);
train.act("cancel");assert.equal(panel.innerHTML,original);
refuse=true;await train.carry("c1","wave").hover("1");assert.match(panel.innerHTML,/no layers on this card/);
refuse=false;late=true;take();await over("gpu-1");events.keydown({key:"Escape",preventDefault(){}});release(proposal);
await Promise.resolve();await Promise.resolve();assert.equal(panel.innerHTML,original);
late=false;take();await over("gpu-1");assert.match(panel.innerHTML,/Forecast/);events.pointerup({});
assert.equal(writes.length,0);
await train.act("save");
assert.deepEqual(writes,[{train:true,cellId:"c1",hostId:"box",cacheModels:true,engineId:"E1",config:proposal.train.config,values:proposal.train.values}]);
assert.deepEqual(cell.server.slotValues,{retain:"keep"});
await train.mount(root,null,node);assert.match(panel.innerHTML,/Select an assembly/);

// The selected file and measured size are transient, while copied commands are independent.
const cmd = {words:["--size","{v}"],places:{card:[],ram:["--size","{v}"],ssd:["--read"]}};
const alias = {id:"wave",name:"Wave",template:{type:"number"},commands:{E1:cmd},part:{masks:["block.*","plain"],unit:"ГиБ"}};
const catalog = new AliasCatalog({aliases:[alias],groups:[],engineIds:[{number:"E1",engine:"example"}],roles:[],unread:0});
const editor = new AliasEditor({catalog,engines:[],admin:true});
const d = AliasDraft.of(alias);editor.open(d);
assert.match(editor.partHtml(),/block\.\*\nplain/);
assert.match(editor.placesHtml("E1"),/--size \{v\}/);
d.addTab("E2","E1");d.placeLine("E2","card","--select {card}");
assert.deepEqual(d.payload().commands.E1,cmd);
assert.deepEqual(d.payload().commands.E2.places.card,["--select","{card}"]);
for (const [pieces,bytes,expected] of [[null,null,"Number of pieces unknown"],[0,null,"Size unknown"],[1,0,"0 GiB"],[3,2*G,"2 GiB"]]) {
  editor.modelPath="test.gguf";
  const result=await d.previewPart(async(url,body)=>{assert.equal(body.modelPath,"test.gguf");return {partSize:{pieces,bytes}}},editor.modelPath);
  editor.probe={path:editor.modelPath,key:d.fingerprint(),answer:result};
  assert.ok(editor.result().includes(expected));
}
assert.equal("modelPath" in d.payload(),false);assert.deepEqual(d.payload().part,alias.part);
d.part.masks=["nomatch"];assert.equal(editor.result(),"");
const placed={place:"ram",value:"4"};
assert.deepEqual(BuildAliasValues.stored({wave:placed}),{wave:placed});
assert.deepEqual(new BuildAliasValues(catalog,"E1").values({wave:placed}).values,{wave:placed});
assert.deepEqual(AliasLineWords.of(alias,cmd,placed).words,["--size","4"]);
d.selectPart(false);assert.equal(d.payload().commands.E1.places,undefined);

for (const saved of ["28", {place:"ram",value:"12"}]) for (const beforePair of [false,true]) {
  const commits=[];
  const test=new MachineTrain({write:async(path,body)=>{
    if(path.endsWith("save-config")){commits.push(body);return {ok:true}}
    const response=structuredClone(answer);
    response.parts[0].places=[{place:"ram",may:true,takesValue:true}];
    response.train.layout.cards=body.placement?.cards || body.config.cards || [1];
    response.train.config.cards=response.train.layout.cards;
    response.train.values.wave=body.placement?.aliasId==="wave"?{place:"ram",value:body.placement.value}:body.values.wave;
    response.train.argv=["--size",AliasRoles.valueWord(response.train.values.wave)];
    return response;
  }});
  await test.mount(root,{...cell,server:{...cell.server,slotValues:{wave:saved}}},node);
  if(!beforePair)await test.act("second","0");
  panel.oninput({target:{dataset:{trainValue:"wave"},value:"8",hasAttribute:()=>false}});
  await test.save();assert.equal(commits.length,0);
  await panel.onchange({target:{dataset:{trainValue:"wave"}}});
  if(beforePair)await test.act("second","0");
  assert.deepEqual(test.draft.train.layout.cards,[1,0]);
  assert.deepEqual(test.draft.train.argv,["--size","8"]);
  await test.act("save");assert.equal(AliasRoles.valueWord(commits[0].values.wave),"8");
}
editor.probe={path:editor.modelPath,key:d.fingerprint(),answer:{ok:false,errors:["invalid command"],
  refusal:{key:"paramsPlaceVariable",params:{id:"E1",field:"places.ram",word:"{card}"},error:"invalid command"}}};
assert.match(editor.result(),/E1/);assert.match(editor.result(),/places.ram/);assert.match(editor.result(),/\{card\}/);
const group=new OnDemandGroup({id:"g",on:true,cards:[1,0],switch:{lanes:[{card:1,next:"both"},{card:0,next:"both",holders:[{cellId:"one"}]}]}});
assert.deepEqual(group.cardsOf("one"),[0]);
assert.match(new OnDemandMember(group,{cellId:"both"}).words,/GPU 1 \+ 0/);
assert.equal(new OnDemandMember(group,{cellId:"one"}).state,"card");
const failed={cellId:"both",mark:"failed",waits:{reason:"failed",error:"missing pair"}};
assert.match(new OnDemandMember(group,failed).words,/missing pair/);
assert.equal(new OnDemandMember(group,{...failed,mark:"open"}).state,"card");
let calls=[];
const queue=new OnDemandView({doc,admin:()=>true,write:async (path,body)=>{calls.push(body.cards);if(calls.length===1)throw {error:"not available"};}});
await queue.makeGroup("box","1,0");assert.ok([...queue.listWords.values()][0].includes("not available"));
await queue.makeGroup("box","1,0");assert.deepEqual(calls,[[1,0],[1,0]]);assert.equal(queue.listWords.size,0);
// A drag and even a press belong to the original inspection, including A → B → A.
await train.mount(root,cell,node);
for (const returnToA of [false,true]) {
  take();await over("gpu-1");
  const oldDrag=drag.drag.part;
  await train.mount(root,{...cell,id:"c2"},node);
  if(returnToA) await train.mount(root,cell,node);
  await oldDrag.hover("1");oldDrag.drop();
  await over("gpu-1");events.pointerup({});
  assert.equal(train.draft,null);assert.equal(train.hover,null);
  await train.mount(root,cell,node);
}
let ticks=0;
const fresh=new MachineTrain({write:async (path,body)=>{
  ticks++;
  const next=structuredClone(body.config.fromControllerOnly||body.placement?proposal:answer);
  next.parts[0].places[0].takesValue=true;
  next.parts[0].part={unit:"GiB"};
  if(body.placement) next.train.values.wave.value=body.placement.value;
  else if(body.values.wave) next.train.values.wave=body.values.wave;
  return next;
}});
await fresh.mount(root,cell,node);
const edit=value=>panel.oninput({target:{dataset:{trainValue:"wave"},value,hasAttribute:()=>false}});
edit("12");const block=fresh.carry("c1","wave");await block.hover("1");block.drop();
assert.equal(fresh.draft.train.values.wave.value,"12");
edit("8");assert.doesNotMatch(panel.innerHTML,/data-train-action="save"/);
const beforeSave=ticks;await fresh.save();assert.equal(ticks,beforeSave);
edit("12");assert.match(panel.innerHTML,/data-train-action="save"/);edit("8");
await panel.onchange({target:{dataset:{trainValue:"wave"},value:"8",hasAttribute:()=>false}});
assert.equal(fresh.draft.train.values.wave.value,"8");
const tick={...node,gpus:[{...node.gpus[0],memoryFreeMiB:19000},node.gpus[1]]};
const previous=ticks;
await fresh.mount(root,cell,tick);
assert.equal(ticks,previous+1);assert.equal(fresh.draft.train.changedBytes,G);assert.equal(fresh.draft.train.values.wave.value,"8");assert.equal(fresh.inputs.wave,"8");
const same=ticks;await fresh.mount(root,cell,structuredClone(tick));assert.equal(ticks,same);
await fresh.mount(root,cell,{...tick,enginePackages:{pack:{peerBuilds:["v1"]}}});assert.ok(ticks>same);
let settle,stored=[];
fresh.write=async(path,body)=>{
  if(path.endsWith("save-config")){stored.push(body);return {ok:true}}
  return new Promise(resolve=>{settle=resolve});
};
const poll=fresh.mount(root,cell,node);
const applying=fresh.act("save");
const changed=structuredClone(fresh.draft);
changed.train.config.revised=true;
settle(changed);await poll;await applying;
assert.equal(stored.length,0);assert.match(panel.innerHTML,/changed/i);
await fresh.act("save");assert.equal(stored.length,1);assert.equal(stored[0].config.revised,true);
const sliced=structuredClone(proposal);
sliced.train.memory.inWeights={aliasId:"wave",card:1,bytes:G};
const pieces=fresh.view(sliced).pieces("1");
assert.ok(pieces.some(piece=>piece.text==="A & B" && piece.bytes===G));
assert.equal(pieces.reduce((s,p)=>s+p.bytes,0),9*G);
const disk=structuredClone(answer);
disk.parts[0].now={place:"ssd"};
for(const net of [G/2,0,null]){
  disk.train.memory.diskParts={wave:net};
  const shelf=fresh.view(disk).pieces("shelf:cache");
  assert.deepEqual(shelf.map(item=>item.bytes),net?[net]:[]);
  assert.equal(fresh.view(disk).rows.find(row=>row.key==="wave").bytes,G);
}
const {CellSettings}=await import("../static/js/cell-settings.js");
const editorCell=new CellSettings({admin:()=>true});
const beforePath={place:"ram",value:"aux.gguf",layers:48};
for(const [value,advice,type] of [[beforePath,"aux.gguf","file"],[true,true,"boolean"],[false,false,"boolean"]]){
  const row={alias:{id:"aux",name:"Aux",template:{type}},value,advice,held:true,command:{words:["--aux"]},line:{words:["--aux"]}};
  assert.match(editorCell.aliasRow("c",row,{number:"E1"},true),/bv-advice is-same/);
}
const {CellForm}=await import("../static/js/remote-cells.js");
const form=editorCell.form=new CellForm();
editorCell.key="c1";form.held={cellId:editorCell.key};form.read=()=>({});form.engineId=()=>"E1";
editorCell.baseId="E1";form.values={aux:beforePath};
editorCell.baseValues=editorCell.nowValues=form.valuesNow();
assert.equal(CellSettings.valueWords(beforePath),"aux.gguf");
assert.equal(editorCell.writeValue("aux","other.gguf"),true);
assert.deepEqual(form.valuesNow(),{aux:{...beforePath,value:"other.gguf"}});
assert.deepEqual(editorCell.valuesDirty(),["aux"]);assert.equal(editorCell.pending(),true);
assert.match(editorCell.footHtml("c1"),/data-cell-window-apply/);
editorCell.writeValue("aux","");
assert.deepEqual(form.valuesNow(),{});assert.equal(editorCell.pending(),true);
editorCell.writeValue("aux","other.gguf");
assert.deepEqual(form.valuesNow(),{aux:{...beforePath,value:"other.gguf"}});
editorCell.writeValue("aux","aux.gguf");assert.equal(editorCell.pending(),false);
assert.equal(editorCell.footHtml("c1"),"");assert.equal(beforePath.value,"aux.gguf");
assert.deepEqual(CellSettings.changed({x:beforePath},{x:{value:"aux.gguf",layers:48,place:"ram"}}),[]);
assert.deepEqual(CellSettings.changed({x:beforePath},{x:{...beforePath,layers:47}}),["x"]);
editorCell.writeValue("aux","");editorCell.settle();assert.equal(editorCell.pending(),false);
editorCell.writeValue("aux","new.gguf");assert.deepEqual(form.valuesNow(),{aux:"new.gguf"});
for(const state of ["starting","running","leaving"]){
 const pair={cellId:"two",card:1,cardFit:{pair:[1,0]}};
 const lanes=[0,1].map(card=>({card,state,...(state==="starting"?{next:"two"}:{holders:[{cellId:"two"}]})}));
 const g=new OnDemandGroup({cards:[0,1],cells:[pair],switch:{lanes}});
 assert.match(new OnDemandMember(g,pair).words,/GPU 1 \+ 0/);
 pair.cardFit.pair=[2,0];assert.deepEqual(g.cardsOf("two"),[0,1]);
}

// #731. A fixed launch has no record. Its proposals belong to this lock and this map only.
{
  const plan=new MachinePlan(), calls=[];
  const launch={name:"Qwen",host:"box",file:"Q4",runner:"basalt",engineId:"E1",values:{retain:"keep"}};
  const builder={constructor:{KEY:"new"},plan,trainLaunch(){return this.assembly.fixed?launch:null},assembly:{fixed:false},admin:()=>true,inspected:"",drawn:{},
    trainNode:()=>node,aliasesRead:()=>({}),launch:()=>launch,launchAliases:()=>({number:"E1"}),redraw:()=>{}};
  const owner=new MachineTrain({config:async l=>({build:{laid:fields=>({config:{file:l.file,...fields},values:l.values,engineId:"E1"})}}),
    write:async(path,body)=>{calls.push([path,body]);return body.placement?proposal:answer;}});
  await owner.mountBuild(builder,root);
  assert.equal(calls.length,0);
  builder.assembly.fixed=true;
  await owner.mountBuild(builder,root);
  assert.equal(calls.length,1,"fixed launch asks before a whole-card drop");
  assert.deepEqual(calls[0],["/api/cell-ram-plan",{hostId:"box",train:true,config:{file:"Q4"},engineId:"E1",values:launch.values}]);
  assert.match(panel.innerHTML,/data-wagon="model"/);
  assert.match(panel.innerHTML,/data-wagon="wave"/);
  assert.equal(plan.on,false);
  const carry=owner.carry("new","wave");
  await carry.hover("1");carry.drop();
  await owner.mountBuild(builder,root);
  assert.equal(owner.draft,proposal);
  await owner.act("save");
  assert.equal(calls.length,2);
  assert.equal(plan.on,true);
  assert.deepEqual(plan.train.config,proposal.train.config);
  assert.deepEqual(plan.train.values,proposal.train.values);
  assert.ok(calls.every(([path,body])=>path==="/api/cell-ram-plan"&&!Object.hasOwn(body,"cellId")));
  plan.clear();
  builder.admin=()=>false;
  await owner.mountBuild(builder,root);
  assert.equal(owner.carry("new","wave"),null);
  assert.equal(calls.length,2);
  builder.admin=()=>true;
  let late;
  owner.write=()=>new Promise(resolve=>late=resolve);
  const old=owner.mountBuild(builder,root);
  await new Promise(resolve=>setImmediate(resolve));
  builder.assembly.fixed=false;
  await owner.mountBuild(builder,root);
  builder.assembly.fixed=true;
  owner.write=async()=>({...answer,parts:[]});
  await owner.mountBuild(builder,root);
  late(proposal);await old;
  assert.doesNotMatch(panel.innerHTML,/data-wagon="wave"/);
  assert.match(panel.innerHTML,/data-wagon="model"/);
  assert.ok(panel.innerHTML.includes(say("trainModelOnly")));
}
{
  const {PlannedBuild}=await import("../static/js/build-values.js");
  const {LaunchTarget}=await import("../static/js/launch-target.js");
  const {MachinePlanStart}=await import("../static/js/machine-plan.js");
  const launch={host:"box",name:"fresh",engineId:"E1",file:"one",values:{keep:"42"}};
  const plan=new MachinePlan(), calls=[];
  const builder={constructor:{KEY:"new"},assembly:{fixed:true,current:{}},trainLaunch:()=>launch,plan,
    admin:()=>true,trainNode:()=>node,drawn:{estimate:{place:{cards:[{index:"1"}]}}},aliasesRead:()=>({}),redraw:()=>{}};
  const config=async l=>({build:new PlannedBuild({config:{file:l.file,keep:"yes"},values:l.values,engineId:l.engineId})});
  let refuse=false;
  const owner=new MachineTrain({config,write:async(path,body)=>{
    calls.push(body);
    if(refuse) throw {error:"unavailable"};
    if(body.config.pin==null && !body.placement)throw {key:"trainExplicit"};
    const pin=body.placement?.cards?.[0]??body.config.pin;
    return {...answer,train:{...answer.train,memory:{...answer.train.memory,cards:[{card:pin,totalBytes:G,freeMiB:2048,shortGiB:0}]},layout:{cards:[pin],primary:pin,modes:[]},
      config:{...body.config,pin},values:{...body.values,keep:"42",wave:body.placement?.value??body.values?.wave??"3"}}};
  }});
  const mount=()=>owner.mountBuild(builder,root);
  await mount();
  assert.deepEqual(calls[1].placement,{kind:"model",cards:[1]});
  assert.equal(plan.on,false);
  await owner.act("main","1");
  await owner.save();await mount();
  assert.ok(owner.ready(plan));
  assert.deepEqual(plan.trainPlace().cards.map(c=>c.index),["1"]);
  await owner.preview({kind:"part",aliasId:"wave",value:"8",place:"ram"});
  assert.equal(owner.ready(plan),false);
  await owner.save();await mount();
  assert.equal(plan.train.values.wave,"8");
  plan.set("new",{fields:{pin:0}},{target:"0"});
  assert.equal(owner.ready(plan),false);
  await mount();
  assert.equal(calls.at(-1).values.wave,"8");
  assert.deepEqual(calls.at(-1).placement,{kind:"model",cards:[0]});
  assert.equal(calls.at(-1).config.pin,1,"the controller, not a stale overlay, moves the model");
  assert.equal(owner.current.train.layout.primary,0);
  plan.set("new",{fields:{pin:0}},{target:"0"});
  await mount();
  assert.ok(owner.ready(plan));
  await owner.preview({kind:"part",aliasId:"wave",value:"9",place:"ram"});
  await owner.save();await mount();
  assert.equal(plan.train.config.pin,0);
  const sideEffects=[];
  const unsafe=new MachinePlanStart({act:async()=>sideEffects.push("action"),save:async()=>sideEffects.push("save")});
  await assert.rejects(unsafe.run({plan,makeOn:"box",build:PlannedBuild.onFields({wrong:true})}));
  assert.deepEqual(sideEffects,[],"refuse a mismatched build before the first write");
  for(const reuse of [null,"c12345678"]){
    const writes=[];
    const target=new LaunchTarget({launch:()=>launch,config,same:async(host,config,values,engineId)=>{
      assert.deepEqual({config,values,engineId},{config:plan.train.config,values:plan.train.values,engineId:"E1"});
      return {cellId:reuse};
    },map:()=>({planQuestion:()=>"start",sameQuestion:()=>"reuse",fit:()=>({})}),notify:assert.fail,
    seen:()=>({phase:"stopped"}),build:async()=>PlannedBuild.onFields({wrong:true})});
    const request=await target.of(plan);
    const start=new MachinePlanStart({phase:async()=>"running",save:async body=>{writes.push(body);return {cellId:"c87654321"}},act:async()=>true});
    const saved=plan.snapshot();
    await start.run({...request,plan});
    assert.deepEqual(writes,[{...(reuse?{cellId:reuse}:{hostId:"box"}),config:{file:"one",keep:"yes",pin:0},values:{keep:"42",wave:"9"},engineId:"E1",cacheModels:false}]);
    plan.restore(saved);
  }
  plan.clear();
  builder.drawn={};
  await mount();
  assert.match(panel.innerHTML,/data-wagon="model"/);
  assert.match(panel.innerHTML,/data-train-action="main"/);
  assert.equal(plan.on,false);
  await owner.act("main","1");
  assert.equal(plan.on,false);
  assert.ok(owner.draft);
  await owner.save();await mount();
  refuse=true;
  await owner.preview({kind:"model",cards:[1]});
  assert.equal(owner.ready(plan),false);
  assert.equal(owner.failure,"unavailable");
  for(const change of [{file:"two"},{engineId:"E2"},{values:{keep:"43"}},{host:"other"}]){
    const prev=structuredClone(launch);
    Object.assign(launch,change);assert.equal(owner.local.active,false);
    Object.assign(launch,prev);
  }
}
{
  const {PlannedBuild}=await import("../static/js/build-values.js");
  const {MachinePlanStart}=await import("../static/js/machine-plan.js");
  const launch={host:"box",name:"before",engineId:"E1",runner:"llama-server",file:"x"};
  const plan=new MachinePlan(), writes=[];
  const host=structuredClone(node);
  const gpu=host.gpus[0];
  const other={cellId:"c22100",pid:21,phase:"running",gpuMem:{0:8192}};
  host.servers=[other];
  const builder={constructor:{KEY:"new"},assembly:{fixed:true,current:{}},plan,trainLaunch:()=>launch,
    admin:()=>true,trainNode:()=>host,drawn:{},aliasesRead:()=>({}),redraw:()=>{}};
  const build=PlannedBuild.onFields({CTX_SIZE:"5000",CACHE_PROMPT:""},"E1");
  const owner=new MachineTrain({config:async()=>({build}),write:async()=>null});
  const mount=()=>owner.mountBuild(builder,root);
  const reply=(body,freeMiB,shortGiB,totalBytes=G,ramShortGiB=0)=>({parts:[],train:{config:{...body.config,trainLayout:{}},
    values:{},engineId:"E1",layout:{cards:[0],primary:0},ramShortGiB,
    memory:{ramWeightsBytes:G,cards:[{card:0,totalBytes,lowerBytes:G,freeMiB,shortGiB}]}}});
  plan.set("new",{fields:{DEVICE:"CUDA0"}},{target:"0"});
  gpu.memoryFreeMiB=2048;
  owner.write=async(_,body)=>reply(body,2048,0);
  await mount();
  assert.equal(plan.trainPlace().verdict,"card");
  for(const [free,short,total,verdict] of [[512,.5,G,"none"],[2048,0,G,"card"],[null,null,G,"unknown"],
      [2048,null,null,"unknown"],[512,.5,null,"none"],[2048,null,G,"unknown"]]){
    let done;
    owner.write=(_,body)=>new Promise(resolve=>done=()=>resolve(reply(body,free,short,total)));
    gpu.memoryFreeMiB=free;
    const refresh=mount();
    assert.equal(owner.ready(plan),false);
    assert.equal(plan.trainPlace().verdict,"unknown","no fit promised while refreshing");
    done();await refresh;
    assert.equal(plan.trainPlace().verdict,verdict);
    assert.equal(owner.ready(plan),verdict!=="none");
  }
  assert.equal(build.placed({...plan.forecast,values:{}}).values,null);
  assert.equal(plan.forecast.values,null);
  const start=new MachinePlanStart({phase:async()=>"running",save:async body=>{writes.push(body);return {cellId:"c22111"}},act:async()=>true});
  await start.run({plan,makeOn:"box",build:build.placed(plan.forecast)});
  assert.deepEqual(writes,[{hostId:"box",engineId:"E1",cacheModels:false,config:{...build.config,DEVICE:"CUDA0",trainLayout:{}}}]);
  plan.set("new",{fields:{DEVICE:"CUDA0"}},{target:"0",evict:[other.cellId]});
  let asked;
  owner.write=async(_,body)=>{asked=body;return reply(body,8704,0)};
  await mount();
  assert.deepEqual(asked.evict,[{cellId:"c22100",pid:21}]);
  assert.equal(asked.train,true);
  assert.ok(!Object.hasOwn(asked,"cellId"),"evict requires a draft without a top-level cellId");
  assert.ok(owner.ready(plan));
  owner.write=async(_,body)=>{
    asked=body;
    const answer=reply(body,2048,0);
    answer.train.layout={cards:[1],primary:1};
    answer.train.memory.cards[0].card=1;
    return answer;
  };
  await owner.preview({kind:"model",cards:[1]});
  assert.ok(!asked.evict);
  await owner.preview({kind:"part",aliasId:"wave",place:"ram"});
  assert.ok(!asked.evict,"moving a part must not revive a stop on the old card");
  owner.write=async(_,body)=>reply(body,8704,0);
  owner.act("cancel");await new Promise(resolve=>setImmediate(resolve));
  assert.ok(owner.ready(plan));
  other.pid++;
  assert.equal(owner.ready(plan),false);
  other.pid--;
  other.phase="stopping";
  assert.equal(owner.ready(plan),false);
  other.phase="running";
  for(const [free,short,ram] of [[512,.5,0],[8704,0,.5]]){
    owner.write=async(_,body)=>reply(body,free,short,G,ram);
    host.cpu.ram.usedGb=free;
    await mount();
    assert.equal(owner.ready(plan),false);
    assert.equal(plan.trainPlace().verdict,"none");
  }
}
const out = {train:true,form:true,queue:true};
'''+ emit("out")

def main():
    node = find_node()
    if node is None:
        print("js machine-train: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_machine_train.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT, env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js machine-train: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:3000])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    assert list(got.values()) == [True] * 3, got
    print("js machine-train: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
