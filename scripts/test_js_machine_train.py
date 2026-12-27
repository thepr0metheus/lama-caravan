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
(await import("../static/js/state.js")).setState({ runners: [] });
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
const {BuildAliasValues} = await import("../static/js/build-values.js");
const {SettingRow} = await import("../static/js/settings-model.js");
const {OnDemandMember} = await import("../static/js/on-demand-list.js");
const {OnDemandView} = await import("../static/js/on-demand-view.js");
const {MachineDrag, MachinePlan} = await import("../static/js/machine-plan.js");
const {MachineBuild} = await import("../static/js/machine-build.js");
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
assert.equal(RackGauge.size(113202019848),"105.4\u00a0GiB");
assert.notEqual(RackGauge.size(1),"0\u00a0GiB");
const measured=new MachineMap({gpus:[{index:0,memoryTotalMiB:100,memoryUsedMiB:40,memoryFreeMiB:0}],
  cpu:{ram:{totalGb:32,usedGb:12,availableGb:9}}}).lanes();
assert.deepEqual(measured.map(l=>l.freeBytes),[0,9*G]);
assert.equal(new MachineMap({}).lanes()[0].freeBytes,null);
for(const [used,free,label] of [[32062,142,"142\u00a0MiB"],[31946,258,"258\u00a0MiB"],[32062,0,"0.0\u00a0GiB"],[32062,null,"≈545\u00a0MiB"],[null,null,"—"]]){
  const [lane]=new MachineMap({gpus:[{index:1,memoryTotalMiB:32607,memoryUsedMiB:used,memoryFreeMiB:free}]}).lanes();
  assert.ok(RackGauge.facts(lane).includes(">"+label+"</span>"),label);
}
assert.equal(shelves({...volume,mount:"/disk"},{...volume,mount:"/disk",device:"other"}).length,2);
assert.equal(shelves({...anonymous,mount:"/disk"},{...anonymous,mount:"/disk"}).length,1);
assert.equal(RackGauge.room(null),null);
assert.equal(RackGauge.size(142*2**20),"142\u00a0MiB");
assert.equal(RackGauge.size(0),"0.0\u00a0GiB");
assert.equal(RackGauge.size(.05*2**20),"<1\u00a0MiB");
assert.equal(RackGauge.size(-.5*G),"-512\u00a0MiB");
assert.equal(RackGauge.size(null),say("trainUnknown"));
const {RackFace}=await import("../static/js/rack-face.js");
const {CaravanIcon}=await import("../static/js/caravan-icons.js");
for (const [role,glyph] of Object.entries({card:"gpu",ram:"ram",disk:"models",part:"quants",prev:"previous",next:"right",down:"down",pause:"pause",play:"start",minus:"minus",plus:"add"})) {
  assert.equal(RackFace.icon(role),CaravanIcon.html(glyph,0,"rack-icon"));
}
assert.ok(RackFace.icon("train").includes('viewBox="0 0 28 22"'));
assert.equal(RackFace.power(27.7),"27.7\u00a0W");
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
assert.match(diskView.table(),/639\.2\u00a0GiB/);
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
assert.ok(!both.table().includes("1970") && both.table().includes("0.0\u00a0GiB"));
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
// A panel with no parts of its own is written whole every time.
const panel = {};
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
assert.match(train.view().strip("1"),/1\.8\u00a0GiB/);
assert.doesNotMatch(original,/tensor/);
{
  const pack=train.view();
  const dense=2114*2**20;
  pack.memory={...pack.memory,ramDenseBytes:dense,residentExpertsBytes:30*G,ramWeightsBytes:30*G+dense};
  pack.bound={said:"fits",needMiB:44167,boundMiB:51265,roomMiB:1024};
  for(const word of ["32.06\u00a0GiB","30\u00a0GiB","2.06\u00a0GiB","5.93\u00a0GiB"]) assert.ok(pack.strip("ram").includes(word),word);
  assert.equal(pack.remaining("ram"),"5.93\u00a0GiB");
  pack.bound={...pack.bound,said:"above",boundMiB:45190};
  assert.equal(pack.remaining("ram"),"-1\u00a0MiB");
  pack.bound.roomMiB=null;
  assert.equal(pack.remaining("ram"),say("rackNoPlan"));
  pack.memory.ramWeightsBytes=41*G;
  assert.doesNotMatch(pack.strip("ram"),/41\u00a0GiB|32.06\u00a0GiB/);
  assert.match(pack.strip("ram"),/inconsistent/i);
  assert.equal(pack.pieces("ram").length,0);
  pack.bound={said:"fits",needMiB:44167,boundMiB:51265,roomMiB:1024};
  assert.equal(pack.remaining("ram"),say("rackNoPlan"));
  pack.memory.ramWeightsBytes=null;
  pack.memory.residentExpertsBytes=null;
  assert.match(pack.strip("ram"),/2.06\u00a0GiB/);
  assert.match(pack.strip("ram"),/unknown/i);
  pack.memory.residentExpertsBytes=0;
  pack.memory.ramWeightsBytes=dense;
  assert.match(pack.strip("ram"),/0\u00a0GiB/);
}
const view=train.view();
const running=train.view();running.inspection={...cell,holds:true};
assert.equal(running.warning("1"),"");
assert.equal(running.remaining("1"),say("rackNoPlan"));
running.forecast=true;
running.memory=structuredClone(running.memory);
Object.assign(running.memory.cards[1],{releaseMiB:512,freeMiB:8703,shortGiB:1/1024});
assert.match(running.warning("1"),/1\u00a0MiB/);
assert.match(running.warning("1"),/512\u00a0MiB/);
assert.equal(running.remaining("1"),"-1\u00a0MiB");
Object.assign(running.memory.cards[0],{releaseMiB:0,freeMiB:142,totalBytes:null,shortGiB:7.25299100857228});
assert.match(running.warning("0"),/Short by 7\.3\u00a0GiB/);
assert.doesNotMatch(running.warning("0"),/Replacement frees|use by this copy is unknown/);
assert.equal(running.remaining("0"),say("rackNoPlan"));
Object.assign(running.memory.cards[0],{totalBytes:128*2**20,shortGiB:0});
assert.equal(running.remaining("0"),"14\u00a0MiB");
running.memory.cards[1].releaseMiB=null;
assert.match(running.warning("1"),/unknown/i);
assert.equal(running.remaining("1"),say("rackNoPlan"));
assert.equal(view.remaining("0"),"1.0\u00a0GiB");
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
// #787: beside what it writes, the record the change was made over.
assert.deepEqual(writes,[{train:true,cellId:"c1",hostId:"box",cacheModels:true,engineId:"E1",config:proposal.train.config,values:proposal.train.values,
  read:{config:{source:"synthetic"},values:{retain:"keep"},engineId:"E1",cacheModels:true}}]);
assert.deepEqual(cell.server.slotValues,{retain:"keep"});
await train.mount(root,null,node);assert.match(panel.innerHTML,/Select an assembly/);
{
  // The change is kept, and the machine did not confirm the autostart of the assembly: the train says so, as its settings do (#772).
  const fields=globalThis.__fields;
  for(const [autostart,said] of [[{ok:false,error:"no answer"},`${say("savedAutostartUnconfirmed")} no answer`],[{ok:true},""],[undefined,""]]) {
    const toast={classList:{add(){},remove(){}},innerHTML:""};
    globalThis.__fields={toast};
    const test=new MachineTrain({write:async (path,body)=>path.endsWith("save-config")?{ok:true,autostart}:body.placement?proposal:answer});
    await test.mount(root,cell,node);
    const held=test.carry("c1","wave");
    await held.hover("1");held.drop();
    await test.act("save");
    assert.equal(toast.innerHTML.replace(/^<svg.*<\/svg> /,""),said,JSON.stringify(autostart));
  }
  globalThis.__fields=fields;
}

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
for (const [pieces,bytes,expected] of [[null,null,"Number of pieces unknown"],[0,null,"Size unknown"],[1,0,"0\u00a0GiB"],[3,2*G,"2\u00a0GiB"]]) {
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
assert.deepEqual([new SettingRow({alias,command:cmd,value:placed}).pattern,new SettingRow({alias,command:cmd,value:placed}).shown],["--size {v}","4"],"a part on a place is said by the command of that place, and by its number alone");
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
  next.parts[0].part={unit:"ГиБ"};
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
  const row=new SettingRow({alias:{id:"aux",name:"Aux",template:{type}},value,advice,command:{words:["--aux"]},editable:true});
  assert.deepEqual([row.taken,row.advised],[true,false]);
}
const {CellForm}=await import("../static/js/remote-cells.js");
const {BuildEdit}=await import("../static/js/build-edit.js");
const form=editorCell.form=new CellForm();
editorCell.key="c1";form.held={cellId:editorCell.key};form.read=()=>({});form.engineId=()=>"E1";
form.values={aux:beforePath};editorCell.takeBase();
assert.equal(CellSettings.valueWords(beforePath),"aux.gguf");
assert.equal(editorCell.writeValue("aux","other.gguf"),true);
assert.deepEqual(form.valuesNow(),{aux:{...beforePath,value:"other.gguf"}});
assert.deepEqual(editorCell.edit.mine.values,["aux"]);assert.equal(editorCell.pending(),true);
assert.match(editorCell.footHtml("c1"),/data-cell-window-apply/);
editorCell.writeValue("aux","");
assert.deepEqual(form.valuesNow(),{});assert.equal(editorCell.pending(),true);
editorCell.writeValue("aux","other.gguf");
assert.deepEqual(form.valuesNow(),{aux:{...beforePath,value:"other.gguf"}});
editorCell.writeValue("aux","aux.gguf");assert.equal(editorCell.pending(),false);
assert.equal(editorCell.footHtml("c1"),"");assert.equal(beforePath.value,"aux.gguf");
assert.deepEqual(BuildEdit.changed({x:beforePath},{x:{value:"aux.gguf",layers:48,place:"ram"}}),[]);
assert.deepEqual(BuildEdit.changed({x:beforePath},{x:{...beforePath,layers:47}}),["x"]);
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
    },map:()=>({cells:new Map([[reuse,{modelWord:"one"}]]),planQuestion:()=>"start",sameQuestion:()=>"reuse",fit:()=>({})}),notify:assert.fail,
    seen:()=>({phase:"stopped",slotConfig:{MODEL_FILE:"one"}}),build:async()=>PlannedBuild.onFields({wrong:true})});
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
  // The controller lays the model at the place a drop names (#753): the page sends no field of its own for it.
  const reply=(body,freeMiB,shortGiB,totalBytes=G,ramShortGiB=0)=>({parts:[],train:{config:{...body.config,...(body.placement?.cards?{DEVICE:`CUDA${body.placement.cards[0]}`}:{}),trainLayout:{}},
    values:{},engineId:"E1",layout:{cards:[0],primary:0},ramShortGiB,
    memory:{ramWeightsBytes:G,cards:[{card:0,totalBytes,lowerBytes:G,freeMiB,shortGiB}]}}});
  plan.set("new",{fields:{DEVICE:"CUDA0"}},{target:"0"});
  gpu.memoryFreeMiB=2048;
  let first;
  owner.write=async(_,body)=>{first=body;return reply(body,2048,0)};
  await mount();
  assert.deepEqual([first.placement,first.config],[{kind:"model",cards:[0]},{CTX_SIZE:"5000",CACHE_PROMPT:""}],"a drop is asked by its place, and the build as it was before it");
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
// #704. The right side of the panel: its words and its buttons at every step of a person's change.
{
  const RESTART=say("changeAfterRestart"), LATER=say("savedAfterRestart"), SAVED=say("saved");
  const HELP=say("rackHelp"), READY=[["Discard",true],["Apply",true]], WAITS=[["Discard",true],["Apply",false]], RETRY=[["Try again",true]];
  const plain=html=>html.replace(/<[^>]*>/g," ").replace(/\s+/g," ").trim();
  const column=()=>{
    const [,note,reason,line,acts]=panel.innerHTML.match(/<span class="train-note"[^>]*>(.*?)<\/span><div><div class="train-said"><p[^>]*>(.*?)<\/p><p[^>]*>(.*?)<\/p><\/div><div class="train-acts">(.*?)<\/div><\/div><\/div>$/s);
    return {words:[reason,line].map(plain).filter(Boolean),note:plain(note),alert:[note,reason].map(part=>part.includes('role="alert"')),
      buttons:[...acts.matchAll(/<button([^>]*)>([^<]*)<\/button>/g)].map(([,attrs,words])=>[words,!attrs.includes("disabled")])};
  };
  const shows=(why,words=[],buttons=[],more={})=>{
    const seen=column();
    assert.deepEqual([seen.words,seen.buttons],[words,buttons],why);
    for(const [key,value] of Object.entries(more)) assert.deepEqual(seen[key],value,why+": "+key);
  };
  const tick=()=>new Promise(done=>setImmediate(done));
  let cells=0;
  /** A saved assembly with its controller: `run.answer` settles all it was asked, a refusal is for the newest question; `run.record` is what
   *  a save left for the board. */
  const saved=async (process,commands=true)=>{
    const server={...cell.server,slotValues:{wave:"30"},...(process||{})};
    const run={server,asked:[],waiting:[],holds:!!process,free:1,id:`w${++cells}`,parts:{wave:"Experts"}};
    const place=value=>value && typeof value==="object" ? value : {place:"ram",value};
    const lane=({place,card})=>({place,...(card==null?{}:{card})});
    const plan=body=>{
      const next=structuredClone(answer), moved=body.placement, values={wave:undefined,...body.values};
      if(moved) values[moved.aliasId]={...lane(moved),value:moved.value??place(values[moved.aliasId]).value};
      next.parts=Object.entries(run.parts).map(([aliasId,name])=>({kind:"part",aliasId,name,part:{unit:"ГиБ"},bytes:G,now:values[aliasId]==null?null:lane(place(values[aliasId])),
        places:[{place:"card",card:1,may:true,takesValue:false},{place:"ram",may:true,takesValue:true},{place:"ssd",may:false,error:"no reading from the disk"}]}));
      if(run.noCommand) for(const part of next.parts) if(part.aliasId===run.noCommand)
        part.places=part.places.map(at=>({...at,may:false,takesValue:false,key:"trainNoPlaces",params:{engine:body.engineId}}));
      Object.assign(next.train,{engineId:body.engineId,config:{trainLayout:{},...body.config},values,changedBytes:G,
        changes:moved?[{aliasId:moved.aliasId,to:values[moved.aliasId]}]:[],
        argv:commands?Object.keys(run.parts).flatMap(id=>[`--${id}`,place(values[id]).place,String(place(values[id]).value)]):null});
      if(moved?.shares) next.train.argv.push("--shares",moved.shares.join(","));
      return next;
    };
    // The page's builder lays the train: it holds the record of its last drawing, and the board holds its own.
    const page=new MachineBuild();
    page.aliasesRead=()=>({data:{aliases:run.aliases}});
    page.bind({addEventListener(){}},{admin:()=>true,trainNode:()=>({...node,servers:[{cellId:run.id,...server},...(run.others||[])],gpus:[{...node.gpus[0],memoryFreeMiB:run.free},node.gpus[1]]}),
      saved:()=>run.board?.(),write:(path,body)=>new Promise((ok,no)=>{
      const save=path.endsWith("save-config");
      run.asked.push(body);
      run.waiting.push(refusal=>{
        if(refusal) return no(typeof refusal==="object"?refusal:{error:refusal});
        if(!save) return ok(plan(body));
        const {config,values,engineId,cacheModels}=run.keeps?.(body)??body;
        run.record={slotConfig:config,slotValues:values,engineId};
        ok({ok:true,...(run.unsaid?{}:{saved:{config,values:values??null,engineId,cacheModels:cacheModels===true}})});
      });
    })});
    page.doc=root;
    const box=run.train=page.train;
    run.mount=()=>{page.inspected=run.id;page.drawn.inspection={id:run.id,title:"demo",server:structuredClone(server),holds:run.holds};page.mountTrain();};
    run.poll=async()=>{run.free++;if(run.record)Object.assign(server,run.record);run.mount();await tick();};
    run.answer=async refusal=>{run.waiting.splice(0).forEach((settle,i,all)=>settle(i===all.length-1?refusal:undefined));await tick();};
    run.type=value=>panel.oninput({target:{dataset:{trainValue:"wave"},value,hasAttribute:()=>false}});
    run.enter=async()=>{panel.onchange({target:{dataset:{trainValue:"wave"},hasAttribute:()=>false}});await tick();};
    run.key=async()=>{panel.onkeydown({key:"Enter",target:{dataset:{trainValue:"wave"}},preventDefault(){}});await tick();};
    run.change=async value=>{run.type(value);await run.enter();await run.answer();};
    run.press=async (action,value)=>{box.act(action,value);await tick();};
    run.mount();
    await tick();
    return run;
  };
  {
    const run=await saved({pid:4115});
    await run.answer();await run.change("24");await run.press("save");
    run.type("29");await run.key();await run.key();
    assert.equal(run.waiting.length,1,"Enter waits for the save");
    await run.answer();
    assert.equal(run.asked.at(-1).placement?.value,"29","Enter weighed the next number after the save");
    assert.equal(run.waiting.length,1,"one plan, however many presses");
    await run.enter();
    assert.equal(run.waiting.length,1,"the field's own change asks nothing twice");
    await run.answer();
    shows("the next number is weighed",[RESTART],READY);
  }
  {
    const run=await saved({pid:4181});
    await run.answer();run.type("27");
    run.server.slotValues={wave:"30",keep:"9"};run.mount();
    await run.key();
    assert.equal(run.waiting.length,1,"the number waits for the new record's plan");
    await run.answer();
    assert.equal(run.asked.at(-1).placement?.value,"27","Enter during a new record checks the number");
    assert.equal(run.asked.at(-1).values.keep,"9","the latest record is the basis");
    await run.answer("bad number");await run.key();await run.answer();
    shows("Enter checks even the same number after a refusal",[RESTART],READY);
  }
  {
    const run=await saved({pid:4122});
    await run.answer();await run.change("22");await run.poll();
    shows("the poll weighs the edit",[say("trainWeighing"),RESTART],WAITS);
    await run.answer("offline");await run.press("retry");
    shows("retry weighs the edit",[say("trainWeighing"),RESTART],WAITS);
    // The same touch must still be able to discard the change on this plan.
    const listeners={}, doc={addEventListener(type,fn){listeners[type]=fn;},elementFromPoint:()=>button};
    const button={ownerDocument:doc,dataset:{trainAction:"cancel"},closest:key=>key.includes("train-action")||key.includes("button")?button:null};
    const touch={target:button,pointerType:"touch",pointerId:42,isPrimary:true};
    panel.contains=target=>target===button;
    panel.onpointerdown(touch);listeners.pointerup(touch);panel.onclick(touch);
    delete panel.contains;
    assert.equal(run.train.draft,null,"the release belongs to the pressed plan");
    await run.answer();
    shows("discarded during retry");
  }
  {
    const run=await saved({pid:4192});await run.answer();await run.change("23");
    run.server.slotValues={wave:"30",keep:"5"};run.mount();
    shows("their record is being read",[say("trainWeighing"),RESTART],WAITS);
    await run.press("cancel");await run.answer();
    shows("discarded before their plan came");
    assert.equal(run.train.mine,null);
    assert.equal(run.train.current.train.values.keep,"5","discard reads the new record");
    assert.equal(run.waiting.length,0,"no replay after discard");
  }
  {
    const run=await saved({pid:4125});await run.answer();await run.change("23");
    await run.press("save");await run.answer();
    shows("the train saved last",[LATER]);
    run.train.run.save("settings");
    shows("the train gives the line to Settings immediately");
  }
  for(const state of ["typed","weighed","in flight"]){
    const run=await saved({pid:4184});await run.answer();run.type("23");
    if(state!=="typed") await run.key();
    if(state==="weighed") await run.answer();
    run.noCommand="wave";run.server.engineId="E7";run.mount();await run.answer();await run.answer();
    await run.key();await run.answer();
    shows("the new engine has no command: "+state,[say("trainNoPlaces",{engine:"E7"})],WAITS);
    await run.press("save");
    assert.equal(run.asked.some(body=>Object.hasOwn(body,"cacheModels")),false,"a number without a command is never saved");
    await run.press("cancel");await run.answer();shows("discarded with no missing command left");
  }
  {
    // The tab may go away before the preliminary board reading, or before the save itself, comes back.
    const browser=new EventTarget();
    const original=window.addEventListener;
    window.addEventListener=browser.addEventListener.bind(browser);
    const warned=()=>!browser.dispatchEvent(new Event("beforeunload",{cancelable:true}));
    try {
      for(const outcome of ["ok","busy","offline"]){
        const run=await saved({pid:5119});await run.answer();await run.change("23");
        assert.equal(warned(),false);
        let release;
        run.board=()=>new Promise((resolve,reject)=>{release=()=>outcome==="offline"?reject({error:outcome}):resolve();});
        await run.press("save");
        assert.equal(warned(),true,"ask before leaving during the board reading");
        run.board=null;release();await tick();
        if(outcome!=="offline"){
          assert.equal(warned(),true,"ask before leaving during the write");
          await run.answer(outcome==="busy"?outcome:undefined);
        }
        assert.equal(warned(),false,"no question after "+outcome);
        if(outcome!=="ok") assert.ok(panel.trainParts.reason.includes(outcome));
      }
    } finally {window.addEventListener=original;}
  }
  {
    // An earlier save lands after a second assembly already has an edit of its own.
    const run=await saved({pid:7119,slotConfig:{source:"first"}});await run.answer();await run.change("24");
    const first=run.id;
    await run.press("save");
    const landed=run.waiting.shift();
    run.id="second";
    run.server.slotConfig={source:"second"};run.server.slotValues={wave:"30",keep:"7"};
    run.mount();await run.answer();await run.change("21");
    landed();await tick();await run.press("save");
    const writes=run.asked.filter(body=>Object.hasOwn(body,"cacheModels"));
    assert.deepEqual(writes.map(body=>[body.cellId,body.config.source,body.values.wave.value,body.values.keep]),
      [[first,"first","24",undefined],["second","second","21","7"]]);
    await run.answer();
  }
  for(const drop of [true,false]){
    const run=await saved({pid:4196});await run.answer();
    const hand=run.train.carry(run.id,"wave");
    const drag={drag:{part:hand},cancel(){this.drag=null;}};
    hand.hold(drag);hand.hover("1");
    run.server.slotValues={wave:"30",keep:"8"};run.mount();
    assert.ok(hand.valid && drag.drag,"the wagon stays in hand while another record comes");
    if(drop) hand.drop();else hand.abort();
    drag.drag=null;run.mount();await run.answer();await run.answer();
    assert.equal(run.train.current.train.values.keep,"8","the next draw reads the record");
    assert.equal(run.train.draft?.train.values.wave.card,drop?1:undefined,"only a drop is kept");
  }
  {
    const run=await saved({pid:5238});await run.answer();
    const listeners={}, doc={addEventListener(type,fn){listeners[type]=fn;}};
    const slider={ownerDocument:doc,dataset:{trainRatio:""},value:"77",nextElementSibling:{},isConnected:true,
      hasAttribute:key=>key==="data-train-ratio",closest:()=>null};
    run.train.cardsOpen=true;
    panel.onpointerdown({target:slider,pointerType:"touch",pointerId:3,isPrimary:true});
    panel.oninput({target:slider});
    run.server.slotValues={wave:"30",keep:"9"};run.mount();
    assert.ok(run.train.cardsOpen && run.train.holdRatio?.(),"another record must not interrupt the slider");
    assert.equal(slider.nextElementSibling.textContent,"77 ∶ 23");
    let release;
    const schedule=globalThis.setTimeout;
    try {
      globalThis.setTimeout=callback=>{release=callback;};
      listeners.pointerup({pointerId:3});
    } finally {globalThis.setTimeout=schedule;}
    panel.onchange({target:slider});
    release();
    assert.deepEqual(run.asked.at(-1).placement.shares,[77,23]);
    await run.answer();
    run.mount();await run.answer();await run.answer();
    assert.equal(run.train.current.train.values.keep,"9");
    assert.deepEqual(run.train.proposal.placement.shares,[77,23]);
  }
  for(const end of ["pointerup","pointercancel","blur"]){
    const run=await saved({pid:4238});await run.answer();await run.poll();
    const listeners={}, doc={addEventListener(type,fn){listeners[type]=fn;}};
    doc.defaultView=doc;
    const slider={ownerDocument:doc,dataset:{trainRatio:""},isConnected:true,closest:()=>null,
      hasAttribute:key=>key==="data-train-ratio"};
    const body=panel.trainParts.body;
    assert.match(body,/data-train-ratio/);
    panel.onpointerdown({target:slider,pointerType:"touch",pointerId:3,isPrimary:true});
    run.parts.wave="A different caption";
    await run.answer();
    assert.equal(panel.trainParts.body===body,true,"the same slider stays under the finger until "+end);
    let release;
    const schedule=globalThis.setTimeout;
    try {
      globalThis.setTimeout=callback=>{release=callback;};
      listeners[end]({pointerId:3});
    } finally {globalThis.setTimeout=schedule;}
    release();
    assert.match(panel.trainParts.body,/A different caption/,"the answer is drawn after "+end);
  }
  {
    const run=await saved({pid:4282});await run.answer();await run.change("18");
    run.server.slotValues={wave:"30",keep:"7"};run.mount();
    assert.ok(run.train.mine?.proposal,"the editor is carrying an edit over another record");
    run.id="elsewhere";run.mount();
    assert.equal(!!run.train.mine,false,"reset forgets the pending edit on another assembly");
    await run.answer();
    run.server.slotValues={wave:"30",keep:"8"};run.mount();await run.answer();
    assert.equal(run.waiting.length,0,"a later reading never replays the other assembly's edit");
    shows("the other assembly has no edits");
  }
  for(const commands of [true,false]){
    const run=await saved({pid:4100,startedAt:1000},commands);
    shows("the first plan is counted: nothing to discard");
    await run.answer();
    shows("nothing changed",[],[],{note:HELP});
    run.type("2");
    shows("the first figure typed",[say("trainUnchecked"),RESTART],WAITS);
    run.type("24");
    await run.enter();
    shows("weighed",[say("trainWeighing"),RESTART],WAITS);
    await run.answer("no room for it");
    shows("refused",["no room for it"],WAITS,{alert:[false,true]});
    await run.press("cancel");
    shows("discarded",[],[],{note:HELP});
    assert.equal(run.asked.at(-1).placement,undefined);
    assert.equal(run.asked.at(-1).values.wave,"30","the plan of what is saved is counted anew");
    await run.answer();
    await run.change("24");
    shows("a change",[RESTART],READY);
    const asked=run.asked.length;
    await run.press("save");
    shows("being saved",[say("trainSaving"),RESTART],[["Discard",false],["Apply",false]]);
    await run.answer("the machine is off");
    shows("the save is refused",["the machine is off"],WAITS,{alert:[false,true]});
    await run.press("cancel");await run.answer();
    await run.change("24");
    await run.press("save");
    await run.answer();
    shows("saved",[LATER],[],{note:HELP});
    assert.deepEqual(run.asked.slice(asked).map(body=>Object.hasOwn(body,"cacheModels")),[true,false,false,true]);
    await run.poll();
    shows("the board has read it back",[LATER]);
    assert.match(panel.innerHTML,/data-wagon="wave"/,"the wagons stay while their new basis is weighed");
    await run.answer();
    shows("and it is weighed",[LATER]);
    await run.change("20");
    shows("changed again",[RESTART],READY);
    await run.press("cancel");
    shows("discarded: the line is back",[LATER]);
    await run.answer();
    await run.change("30");
    shows("the number the process runs with waits for no restart",[],READY);
    await run.press("save");await run.answer();await run.poll();await run.answer();
    shows("is saved, and there is nothing to wait for",[SAVED]);
    await run.change("24");
    await run.press("save");await run.answer();await run.poll();await run.answer();
    shows("saved once more",[LATER]);
    await run.change("20");await run.change("24");
    shows("there and back: nothing to apply",[LATER]);
    Object.assign(run.server,{pid:4200,startedAt:2000});
    await run.poll();await run.answer();
    shows("another process",[],[],{note:HELP});
    await run.poll();await run.answer("no answer");
    shows("the plan went stale",[],RETRY,{note:"no answer",alert:[true,false]});
    await run.poll();
    shows("the poll is retrying",[say("trainWeighing")],[["Try again",false]]);
    await run.answer();
    shows("fresh",[],[]);
    await run.change("20");await run.poll();await run.answer("no answer");
    shows("a change over a stale plan",["no answer"],[["Discard",true],["Try again",true]]);
  }
  {
    const run=await saved(null);
    await run.answer();
    await run.change("24");
    shows("it stands: no word of a restart",[],READY);
    await run.press("save");await run.answer();
    shows("it stands, saved",[SAVED]);
    await run.poll();await run.answer();
    Object.assign(run.server,{pid:7,startedAt:1});run.holds=true;
    await run.poll();await run.answer();
    shows("started: it runs what was saved");
  }
  // The review of !1224, F1. A start reads the saved settings before its first phase: what is saved from then on waits for the next start. There may be
  // no process yet (its files are looked for and copied), or one that is not ready (an engine that copies and reads its model itself).
  for(const [phase,process] of [["resolving"],["downloading"],["loading"],["starting",4300],["downloading",4300],["loading",4300]]){
    const run=await saved(null), step=words=>`${phase}${process?" in a process":""}: ${words}`;
    /** The board's next record of it, as the page reads its phase. The machine's memory did not move: only another process has its plan counted anew. */
    const record=async (now,pid=null,startedAt=null)=>{
      Object.assign(run.server,run.record,{phase:now,pid,startedAt});
      run.holds=MachineMap.holds(now);
      run.mount();await tick();await run.answer();
    };
    const apply=async ()=>{await run.press("save");await run.answer();await run.poll();await run.answer();};
    await run.answer();
    await record("stopped");
    await record(phase,process??null,process?1000:500);
    await run.change("29");
    shows(step("a change"),[RESTART],READY);
    await apply();
    shows(step("saved"),[LATER]);
    await record("running",4300,1000);
    shows(step("the start is over, and its process runs what it was started with"),[LATER]);
    await run.change("30");
    shows(step("the number the process runs with waits for nothing"),[],READY);
    run.type("3");
    shows(step("another figure over it"),[say("trainUnchecked"),RESTART],WAITS);
    await run.enter();
    shows(step("and its plan on its way"),[say("trainWeighing"),RESTART],WAITS);
    await run.answer();
    await run.change("30");
    const hand=run.train.carry(run.id,"wave");hand.hover("1");hand.drop();
    shows(step("a wagon moved over it, its plan on its way"),[say("trainWeighing"),RESTART],WAITS);
    await run.press("cancel");await run.answer();
    await run.change("30");
    await run.press("save");
    shows(step("being saved"),[say("trainSaving")],[["Discard",false],["Apply",false]]);
    await run.answer();await run.poll();await run.answer();
    shows(step("and is saved"),[SAVED]);
    await run.change("29");
    shows(step("another number waits again"),[RESTART],READY);
    await apply();
    shows(step("and is saved"),[LATER]);
    await record("stopped");
    shows(step("stopped"),[]);
    await record("resolving",null,2000);
    shows(step("started again: it runs what was saved"),[]);
    await run.change("30");
    await apply();
    shows(step("what the process before ran is nothing to this start"),[LATER]);
    await record("running",4400,2300);
    shows(step("nor to its process"),[LATER]);
    await record("error");
    await record("downloading",null,2400);
    shows(step("the next start after a failure runs what was saved"),[]);
  }
  {
    // The poll may read the save back before the save is answered, and a board that cannot be read after it refuses nothing.
    const run=await saved({pid:5});
    await run.answer();
    await run.change("24");
    await run.press("save");
    run.board=()=>Promise.reject(new Error("no board"));
    run.record={slotConfig:run.asked.at(-1).config,slotValues:run.asked.at(-1).values,engineId:"E1"};
    await run.poll();
    shows("read before the answer",[say("trainSaving"),RESTART],[["Discard",false],["Apply",false]]);
    await run.answer();
    shows("answered",[LATER]);
    assert.match(panel.innerHTML,/data-wagon="wave"/);
    await run.change("20");
    shows("the immediate edit waits for the updated plan",[say("trainWeighing"),RESTART],WAITS);
    await run.answer();
    shows("a change made at once is not thrown away",[RESTART],READY);
  }
  {
    // A switch before the board answers must not cancel a save, redirect it, or hide a refusal.
    for(const outcome of ["ok","busy","changed","offline"]){
      const run=await saved({pid:6});
      await run.answer();await run.change("24");
      const {id}=run, warnings=[];
      run.train.warn=words=>warnings.push(words);
      let done;
      run.board=()=>new Promise((yes,no)=>{done=()=>outcome==="offline"?no({error:"offline"}):yes();});
      await run.press("save");
      run.id="other";run.mount();await run.answer();
      run.others=[{cellId:id,...run.server,...(outcome==="changed"?{slotValues:{keep:"9"}}:{})}];
      done();run.board=null;await tick();
      const writes=run.asked.filter(body=>Object.hasOwn(body,"cacheModels"));
      assert.deepEqual(writes.map(body=>[body.cellId,body.values.wave.value]),["ok","busy"].includes(outcome)?[[id,"24"]]:[],outcome);
      await run.answer(outcome==="busy"?"busy":undefined);
      shows("no save on the other assembly");
      if(outcome!=="ok"){
        assert.deepEqual(warnings,["demo · "+(outcome==="changed"?say("rackChanged"):outcome)]);
        run.id=id;run.mount();await run.answer();await run.answer();
        assert.equal(run.train.draft.train.values.wave.value,"24");
        await run.press("cancel");await run.answer();
        run.id="other";run.mount();await run.answer();
        run.id=id;run.mount();await run.answer();await run.answer();
        assert.equal(run.train.draft,null,"a discarded edit does not return");
      }
    }
  }
  {
    // The person has come back before the answer, so there is no later mount to restore the refused edit.
    for(const reading of [true,false]){
      const run=await saved({pid:6119});await run.answer();await run.change("24");
      const {id}=run,warnings=[];
      run.train.warn=words=>warnings.push(words);
      let land;
      if(reading) run.board=()=>new Promise(resolve=>{land=resolve;});
      await run.press("save");
      const reject=reading?null:run.waiting.shift();
      run.id="other";run.mount();await run.answer();
      run.id=id;run.mount();await run.answer();
      if(reading){run.board=null;land();await tick();await run.answer("busy");}
      else {reject("busy");await tick();}
      await run.answer();await run.answer();
      assert.deepEqual(warnings,["demo · busy"],"the refusal names the build even after a quick return");
      assert.equal(run.train.draft?.train.values.wave.value,"24","the edit is already back on the screen");
    }
  }
  {
    // A save answered while the person looks at another assembly.
    const run=await saved({pid:6});
    await run.answer();
    await run.change("24");
    await run.press("save");
    const {id}=run;
    run.id="elsewhere";run.mount();await tick();
    await run.answer();
    shows("another assembly",[],[]);
    run.id=id;run.mount();await tick();
    shows("back, its plan not counted yet",[LATER]);
  }
  // Enter checks a number in the lane its part stands in. A part with no lane yet, or in one that takes no number, wants a lane first.
  for(const loose of [true,false]){
    const run=await saved({pid:9,...(loose?{slotValues:{}}:{})});
    await run.answer();
    const move=async lane=>{const hand=run.train.carry(run.id,"wave");hand.hover(lane);hand.drop();await run.answer();};
    if(!loose) await move("1");
    run.type("24");
    shows("Enter has no lane to check it in",[say("trainUnplaced"),RESTART],WAITS);
    const asked=run.asked.length;
    await run.enter();
    assert.equal(run.asked.length,asked,"Enter asks nothing");
    shows("and is not offered",[say("trainUnplaced"),RESTART],WAITS);
    await move("ram");
    shows("the lane takes the number",[RESTART],READY);
    assert.deepEqual(run.asked.at(-1).placement,{kind:"part",place:"ram",aliasId:"wave",value:"24"});
    run.type("25");
    shows("and Enter checks the next one",[say("trainUnchecked"),RESTART],WAITS);
    panel.oninput({target:{dataset:{trainValue:"other"},value:"5",hasAttribute:()=>false}});
    shows("of two numbers the one Enter checks comes first",[say("trainUnchecked"),RESTART],WAITS);
  }
  {
    // A wagon in hand moves no button. Let go, it asks; let go nowhere, it does not.
    const run=await saved({pid:8});
    await run.answer();
    const wagon=()=>run.train.carry(run.id,"wave");
    let hand=wagon();
    hand.hover("1");shows("over a lane",[],[]);
    await run.answer();shows("weighed there",[],[]);
    hand.hover("shelf:cache");shows("over a lane that takes no part",[],[],{alert:[true,false]});
    hand.abort();shows("let go with Escape",[],[],{note:HELP});
    hand=wagon();hand.hover("shelf:cache");hand.drop();
    shows("dropped where it may not lie",["no reading from the disk"],WAITS,{alert:[false,true]});
    hand=wagon();hand.hover("1");
    shows("taken again: the buttons stand",[RESTART],WAITS);
    hand.hover("");hand.drop();
    shows("dropped nowhere",[],[]);
    hand=wagon();hand.hover("1");hand.drop();
    shows("dropped before the answer",[say("trainWeighing"),RESTART],WAITS);
    await run.answer("no layers there");
    shows("and refused",["no layers there"],WAITS);
    await run.press("cancel");await run.answer();
    hand=wagon();hand.hover("1");await run.answer();hand.drop();
    shows("dropped on its answer",[RESTART],READY);
    hand=wagon();hand.hover("shelf:cache");
    shows("a change under a wagon in hand",[RESTART],READY);
    hand.abort();
    shows("and after it",[RESTART],READY);
  }
  // #750. «−» and «+» beside the number of a part that has a unit. The controller has one word for a unit, «ГиБ», in every language of the page.
  {
    const buttons=()=>[...panel.innerHTML.matchAll(/<button([^>]*data-train-adjust="wave\/[^>]*)>/g)].map(([,attrs])=>{
      const attr=name=>attrs.match(new RegExp(`(?:^|\\s)${name}="([^"]*)"`))?.[1]??"";
      return [attr("aria-label"),attr("title"),attr("aria-disabled")!=="true"];
    });
    const BOTH=[["Decrease","",true],["Increase","",true]];
    const field=()=>{
      const [,value,placeholder]=panel.innerHTML.match(/data-train-value="wave"[^>]*? value="([^"]*)"[^>]*? placeholder="([^"]*)"/);
      return {value,placeholder,dataset:{trainValue:"wave"},focus(){this.focused=true;}};
    };
    const number=()=>field().value||field().placeholder;
    const press=by=>{
      const input=field(), button={dataset:{trainAdjust:`wave/${by}`},value:String(by),isConnected:true,parentElement:{querySelector:()=>input}};
      panel.onclick({target:{closest:selector=>selector==="[data-train-adjust]"?button:null}});
      return input;
    };
    const values=run=>run.asked.filter(body=>body.placement).map(body=>body.placement.value);
    const wide=template=>[{id:"wave",name:"Experts",template:{type:"number",...template},commands:{E1:{places:{ram:["--experts","{v}"]}}}}];
    {
      const run=await saved({pid:20});
      await run.answer();
      assert.deepEqual([buttons(),number()],[BOTH,"30"]);
      assert.match(panel.innerHTML,/placeholder="30">GiB<button/,"the unit in the reader's language");
      // Five presses one after another: a press counts from the number the person has, whether the answer to the one before is here or not.
      for(const shown of ["31","32","33","34","35"]){press(1);assert.equal(number(),shown);}
      await tick();
      assert.deepEqual(values(run),["31","32","33","34","35"]);
      await run.answer();
      shows("five presses, then the answers",[RESTART],READY);
      assert.equal(run.train.draft.train.values.wave.value,"35");
      for(const shown of ["34","33"]){press(-1);await run.answer();assert.equal(number(),shown);}
      shows("a press and its answer, twice",[RESTART],READY);
      await run.press("cancel");await run.answer();
      shows("discarded",[],[],{note:HELP});
      assert.deepEqual([buttons(),number()],[BOTH,"30"]);
      press(1);press(-1);await tick();await run.answer();
      shows("there and back: nothing to apply",[]);
      assert.equal(number(),"30");
    }
    for(const [template,from,presses] of [
      [{integer:true,min:1,max:32},"30",[[1,"31",BOTH],[1,"32",[BOTH[0],["Increase · "+say("rackStepMax",{n:"32\u00a0GiB"}),say("rackStepMax",{n:"32\u00a0GiB"}),false]]],[1,"32"],[-1,"31",BOTH]]],
      [{integer:true,min:1,max:32},"2",[[-1,"1",[["Decrease · "+say("rackStepMin",{n:"1\u00a0GiB"}),say("rackStepMin",{n:"1\u00a0GiB"}),false],BOTH[1]]],[-1,"1"],[1,"2",BOTH]]],
      [{min:.5,max:3},"1.3",[[-1,"0.5"],[1,"1.5",BOTH],[1,"2.5"],[1,"3"]]],
      [{min:0},"1.1",[[-1,"0.1"],[-1,"0"],[-1,"0"],[1,"1"]]],
      // The bounds were narrowed after the number was saved: the way back is open.
      [{integer:true,min:1,max:16},"30",[[1,"30"],[-1,"16",[BOTH[0],["Increase · "+say("rackStepMax",{n:"16\u00a0GiB"}),say("rackStepMax",{n:"16\u00a0GiB"}),false]]]]],
    ]){
      const run=await saved({pid:21,slotValues:{wave:from}});
      run.aliases=wide(template);run.mount();await tick();
      await run.answer();
      let was=number(), asked=0;
      for(const [by,shown,seen] of presses){
        press(by);await tick();
        if(shown!==was) asked++;
        assert.deepEqual([number(),values(run).length],[shown,asked],`${JSON.stringify(template)} from ${from}: ${by}`);
        if(seen) assert.deepEqual(buttons(),seen,`${JSON.stringify(template)} at ${shown}`);
        await run.answer();
        if(seen) assert.deepEqual(buttons(),seen,`${JSON.stringify(template)} at ${shown}, weighed`);
        was=shown;
      }
    }
    {
      // A press made while «Apply» waits for a new plan is a new change, and nothing is saved by itself. One made while the save is on its way changes nothing.
      const run=await saved({pid:26});
      await run.answer();
      press(1);await tick();await run.answer();
      run.free++;run.mount();await tick();
      await run.press("save");press(1);await tick();
      await run.answer();await run.answer();
      assert.deepEqual([number(),run.record],["32",undefined],"a press after «Apply»");
      shows("pressed while «Apply» waited",[RESTART],READY);
      await run.press("save");await tick();
      const asked=run.asked.length;
      assert.deepEqual([press(1).focused,number(),run.asked.length],[true,"32",asked],"a press during the save");
      await run.answer();
      assert.equal(run.record.slotValues.wave.value,"32");
    }
    {
      // No number yet: the press puts the caret in the field.
      const run=await saved({pid:22,slotValues:{}});
      await run.answer();
      assert.equal(press(1).focused,true);
      assert.deepEqual([buttons(),values(run)],[BOTH,[]]);
      // No unit: a number has no step of its own.
      run.train.write=async body=>({...structuredClone(answer),parts:[{kind:"part",aliasId:"wave",name:"Experts",part:{},now:{place:"ram"},places:[{place:"ram",may:true,takesValue:true}]}]});
      run.free++;run.mount();await tick();await tick();
      assert.deepEqual(buttons(),[]);
      assert.match(panel.innerHTML,/data-train-value="wave"/);
    }
    // Another hand saves the assembly — an agent, another tab, the settings under the train — while a change made here is not applied. The change stays: it is
    // weighed anew over what is saved now, and «Apply» writes it alone.
    {
      const theirs=async (run,values,config={})=>{
        run.record={slotConfig:{...run.server.slotConfig,...config},slotValues:{...run.server.slotValues,...values},engineId:run.server.engineId};
        await run.poll();
      };
      const ram=value=>({place:"ram",value});
      const lies=run=>run.train.draft?.train.values;
      const applied=async run=>{await run.press("save");return run.asked.at(-1);};
      {
        const run=await saved({pid:23});
        await run.answer();
        press(1);await tick();await run.answer();
        await theirs(run,{keep:"7"},{window:"9216"});
        await run.answer();
        assert.equal(number(),"31","the number pressed is there with the first plan of the new record");
        shows("and is weighed over it",[say("trainWeighing"),RESTART],WAITS);
        await run.answer();
        shows("weighed",[RESTART],READY);
        assert.match(column().note,new RegExp(say("rackChanged").slice(0,12)),"the plan is not the one the person saw");
        assert.deepEqual(lies(run),{keep:"7",wave:ram("31")});
        const {values,config}=await applied(run);
        assert.deepEqual([values,config.window],[{keep:"7",wave:ram("31")},"9216"],"«Apply» writes the change over what is saved now");
        await run.answer();await run.poll();await run.answer();
        shows("saved",[LATER]);
      }
      {
        // Their record overtook the reply to a completed drop, not a hover.
        for(const dropped of [true,false]){
          const run=await saved({pid:24});
          await run.answer();
          const hand=run.train.carry(run.id,"wave");hand.hover("1");
          if(dropped) hand.drop();
          await theirs(run,{keep:"9"});
          await run.answer();await run.answer();
          assert.deepEqual(lies(run),dropped?{wave:{place:"card",card:1,value:"30"},keep:"9"}:undefined,"only a finished gesture survives");
        }
      }
      {
        // A wagon moved, then a number of another part, then another wagon: all of it stays, and their number of a part this hand did not touch.
        const run=await saved({pid:24,slotConfig:{source:"synthetic",trainLayout:{projector:0}},slotValues:{wave:"30",tide:"4",reef:"5",keep:"1"}});
        run.parts={wave:"Experts",tide:"Tide",reef:"Reef"};
        await run.answer();
        const move=async (id,lane)=>{const hand=run.train.carry(run.id,id);hand.hover(lane);hand.drop();await run.answer();};
        run.free++;run.mount();await tick();await run.answer();
        await move("tide","1");
        press(1);await tick();await run.answer();
        await theirs(run,{keep:"7",reef:"6"},{trainLayout:{projector:1}});
        await run.answer();await run.answer();
        shows("a wagon and a number",[RESTART],READY);
        assert.deepEqual(lies(run),{keep:"7",reef:"6",wave:ram("31"),tide:{place:"card",card:1,value:"4"}});
        assert.deepEqual(run.train.draft.train.config.trainLayout,{projector:1});
        await run.press("cancel");await run.answer();
        shows("discarded: what is saved now",[],[]);
        assert.deepEqual([number(),run.train.current.train.values.reef],["30","6"]);
      }
      {
        // The same number: theirs is what «Discard» brings; saved as it is typed here, it leaves nothing to apply.
        const run=await saved({pid:25});
        await run.answer();
        press(1);await tick();await run.answer();
        await theirs(run,{wave:ram("28")});await run.answer();await run.answer();
        shows("their 28, this 31",[RESTART],READY);
        assert.equal(number(),"31");
        await theirs(run,{wave:ram("31")});await run.answer();await run.answer();
        shows("they saved 31",[],[]);
        assert.equal(number(),"31");
        press(1);await tick();await run.answer();
        await theirs(run,{wave:ram("20")});await run.answer();await run.answer();
        await run.press("cancel");await run.answer();
        assert.equal(number(),"20");
      }
      {
        // Typed and not checked it stays so. Asked about and not answered, or refused, it is asked about anew.
        const run=await saved({pid:26});
        await run.answer();
        run.type("24");
        await theirs(run,{keep:"2"});await run.answer();
        shows("typed",[say("trainUnchecked"),RESTART],WAITS);
        assert.equal(number(),"24");
        await run.enter();
        await theirs(run,{keep:"3"});await run.answer();
        shows("asked about when they saved",[say("trainWeighing"),RESTART],WAITS);
        await run.answer("no room for it");
        shows("refused",["no room for it"],WAITS);
        await theirs(run,{keep:"4"});await run.answer();await run.answer();
        shows("there is room now",[RESTART],READY);
        assert.deepEqual(lies(run),{keep:"4",wave:ram("24")});
        // «Discard» while it is weighed anew: it does not come back.
        await theirs(run,{keep:"5"});await run.answer();
        await run.press("cancel");await run.answer();await run.answer();
        shows("discarded meanwhile",[],[]);
        assert.equal(number(),"30");
        // … or while the machine's memory, which moved under the first plan, is read once more.
        press(1);await tick();await run.answer();
        await theirs(run,{keep:"9"});await run.poll();await run.answer();
        assert.deepEqual([number(),run.waiting.length],["31",1]);
        await run.press("cancel");await run.answer();await run.answer();
        shows("discarded before it was weighed",[],[]);
        assert.equal(number(),"30");
        // They save twice before the first plan is here.
        press(1);await tick();await run.answer();
        await theirs(run,{keep:"6"});await theirs(run,{keep:"8"});await run.answer();await run.answer();
        assert.equal(number(),"31");
        assert.equal(run.train.initial.values.keep,"8");
        // Another assembly begins with nothing typed.
        const {id}=run;
        run.id="elsewhere";run.mount();await tick();await run.answer();
        shows("another assembly",[],[]);
        assert.equal(number(),"30");
        run.id=id;run.mount();await tick();await run.answer();
        assert.equal(number(),"30");
      }
      const saves=(run,from)=>run.asked.slice(from).filter(body=>Object.hasOwn(body,"cacheModels"));
      {
        // «Apply» reads the board before it writes. Somebody else saved since the last reading: their number is not written over, and the plan of both waits for
        // another press.
        const run=await saved({pid:27});
        await run.answer();
        press(1);await tick();await run.answer();
        const asked=run.asked.length;
        run.board=()=>{run.board=null;return theirs(run,{keep:"7"});};
        await run.press("save");
        assert.deepEqual(saves(run,asked),[],"nothing is written over a record that is not the one weighed");
        await run.answer();await run.answer();
        shows("weighed over their record",[RESTART],READY);
        assert.match(column().note,new RegExp(say("rackChanged").slice(0,12)));
        await run.press("save");
        assert.deepEqual(saves(run,asked).map(body=>body.values),[{keep:"7",wave:ram("31")}]);
        await run.answer();
        shows("saved",[LATER]);
      }
      for(const aside of [false,true]){
        // #787: they save after that reading and before this save lands. The controller writes nothing over a record that is not the one this change was made over.
        const run=await saved({pid:271});
        await run.answer();
        press(1);await tick();await run.answer();
        const asked=run.asked.length, {id}=run, warnings=[];
        run.train.warn=words=>warnings.push(words);
        await run.press("save");
        assert.deepEqual(saves(run,asked).map(body=>body.read.values),[{wave:"30"}],"the record the change was made over goes with it");
        const refuse=run.waiting.shift();                                  // the save itself: the plan of another assembly may be asked beside it
        if(aside){run.id="elsewhere";run.mount();await tick();}
        else run.board=()=>{run.board=null;return theirs(run,{keep:"7"});};
        refuse({data:{key:"buildChangedMeanwhile",params:{fields:"keep"},error:"changed"}});await tick();
        if(aside){
          assert.deepEqual(warnings,["demo · "+say("rackChanged")],"said over the other assembly");
          continue;
        }
        await run.answer();await run.answer();
        shows("their record is read, and the change is laid over it",[RESTART],READY);
        assert.match(column().note,new RegExp(say("rackChanged").slice(0,12)));
        await run.press("save");
        assert.deepEqual(saves(run,asked).slice(1).map(body=>[body.values,body.read.values]),[[{keep:"7",wave:ram("31")},{keep:"7",wave:"30"}]]);
        await run.answer();
        shows("saved",[LATER]);
        assert.equal(run.id,id);
      }
      {
        // The same, and the board cannot be read after the refusal: it is said, nothing is lost, and the next reading brings their record.
        const run=await saved({pid:272});
        await run.answer();
        press(1);await tick();await run.answer();
        await run.press("save");
        run.board=()=>Promise.reject(new Error("no board"));
        await run.answer({data:{key:"buildChangedMeanwhile",params:{fields:"keep"},error:"changed"}});
        shows("refused",[say("rackChanged")],WAITS);
        assert.equal(number(),"31");
        run.board=null;
        await theirs(run,{keep:"7"});await run.answer();await run.answer();
        shows("their record is here",[RESTART],READY);
        assert.deepEqual(lies(run),{keep:"7",wave:ram("31")});
      }
      for(const [pid,when] of [[273,"with the answer"],[274,"before the answer"],[275,"after a board that was not read"]]){
        // #793: they save right after this save, and the next number is typed here meanwhile. The first record read then is theirs: the number is laid over it, and
        // the next «Apply» does not put their word back.
        const run=await saved({pid});
        await run.answer();
        press(1);await tick();await run.answer();
        const asked=run.asked.length;
        await run.press("save");
        run.type("33");
        // What this save left, with their word over it.
        const over=()=>{Object.assign(run.server,run.record||{slotValues:{wave:ram("31")}});run.record=null;return theirs(run,{keep:"7"});};
        if(when==="before the answer"){await over();shows("their record waits for the answer",[say("trainSaving"),RESTART],[["Discard",false],["Apply",false]]);assert.equal(run.train.inputs.wave,"33");}
        run.board=()=>{run.board=null;return when==="after a board that was not read"?Promise.reject(new Error("no board")):over();};
        await run.answer();
        if(when==="after a board that was not read") await over();
        while(run.waiting.length) await run.answer();
        assert.equal(number(),"33",when);
        await run.enter();
        while(run.waiting.length) await run.answer();
        shows(when,[RESTART],READY);
        assert.deepEqual(lies(run),{keep:"7",wave:ram("33")},when);
        await run.press("save");
        assert.deepEqual(saves(run,asked).slice(1).map(body=>[body.values,body.read.values]),[[{keep:"7",wave:ram("33")},{keep:"7",wave:ram("31")}]],when);
        await run.answer();
        while(run.waiting.length) await run.answer();
        shows("saved",[LATER]);
      }
      for(const [pid,how] of [[276,"as it was sent"],[277,"with a word dropped"],[278,"by a controller that does not say what it keeps"]]){
        // The record of this very save is no change of anybody: the wagons stay as they are, and a number typed meanwhile is laid over it, with no word of a change.
        const run=await saved({pid,slotConfig:{source:"synthetic",odd:"1"}});
        if(how==="with a word dropped") run.keeps=body=>{const {odd,...config}=body.config;return {...body,config};};
        run.unsaid=how==="by a controller that does not say what it keeps";
        await run.answer();
        press(1);await tick();await run.answer();
        await run.press("save");
        run.type("33");
        run.board=()=>{run.board=null;return run.poll();};
        await run.answer();
        assert.equal(run.train.mine,null,how+": nobody else saved");
        while(run.waiting.length) await run.answer();
        assert.equal(number(),"33",how);
        await run.enter();
        while(run.waiting.length) await run.answer();
        shows(how,[RESTART],READY);
        assert.doesNotMatch(column().note,new RegExp(say("rackChanged").slice(0,12)),how);
        assert.equal(run.train.initial.config.odd,how==="with a word dropped"?undefined:"1");
      }
      {
        // Nothing is typed meanwhile, and their record keeps no values: it is shown as it is, and there is nothing to apply.
        const run=await saved({pid:279});
        await run.answer();
        press(1);await tick();await run.answer();
        await run.press("save");
        run.board=()=>{run.board=null;run.record={slotConfig:run.server.slotConfig,slotValues:{wave:"12"},engineId:run.server.engineId};return run.poll();};
        await run.answer();
        while(run.waiting.length) await run.answer();
        assert.equal(number(),"12");
        shows("their record",[LATER]);
      }
      {
        // A text field has the keyboard, and the page waits with its drawing until it leaves (topology-render.js). The record does not wait with it: what the board
        // holds after its reading is what «Apply» answers to, before the save and after it.
        const run=await saved({pid:29});
        await run.answer();
        press(1);await tick();await run.answer();
        const asked=run.asked.length;
        run.board=()=>{run.server.slotValues={...run.server.slotValues,keep:"7"};};
        await run.press("save");
        assert.deepEqual(saves(run,asked),[],"their record is on the page and is not drawn yet");
        await run.answer();await run.answer();
        shows("weighed over the record nobody has drawn",[RESTART],READY);
        assert.match(column().note,new RegExp(say("rackChanged").slice(0,12)));
        run.board=()=>{Object.assign(run.server,run.record);};
        await run.press("save");await run.answer();await run.answer();
        shows("saved, and not drawn",[LATER]);
        press(1);await tick();await run.answer();
        shows("the next change",[RESTART],READY);
        await run.press("save");await run.answer();
        assert.deepEqual(saves(run,asked).map(body=>body.values),[{keep:"7",wave:ram("31")},{keep:"7",wave:ram("32")}]);
        await run.poll();await run.answer();
        shows("drawn at last",[LATER]);
        // The board has the assembly no more: the controller is asked to save it, and says so.
        press(1);await tick();await run.answer();await run.answer();
        const {id}=run, before=run.asked.length;
        run.board=()=>{run.id="another";};
        await run.press("save");
        run.id=id;
        assert.equal(saves(run,before).length,1);
        await run.answer("no such assembly");
        shows("no such assembly",["no such assembly"],WAITS);
      }
      {
        // Their record comes twice, or its plan is refused once, before the change is laid over it: a wagon moved and a number typed are not lost. The wagons stand as
        // they were while the plan is on its way, and a press on them counts from nothing.
        const run=await saved({pid:30,slotConfig:{source:"synthetic"},slotValues:{wave:"30",tide:"4",keep:"1"}});
        run.parts={wave:"Experts",tide:"Tide"};
        await run.answer();
        run.free++;run.mount();await tick();await run.answer();
        const hand=run.train.carry(run.id,"tide");hand.hover("1");hand.drop();await run.answer();
        run.type("24");
        const stood=panel.innerHTML.match(/<div class="train-wagons">.*?<div class="train-controls"/s)[0];
        const stands=why=>assert.ok(panel.innerHTML.includes(stood),why);
        await theirs(run,{keep:"5"});
        stands("their first record");
        const asked=run.asked.length;
        press(1);await tick();
        assert.deepEqual([run.asked.length,number()],[asked,"24"],"a press while the plan is on its way");
        run.type("25");
        await theirs(run,{keep:"6"});
        stands("their second record");
        await run.answer("the machine is busy");
        shows("the plan of their record is refused",["the machine is busy"],[["Discard",true],["Try again",true]]);
        await run.press("retry");await run.answer();await run.answer();
        shows("asked again",[say("trainUnchecked"),RESTART],WAITS);
        assert.deepEqual([number(),lies(run)],["25",{keep:"6",wave:"30",tide:{place:"card",card:1,value:"4"}}]);
        // Each of the next records comes while the change is being laid over the one before.
        for(const keep of ["7","8","9"]){await theirs(run,{keep});await run.answer();}
        await run.answer();
        assert.deepEqual([number(),lies(run)],["25",{keep:"9",wave:"30",tide:{place:"card",card:1,value:"4"}}]);
        // «Discard» while the change is laid over their record: the next record does not bring it back.
        await theirs(run,{keep:"10"});await run.answer();
        await run.press("cancel");
        await theirs(run,{keep:"11"});await run.answer();await run.answer();
        shows("discarded",[],[]);
        assert.deepEqual([number(),run.train.current.train.values.tide],["30","4"]);
      }
      {
        // The board cannot be read: nothing is written, the change stays, and the button asks again.
        const run=await saved({pid:28});
        await run.answer();
        press(1);await tick();await run.answer();
        const asked=run.asked.length;
        run.board=()=>new Promise((ok,no)=>{run.unread=()=>no({error:"no answer from the board"});});
        await run.press("save");
        shows("the board is read",[say("trainSaving"),RESTART],[["Discard",false],["Apply",false]]);
        run.unread();await tick();
        shows("it is not",["no answer from the board"],[["Discard",true],["Try again",true]]);
        assert.deepEqual([number(),saves(run,asked)],["31",[]]);
        run.board=null;
        await run.press("retry");await run.answer();
        shows("the plan is here again",[RESTART],READY);
        await run.press("save");
        assert.deepEqual(saves(run,asked).map(body=>body.values),[{wave:ram("31")}]);
        await run.answer();
        // Saved, and the board cannot be read after it. The machine's memory moved meanwhile: the plan asked anew is of what was saved.
        await run.poll();await run.answer();
        press(1);await tick();await run.answer();
        await run.press("save");
        run.free++;run.mount();
        run.board=()=>Promise.reject({error:"no answer from the board"});
        await run.answer();
        assert.deepEqual(run.asked.at(-1).values,{wave:ram("32")});
        await run.answer();
        assert.equal(number(),"32");
        run.board=null;await run.poll();await run.answer();
        shows("read at last",[LATER]);
        // The previous assembly is absent from the new board. Its record cannot be checked.
        press(1);await tick();await run.answer();
        const before=run.asked.length;
        const warnings=[];run.train.warn=words=>warnings.push(words);
        run.board=()=>new Promise(ok=>{run.read=ok;});
        await run.press("save");
        run.id="elsewhere";run.mount();await tick();
        run.read();await tick();await run.answer();
        assert.deepEqual(warnings,["demo · "+say("rackChanged")]);
        assert.deepEqual(saves(run,before),[]);
        shows("the other assembly",[],[]);
      }
    }
  }
}
// #704. «Apply» of a new assembly: its wagons stay on the screen, and its new basis is asked for exactly as a page opened on it asks.
{
  const {PlannedBuild}=await import("../static/js/build-values.js");
  for(const moves of [false,true]){
    const plan=new MachinePlan(), host=structuredClone(node), asked=[], seen=[];
    host.servers=[{cellId:"c22100",pid:21,phase:"running"}];
    const launch={host:"box",name:"fresh",engineId:"E1",file:"x",values:{wave:"30"}};
    const builder={constructor:{KEY:"new"},assembly:{fixed:true,current:{}},trainLaunch:()=>launch,plan,admin:()=>true,trainNode:()=>host,
      drawn:{},aliasesRead:()=>({}),redraw(){owner.mountBuild(this,root);seen.push(panel.innerHTML.includes('data-wagon="wave"'));}};
    const config=async()=>({build:new PlannedBuild({config:{file:"x"},values:launch.values,engineId:"E1"})});
    const write=to=>async(path,body)=>{
      to.push(body);
      const card=body.placement?.cards?.[0]??body.config.card??0, value=body.placement?.value;
      return {parts:[{kind:"part",aliasId:"wave",name:"Experts",part:{unit:"ГиБ"},bytes:G,now:{place:"ram"},places:[{place:"ram",may:true,takesValue:true}]}],
        train:{config:{...body.config,card,trainLayout:{}},values:{...body.values,...(value?{wave:{place:"ram",value}}:{})},engineId:"E1",changes:[],
          layout:{cards:[card],primary:card,modes:[]},ramShortGiB:0,memory:{ramWeightsBytes:G,cards:[{card,totalBytes:G,freeMiB:4096,shortGiB:0}]}}};
    };
    const owner=new MachineTrain({config,write:write(asked)});
    const settle=()=>new Promise(done=>setImmediate(done));
    plan.set("new",{fields:{}},{target:"0",evict:["c22100"]});
    builder.redraw();await settle();
    assert.deepEqual(asked.at(-1).evict,[{cellId:"c22100",pid:21}]);
    if(moves) await owner.act("main","1");
    else await owner.preview({kind:"part",aliasId:"wave",place:"ram",value:"24"});
    seen.length=0;
    const applied=owner.act("save");
    assert.equal(owner.ready(plan),false,"nothing starts before the new basis is weighed");
    await applied;
    await settle();
    assert.ok(seen.length && seen.every(Boolean),"the wagons went off the screen");
    assert.ok(owner.ready(plan));
    const opened=[];
    await new MachineTrain({config,write:write(opened)}).mountBuild(builder,root);
    await settle();
    assert.deepEqual(asked.at(-1),opened[0],"the question of a page opened on the applied plan");
    assert.equal(!!asked.at(-1).evict,!moves,"another card stops nobody");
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
