#!/usr/bin/env python3
"""The machines' engines on /engines (the owner, 2026-11-17: the block moved here from the machine page's middle column), since
variant А of the page (issue #227, the owner's choice of 2026-11-21) the card's «Machines and versions» tab, drawn for the engine the
card shows. MachineEngines reads the picture the board reads (the controller's state is the page's to read), draws a section per
machine with that engine's part of the board's own drawing (topology-nodes.js nodeCaravanStripHtml for llama.cpp — without the board's ⇪,
the build panel's «Update…» being the one update button there, issue #309 —, nodeEngineGroupsHtml
for an engine next to the cells, the engine strip of the runtime the scout installed apart for PrismML — its release and archive, never
its --version output), says so of an engine no report says, keeps the tab live the board's way (structure redraws and is
told to the page, memory patched in place), and hands the block's controls to the board's handlers told to draw and read here. Value
cases on the real modules with a disposable fake DOM; the board's graph imports under _js_globals.mjs (its MutationObserver and CSS
stubs)."""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class MachineEnginesPins:
    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
const en=(await import('../static/js/i18n/en.js')).default;
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>String(en[key]||key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`),
 'dialogs.appConfirm':async()=>true,
 'dialogs.appConfirmTyped':async()=>true
};
globalThis.__fields={toast:{textContent:'',classList:{add(){},remove(){}}}};
const st=await import('../static/js/state.js');
const {MachineEngines}=await import('../static/js/machine-engines.js');
const rc=await import('../static/js/remote-cells.js');

const RUNNERS=[{id:'llama-server',labelKey:'runnerLlama',icon:'🦙'},
 {id:'ollama',engineCell:true,labelKey:'engineOllama',icon:'🟠'}];
st.setState({config:{},runners:RUNNERS,artifacts:[],models:[],paths:{}});
const ENG=(o={})=>({kind:'ollama',label:'Ollama',port:11434,state:'ok',version:'0.12.1',ramBytes:2*1024**3,
 controls:['stop','unload'],models:[{name:'qwen3:8b',loaded:true},{name:'qwen2.5:0.5b',loaded:false}],...o});
const esc=(s)=>s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
const NODE=(o={})=>({id:'h1',name:'Box A',role:'host',online:true,platform:'linux',ip:'10.0.0.5',llamaBinaryVersion:'b8000',
 cpu:{ram:{totalGb:64,usedGb:8}},gpus:[{index:0,name:'RTX',memoryTotalMiB:24576,memoryUsedMiB:2000}],
 servers:[],engines:[ENG()],...o});
const TOP=(nodes=[NODE()])=>({nodes,proxies:[],clients:[],routers:[],assignments:{},time:1700000000,stateVersion:'v1'});

// A disposable DOM over the drawn string: querySelector understands the block's own selectors
// ([data-t="…"][data-t-id="…"], a bare [data-live-…]); a found leaf's textContent reads and writes
// the text between its tags, so a live patch is seen in the string itself.
const findTag=(html,sel)=>{
 const pairs=[...sel.matchAll(/\[([a-z-]+)(?:="([^"]*)")?\]/g)].map(([,k,v])=>[k,v]);
 for(const m of html.matchAll(/<[a-z][^>]*>/g)){
  const attrs=Object.fromEntries([...m[0].matchAll(/([a-z-]+)="([^"]*)"/g)].map(([,k,v])=>[k,v]));
  const ok=pairs.every(([k,v])=>v===undefined?new RegExp(`(^|\\s)${k}(\\s|=|>|$)`).test(m[0]):attrs[k]===v);
  if(ok)return{tag:m[0],at:m.index};
 }
 return null;
};
const elAt=(root,at,tag)=>{
 const name=tag.match(/^<([a-z]+)/)[1];const start=at+tag.length;
 const end=()=>root.innerHTML.indexOf(`</${name}>`,start);
 return{
  querySelector(sel){const g=findTag(root.innerHTML.slice(at),sel);return g?elAt(root,at+g.at,g.tag):null;},
  get textContent(){return root.innerHTML.slice(start,end());},
  set textContent(v){const e=end();root.innerHTML=root.innerHTML.slice(0,start)+v+root.innerHTML.slice(e);}
 };
};
const mkRoot=()=>{
 const root={innerHTML:'',textContent:'',listeners:{},
  addEventListener(type,fn){(this.listeners[type]||=[]).push(fn);},
  querySelectorAll:()=>[],
  querySelector(sel){const f=findTag(this.innerHTML,sel);return f?elAt(this,f.at,f.tag):null;}};
 return root;
};
const doc={hidden:false,getElementById:()=>null};
const answers={};const asked=[];
const get=async(path,opts={})=>{
 asked.push({path,method:opts.method||'GET',body:opts.body===undefined?null:opts.body});
 const key=Object.prototype.hasOwnProperty.call(answers,path)?path:path.split('?')[0];
 const a=answers[key];if(a instanceof Error)throw a;return typeof a==='function'?a():a;
};
// The harness unrefs timers so a poll cannot hold a snapshot alive; a flush must hold it, so its handle is re-ref'd.
const flush=()=>new Promise((r)=>{const t=setTimeout(r,5);t.ref?.();});
const click=(root,btn,which)=>{
 const ev={target:{closest:(sel)=>sel===which?btn:null},stopPropagation(){}};
 root.listeners.click[0](ev);
};

// load: the picture (the controller's state is the page's, set above); a section per machine, the engine's part of the board's block in each.
answers['/api/topology']=TOP([NODE(),NODE({id:'h2',name:'Box B',engines:[],llamaBinaryVersion:''})]);
const root=mkRoot();
let moved=0;
const me=new MachineEngines({doc,get,host:root,panel:()=>root,moved:()=>{moved++;}});
assert.ok(me.show('ollama').startsWith('<div class="engines-machines" data-t="engines-machines" data-engines-machines data-t-state="reading"'),
  'the tab\'s frame says it reads, before the picture');
await me.load();me.stop();
assert.equal(me.state,'read');
assert.deepEqual(asked.map((a)=>a.path),['/api/topology'],'the picture alone: the state is the page\'s to read');
assert.equal(moved,1,'the page hears the picture came');
assert.ok(root.innerHTML.includes('data-t="engines-machine" data-t-id="h1" data-t-state="stands"'),'a section per machine, named by its id, saying whether it has the engine');
assert.ok(root.innerHTML.includes('data-t="engines-machine" data-t-id="h2" data-t-state="absent"'));
assert.ok(!root.innerHTML.includes('data-t="node-caravan"'),'negative: Ollama\'s tab draws no strip of llama.cpp');
assert.ok(root.innerHTML.includes('data-t="node-engine" data-t-id="h1:ollama:11434"'),'the engine strip, keyed as on the board');
assert.ok(root.innerHTML.includes('data-engine-serve="stop"'),'the lever');
assert.ok(root.innerHTML.includes('data-engine-act="unload"'),'the shelf\'s unload');
assert.ok(root.innerHTML.includes('data-engine-reserve="h1"'),'the shelf\'s reserve');
assert.ok(root.innerHTML.includes('RAM 2.0 GB'),'the engine\'s RAM as the board writes it');
assert.ok(root.innerHTML.includes(en.enginesMachineNotReported),'a machine without the engine says so, not an empty space');
assert.ok(root.innerHTML.includes('Box A')&&root.innerHTML.includes('Box B'),'each section names its machine');
assert.deepEqual([me.standing('ollama').count,me.standing('ollama').total],[1,2],'the one answer the list and the band read');
// llama.cpp: the caravan's strip of each build, and a machine with none says so.
me.show('llama-server');me.paint();
assert.ok(root.innerHTML.includes('data-t="node-caravan"'),'the caravan strip is the board\'s own');
assert.ok(root.innerHTML.includes('data-t="engines-machine" data-t-id="h1" data-t-state="stands"')&&root.innerHTML.includes(en.enginesMachineNoBuild),
  'a machine reporting no build says so');
assert.ok(!root.innerHTML.includes('data-t="node-engine"'),'negative: llama.cpp\'s tab draws no engine next to the cells');
// llama.cpp from its package (#229): a machine that holds a version of it whole says what its assemblies start on, and draws no panel of
// the build of before — its versions are the card's table's; a machine of the build of before alone keeps that build's panel, with the
// way to the package; a machine that holds versions and no build of before stands as well.
{
  const PKG=(use)=>({versions:['v1.1.0'],use,pin:'v1.1.0'});
  st.setTopology(TOP([NODE({enginePackages:{'llama-server':PKG({state:'pin',version:'v1.1.0',chosen:null})}}),
    NODE({id:'h2',name:'Box B',engines:[]}),NODE({id:'h3',name:'Box C',engines:[],llamaBinaryVersion:'',enginePackages:{'llama-server':PKG({state:'chosen',version:'v1.1.0',chosen:'v1.1.0'})}})]));
  me.show('llama-server');me.paint();
  const part=(id)=>{const at=root.innerHTML.indexOf(`data-t="engines-machine" data-t-id="${id}"`);return root.innerHTML.slice(at,root.innerHTML.indexOf('</section>',at));};
  assert.ok(part('h1').includes('data-t="engine-package" data-t-id="h1" data-t-state="pin"')&&part('h1').includes(esc(en.enginePackageTable)),
    'a machine its package holds says what its assemblies start on, and where its versions change');
  assert.ok(!part('h1').includes('data-t="llama-build-panel"')&&!part('h1').includes('data-llama-update'),
    'negative: no «Update…» or «Restore» of the build of before beside the package\'s versions');
  assert.ok(part('h2').includes('data-t="llama-build-panel"')&&part('h2').includes('data-t="llama-build-move"'),
    'a machine of the build of before alone keeps its panel, with the way to the package');
  assert.ok(part('h3').includes('data-t-state="stands"')&&part('h3').includes('data-t="engine-package" data-t-id="h3" data-t-state="chosen"'),
    'a machine that holds a version and no build of before stands');
  assert.deepEqual([me.standing('llama-server').count,me.standing('llama-server').total],[3,3],'the list and the band count it');
  st.setTopology(TOP([NODE(),NODE({id:'h2',name:'Box B',engines:[],llamaBinaryVersion:''})]));
}
// llama.cpp has ONE update button on /engines (issue #309): the build panel's «Update…». The board's strip carries a second, ⇪, on the same
// route: it converges the machine onto the controller's commit, stands on every machine with a build, up to date or not, and the owner read it
// as «there is an update» on a machine already on the newest release. The board keeps its ⇪; the tab draws the same strip without it. The controller has said
// what it runs here, so the board's strip DOES offer ⇪ on this machine — without that premise the pins below would be green for want of a ⇪
// ever being drawn.
{
  const BUILD='version: 9947 (abc1234)';
  st.setState({config:{},runners:RUNNERS,artifacts:[],models:[],paths:{},llamaCpp:{version:BUILD,git:{head:'abc1234'}}});
  const {nodeCaravanStripHtml}=await import('../static/js/topology-nodes.js');
  const mine=(o={})=>NODE({llamaBinaryVersion:BUILD,llamaBinaryMtime:'2026-08-11T12:00:00',engines:[],...o});
  const count=(html,needle)=>html.split(needle).length-1;
  assert.equal(count(nodeCaravanStripHtml(mine()),'data-update-client-llama="h1"'),1,'premise: the board\'s strip offers its ⇪ on this machine');
  st.setTopology(TOP([mine()]));
  me.show('llama-server');me.paint();
  assert.ok(root.innerHTML.includes('data-t="node-caravan"')&&root.innerHTML.includes('class="llama-ver-chip"'),'the tab keeps the strip and the machine\'s build chip');
  assert.equal(count(root.innerHTML,'data-update-client-llama'),0,'negative: the tab draws no ⇪ — the panel\'s button is the update');
  assert.equal(count(root.innerHTML,'data-llama-update'),1,'one update button on the machine: the panel\'s «Update…»');
  assert.ok(root.innerHTML.includes('data-t="llama-build-update" data-t-id="h1"'),'and it is the panel\'s, named by its machine');
  // While the scout builds, the strip still says so (⏳ is no button) and the panel's one button waits.
  st.setTopology(TOP([mine({llamaUpdate:{running:true,tag:'b12549',lastLine:'[ 42%] Building'}})]));
  me.paint();
  assert.ok(root.innerHTML.includes('class="llama-ver-building"'),'a build that runs is still said in the strip');
  assert.equal(count(root.innerHTML,'data-update-client-llama'),0,'negative: no ⇪ while it builds either');
  assert.ok(/data-llama-update="h1"[^>]*disabled/.test(root.innerHTML),'the panel\'s button waits for the build');
  st.setState({config:{},runners:RUNNERS,artifacts:[],models:[],paths:{}});
  st.setTopology(TOP([NODE(),NODE({id:'h2',name:'Box B',engines:[],llamaBinaryVersion:''})]));
}
// An engine no report says: the tab says this page does not show it, and draws no machine as «without it».
assert.ok(me.show('vllm').includes('data-t-state="unknown"'));me.paint();
assert.ok(root.innerHTML.includes(en.enginesMachinesNotShown)&&!root.innerHTML.includes('data-t="engines-machine"'),
  'negative: no machine is drawn as lacking an engine no report says');
// A machine with two engines next to its cells: each engine's tab draws its own, never the other's.
{
  const both=[...RUNNERS,{id:'lmstudio',engineCell:true,labelKey:'engineLmStudio',icon:'🟣'}];
  st.setState({config:{},runners:both,artifacts:[],models:[],paths:{}});
  st.setTopology(TOP([NODE({engines:[ENG(),ENG({kind:'lmstudio',label:'LM Studio',port:1234,models:[]})]})]));
  me.show('ollama');me.paint();
  assert.ok(root.innerHTML.includes('data-t-id="h1:ollama:11434"')&&!root.innerHTML.includes('lmstudio'),'Ollama\'s tab draws Ollama alone');
  me.show('lmstudio');me.paint();
  assert.ok(root.innerHTML.includes('data-t-id="h1:lmstudio:1234"')&&!root.innerHTML.includes('h1:ollama'),'and LM Studio\'s, LM Studio alone');
  st.setState({config:{},runners:RUNNERS,artifacts:[],models:[],paths:{}});
}
me.show('ollama');

// PrismML (part 2 of issue #227): the runtime its scout installed apart — the release and the archive, never the server's --version
// output, whose error stream is no version; a runtime known and not installed, and a scout that says nothing of it, each in words.
{
  st.setState({config:{},runners:[...RUNNERS,{id:'prism',labelKey:'runnerPrism',icon:'🌱'}],artifacts:[],models:[],paths:{}});
  const binary='/home/u/.local/share/caravan/prismml/prism-b10743-adfffbe-linux-cuda-12.8-x64/llama-server';
  st.setTopology(TOP([
    NODE({id:'p1',name:'Box P',prismRuntime:{supported:true,installed:true,release:'prism-b10743-adfffbe',asset:'linux-cuda-12.8-x64',sha256:'43b73a24',binary,
      version:'ggml_cuda_init: failed to initialize CUDA: no CUDA-capable device is detected\nversion: 10743 (adfffbe)'}}),
    NODE({id:'p2',name:'Box Q',prismRuntime:{supported:true,installed:false,release:'prism-b10743-adfffbe'}}),
    NODE({id:'p3',name:'Box R',prismRuntime:{}}),
    NODE({id:'p4',name:'Box S',prismRuntime:{supported:true,installed:true,release:'custom',binary:'/opt/prism/llama-server'}})]));
  assert.ok(me.show('prism').includes('data-t-state="read"'),'PrismML is an engine the reports say');me.paint();
  const part=(id)=>{const at=root.innerHTML.indexOf(`data-t="engines-machine" data-t-id="${id}"`);return root.innerHTML.slice(at,root.innerHTML.indexOf('</section>',at));};
  assert.ok(part('p1').includes('data-t-state="stands"')&&part('p1').includes('data-t="engines-runtime" data-t-id="p1:prism" data-t-state="installed"'),'installed: its strip');
  assert.ok(part('p1').includes(`<strong class="es-name">${en.runnerPrism}</strong><span class="es-ver">prism-b10743-adfffbe</span>`),'its name and its release');
  assert.ok(part('p1').includes(`<span class="engines-runtime-asset">archive linux-cuda-12.8-x64</span>`)&&part('p1').includes(`title="${binary}"`),'the archive it came from; the binary in its hover');
  assert.ok(!root.innerHTML.includes('ggml_cuda_init')&&!root.innerHTML.includes('10743 (adfffbe)')&&!root.innerHTML.includes('43b73a24'),
    'negative: the --version output is not drawn as a version, nor anything else of it');
  assert.ok(part('p2').includes('data-t-state="absent"')&&part('p2').includes(esc(`${en.runnerPrism} is not installed on this machine.`)),'known and not installed: said so');
  assert.ok(!part('p2').includes('prism-b10743')&&!part('p2').includes('engines-runtime'),'negative: the release it would install is not drawn as one it has');
  assert.ok(part('p3').includes('data-t-state="absent"')&&part('p3').includes(en.enginesMachineNotReported),'a scout that says nothing of it: said so');
  assert.ok(part('p4').includes(`<span class="es-ver">${esc(en.enginesRuntimeOwnBinary)}</span>`)&&!part('p4').includes('engines-runtime-asset')&&part('p4').includes('title="/opt/prism/llama-server"'),
    'a binary of the scout\'s own settings says so, with no archive');
  assert.deepEqual([me.standing('prism').count,me.standing('prism').total],[2,4],'the one answer the list and the band read');
  // The runtime of before says the way to the package (#229); a machine its package holds says what its assemblies start on instead.
  assert.ok(part('p1').includes('data-t="engines-runtime-move"')&&!part('p1').includes('data-engines-act'),'the way to the package; a viewer gets no button');
  st.setTopology(TOP([NODE({id:'p5',name:'Box T',prismRuntime:{supported:true,installed:false},
    enginePackages:{prism:{versions:['prism-b10743-adfffbe'],use:{state:'pin',version:'prism-b10743-adfffbe',chosen:null},pin:'prism-b10743-adfffbe'}}})]));
  me.paint();
  assert.ok(part('p5').includes('data-t-state="stands"')&&part('p5').includes('data-t="engine-package" data-t-id="p5" data-t-state="pin"'),
    'a machine PrismML\'s package holds stands, and says what its assemblies start on');
  assert.ok(!part('p5').includes('engines-runtime')&&!part('p5').includes(esc(`${en.runnerPrism} is not installed on this machine.`)),
    'negative: no runtime of before drawn, and not «not installed»');
  st.setState({config:{},runners:RUNNERS,artifacts:[],models:[],paths:{}});
  st.setTopology(TOP([NODE(),NODE({id:'h2',name:'Box B',engines:[],llamaBinaryVersion:''})]));
}
me.show('ollama');

// While it reads and when it failed: said in words, in the tab and to the page.
const r2=mkRoot();let moved2=0;const me2=new MachineEngines({doc,get,host:r2,panel:()=>r2,moved:()=>{moved2++;}});
me2.show('ollama');me2.paint();
assert.ok(r2.innerHTML.includes(esc(en.enginesMachinesReading)));
answers['/api/topology']=new Error('HTTP 502');
await me2.load();me2.stop();
assert.equal(me2.state,'failed');assert.equal(moved2,1,'the page hears the failure: the band says it');
assert.ok(r2.innerHTML.includes('HTTP 502'),'a refusal keeps its own words');
assert.equal(me2.standing('ollama').count,null,'negative: a failed picture has no figure');

// No machines: the bar's own words, not a made-up machine.
answers['/api/topology']=TOP([]);
const r3=mkRoot();const me3=new MachineEngines({doc,get,host:r3,panel:()=>r3});
me3.show('ollama');await me3.load();me3.stop();
assert.ok(r3.innerHTML.includes(en.headerMachinesNone));
// Where the card shows another tab there is no place to draw: the block keeps the structure it read and writes nothing.
const r3b=mkRoot();const me3b=new MachineEngines({doc,get,host:r3b,panel:()=>null});me3b.show('ollama');me3b.paint();
assert.equal(me3b.structure,me3b.structureKey());assert.equal(r3b.innerHTML,'');

// A beat: memory moves in place (no repaint); an engine's state is structure (repaint).
answers['/api/topology']=TOP();
const r4=mkRoot();let moved4=0;const me4=new MachineEngines({doc,get,host:r4,panel:()=>r4,moved:()=>{moved4++;}});
me4.show('ollama');await me4.load();me4.stop();moved4=0;
let paints=0;const orig4=me4.paint.bind(me4);me4.paint=()=>{paints++;orig4();};
const before=r4.innerHTML;
st.setTopology(TOP([NODE({engines:[ENG({ramBytes:3*1024**3})]})]));
me4.sync();
assert.equal(paints,0,'memory alone does not redraw the sections');
assert.equal(moved4,0,'negative: memory alone is not told to the page');
assert.ok(r4.innerHTML.includes('RAM 3.0 GB'),'the live patch writes the new figure into the strip drawn');
assert.ok(!r4.innerHTML.includes('RAM 2.0 GB'));
assert.equal(findTag(r4.innerHTML,'[data-t="engines-machine"]').tag,findTag(before,'[data-t="engines-machine"]').tag,'the sections themselves stand');
st.setTopology(TOP([NODE({engines:[ENG({state:'stopped',controls:['start']})]})]));
me4.sync();
assert.equal(paints,1,'an engine\'s state is structure: the block redraws');
assert.equal(moved4,1,'and the page hears it: its counts and its band follow');
assert.ok(r4.innerHTML.includes('data-engine-serve="start"'),'the redrawn lever offers the start');

// The handlers post through the page's one api (utils.js -> fetch): the wire is the fetch stub's
// __fetchReply/__fetchCalls; the block's own reads go through the injected get.
const posts=()=>globalThis.__fetchCalls.filter((a)=>a.method==='POST').map((a)=>[a.path,a.body]);

// The lever: the board's handler, told to draw here. A stop is confirmed (the stub says yes).
answers['/api/topology']=TOP();
const r5=mkRoot();let moved5=0;const me5=new MachineEngines({doc,get,host:r5,panel:()=>r5,moved:()=>{moved5++;}});
me5.show('ollama');await me5.load();me5.stop();moved5=0;
let draws5=0;const orig5=me5.paint.bind(me5);me5.paint=()=>{draws5++;orig5();};
me5.bind();
globalThis.__fetchReply['/api/engines/stop']={topology:TOP([NODE({engines:[ENG({state:'stopped',controls:['start']})]})])};
globalThis.__fetchCalls.length=0;
click(r5,{dataset:{engineHost:'h1',engineKind:'ollama',engineLabel:'Ollama',engineMachine:'Box A',engineServe:'stop'}},'[data-engine-serve]');
await flush();
assert.deepEqual(posts(),[['/api/engines/stop','{"hostId":"h1","kind":"ollama"}']],'the lever posts the stop of the engine');
assert.equal(st.topology.nodes[0].engines[0].state,'stopped','the answer picture is held');
assert.ok(draws5>=1,'the block draws itself after the answer, not the board');
assert.ok(r5.innerHTML.includes('data-engine-serve="start"'),'the redrawn lever is the new picture lever');
assert.ok(moved5>=1,'the page hears the answer too');

// The shelf unload: the board handler with this block draw.
const r6=mkRoot();const me6=new MachineEngines({doc,get,host:r6,panel:()=>r6});
answers['/api/topology']=TOP();
me6.show('ollama');await me6.load();me6.stop();me6.bind();
globalThis.__fetchReply['/api/engines/unload']={topology:TOP()};
globalThis.__fetchCalls.length=0;
click(r6,{dataset:{engineHost:'h1',engineKind:'ollama',engineLabel:'Ollama',engineModel:'qwen3:8b',engineAct:'unload',engineMachine:'Box A'}},'[data-engine-act]');
await flush();
assert.deepEqual(posts(),[['/api/engines/unload','{"hostId":"h1","kind":"ollama","model":"qwen3:8b"}']]);

// The shelf "+": a cell reserved on the machine, then THIS block read of the picture (not the board).
rc._reservingCells.clear();
const r7=mkRoot();const me7=new MachineEngines({doc,get,host:r7,panel:()=>r7});
answers['/api/topology']=TOP();
me7.show('ollama');await me7.load();me7.stop();me7.bind();
globalThis.__fetchReply['/api/topology/server-slot/add']={ok:true,cell:{id:'c9'}};
answers['/api/topology']=()=>TOP([NODE({servers:[{port:22001,phase:'starting',slotConfig:{RUNNER:'ollama',ENGINE_MODEL:'qwen2.5:0.5b'}}]})]);
globalThis.__fetchCalls.length=0;asked.length=0;
click(r7,{dataset:{engineReserve:'h1',engineKind:'ollama',engineModel:'qwen2.5:0.5b'}},'[data-engine-reserve]');
await flush();
assert.deepEqual(posts(),[['/api/topology/server-slot/add','{"hostId":"h1","engine":"ollama","model":"qwen2.5:0.5b"}']],'the reserve posts the plan');
assert.ok(asked.some((a)=>a.method==='GET'&&a.path.startsWith('/api/topology')),'the block reads the picture itself after the answer');
assert.equal(rc._reservingCells.size,0,'the reserve is let go when the cell came back');
rc._reservingCells.clear();

// The expose switch: the board handler, disabled while it asks.
const r8=mkRoot();const me8=new MachineEngines({doc,get,host:r8,panel:()=>r8});
answers['/api/topology']=TOP();
me8.show('ollama');await me8.load();me8.stop();me8.bind();
globalThis.__fetchReply['/api/engine-outputs/expose']={topology:TOP()};
globalThis.__fetchCalls.length=0;
const expose={dataset:{engineExpose:'h1',engineKind:'ollama',engineModel:'qwen3:8b',engineExposed:'0'},disabled:false};
click(r8,expose,'[data-engine-expose]');
await flush();
assert.equal(expose.disabled,true,'the switch is held while it asks');
assert.deepEqual(posts(),[['/api/engine-outputs/expose','{"hostId":"h1","kind":"ollama","model":"qwen3:8b","exposed":true}']]);

// One listener, bound once; a click that matches nothing asks nothing.
const r9=mkRoot();const me9=new MachineEngines({doc,get,host:r9,panel:()=>r9});
answers['/api/topology']=TOP();
me9.show('ollama');await me9.load();me9.stop();
me9.bind();me9.bind();
assert.equal(r9.listeners.click.length,1,'the sections are rewritten between beats: the listener stands once');
globalThis.__fetchCalls.length=0;asked.length=0;
r9.listeners.click[0]({target:{closest:()=>null},stopPropagation(){}});
await flush();
assert.equal(globalThis.__fetchCalls.length+asked.length,0,'a click on no control asks nothing');

console.log('machine engines: the card\'s tab on /engines — per machine, the engine\'s part of the board\'s drawing, live memory, the board\'s handlers OK');
'''
        probe = ROOT / "scripts/.probe_machine_engines.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"}, capture_output=True, text=True, timeout=60)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(MachineEnginesPins().run())