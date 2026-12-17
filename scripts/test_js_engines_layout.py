#!/usr/bin/env python3
"""The parts of /engines in variant А «Список и карточка» (issue #227, the owner's choice of 2026-11-21), by value on the real
modules: where an engine stands on the fleet (engine-standing.js EngineStanding — one rule for the list's counts, the card's band
and its machines' tab; RuntimeReport — what a scout says of PrismML's runtime, part 2 of the issue), which group of the list it belongs
to and what it does in the jobs' vocabulary (engine-groups.js), the list (engine-list.js EngineList: the search, the jobs, the groups, a
row's arrows past its neighbours in its group) and the card (engine-card.js EngineCard: the passport, the band, the four tabs — the
comments' with its figure, the pinned over the machines). The page that puts them together is test_js_engines_page.py; the feed itself is
test_js_comment_feed.py's.

Each rule has its negative: a figure is not drawn while it is not known (no report says the engine, the machines are not read yet,
the reading failed, the feed is not read) — an absence is not «0 of 3» nor «0 comments»; a runtime's release is said only when it is
installed, and its --version output never; an engine the vocabulary's table leaves out does no job, not a guessed chat; a word that names
no tab is refused; what the epic has not built yet has no tab and no button.

Run: python3 scripts/test_js_engines_layout.py
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class EnginesLayoutPins:
    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const en=(await import('../static/js/i18n/en.js')).default;
const {translate}=await import('../static/js/i18n-data.js');
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>translate('en',key,vars),
 'dialogs.appConfirm':async()=>true
};
const {EngineStanding,RuntimeReport}=await import('../static/js/engine-standing.js');
const {EngineGroups}=await import('../static/js/engine-groups.js');
const {EngineList}=await import('../static/js/engine-list.js');
const {EngineCard}=await import('../static/js/engine-card.js');
const {EngineCatalogPage}=await import('../static/js/engine-catalog-page.js');
const esc=(s)=>s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');

const RUNNERS=[{id:'llama-server',labelKey:'runnerLlama',icon:'🦙'},{id:'vllm',labelKey:'runnerVllm',icon:'⚡'},
 {id:'whisper',labelKey:'runnerWhisper',icon:'🎙️'},{id:'ollama',engineCell:true,labelKey:'runnerOllama',icon:'🟠'},
 {id:'lmstudio',engineCell:true,labelKey:'runnerLmStudio',icon:'🟣'}];
// PrismML's runtime as the scouts report it (rust/crates/scout/src/runtimes/prism.rs PrismRuntime::facts): installed on Box A — its
// `version` the server's --version output with its error stream, as it comes —, known and not installed on Box B (the release it would
// install said beside), and no word at all from Box C's scout.
const PRISM={supported:true,installed:true,release:'prism-b10743-adfffbe',asset:'linux-cuda-12.8-x64',sha256:'43b73a24d5cd',
 binary:'/home/u/.local/share/caravan/prismml/prism-b10743-adfffbe-linux-cuda-12.8-x64/llama-server',
 version:'ggml_cuda_init: failed to initialize CUDA: no CUDA-capable device is detected\nversion: 10743 (adfffbe)'};
const NODES=[{id:'h1',name:'Box A',llamaBinaryVersion:'b8000',engines:[{kind:'ollama',port:11434,state:'ok'}],prismRuntime:PRISM},
 {id:'h2',name:'Box B',llamaBinaryVersion:'',engines:[],prismRuntime:{supported:true,installed:false,release:'prism-b10743-adfffbe'}},
 {id:'h3',name:'Box C',llamaBinaryVersion:'b7990',engines:[{kind:'lmstudio',port:1234,state:'stopped'}],prismRuntime:{}}];

// ── EngineStanding: how a report says an engine, and the figure only when it is there.
assert.equal(EngineStanding.way('llama-server',RUNNERS),'build','the caravan\'s llama.cpp: by the build every scout reports');
assert.equal(EngineStanding.way('ollama',RUNNERS),'engine','an engine next to the cells: by the registry\'s engineCell, not by its name');
assert.equal(EngineStanding.way('vllm',RUNNERS),'','negative: an engine no report says');
assert.equal(EngineStanding.way('ollama',[]),'','negative: without the registry\'s rows nothing is guessed from the name');
const read=(id,nodes=NODES)=>EngineStanding.of(id,{runners:RUNNERS,nodes,read:'read'});
assert.deepEqual([read('llama-server').count,read('llama-server').total],[2,3],'a build of llama.cpp on two machines of three');
assert.deepEqual([read('ollama').count,read('lmstudio').count],[1,1],'an engine stopped is still there: its machine reports it');
assert.equal(read('ollama').stands(NODES[0]),true);assert.equal(read('ollama').stands(NODES[2]),false);
assert.equal(read('llama-server').stands({llamaBinaryVersion:'  '}),false,'negative: a blank build is no build');
assert.deepEqual([read('vllm').known,read('vllm').counted,read('vllm').count,read('vllm').total],[false,false,null,null],
  'negative: an engine no report says has no figure — not «0 of 3»');
for(const word of ['asking','failed']){
  const s=EngineStanding.of('llama-server',{runners:RUNNERS,nodes:NODES,read:word});
  assert.deepEqual([s.known,s.counted,s.count,s.total],[true,false,null,null],`negative: a picture ${word} has no figure`);
}
assert.deepEqual([read('ollama',[]).count,read('ollama',[]).total],[0,0],'boundary: no machine at all is a figure: zero of zero');
// A runtime the scout installs apart (PrismML, part 2 of issue #227): by its report's own field, installed or not.
assert.equal(EngineStanding.way('prism',RUNNERS),'runtime','PrismML: by the runtime its scout reports');
assert.equal(EngineStanding.way('prism',[]),'runtime','the report\'s field says it, the registry\'s rows need not');
assert.equal(new EngineStanding({id:'vllm',way:'runtime'}).way,'','negative: an engine with no runtime field is not read as one');
assert.deepEqual([read('prism').count,read('prism').total],[1,3],'installed on one machine of three');
assert.deepEqual(NODES.map((n)=>read('prism').stands(n)),[true,false,false],'a runtime known and not installed is not there, nor one no word says');
assert.equal(read('prism').runtime(NODES[0]).state,'installed');assert.equal(read('llama-server').runtime(NODES[0]),null,'negative: llama.cpp has no runtime report');
{
  const installed=new RuntimeReport(PRISM);
  assert.deepEqual([installed.state,installed.release,installed.asset,installed.binary,installed.own],['installed','prism-b10743-adfffbe','linux-cuda-12.8-x64',PRISM.binary,false]);
  assert.equal('version' in installed,false,'negative: the server\'s --version output is not read — its error stream is no version');
  const absent=new RuntimeReport(NODES[1].prismRuntime);
  assert.deepEqual([absent.state,absent.release,absent.asset],['absent','',''],'negative: the release a scout would install is not said as installed');
  for(const silent of [{},null,undefined,'yes',[PRISM],{installed:'true',supported:'true'}]) assert.equal(new RuntimeReport(silent).state,'silent',`negative: ${JSON.stringify(silent)} says nothing`);
  assert.equal(new RuntimeReport({supported:true,installed:'true'}).state,'absent','negative: only a true installed is installed');
  const own=new RuntimeReport({supported:true,installed:true,binary:' /opt/prism/llama-server ',release:'custom'});
  assert.deepEqual([own.own,own.asset,own.binary],[true,'','/opt/prism/llama-server'],'a binary of the scout\'s own settings: no archive');
}
assert.throws(()=>EngineStanding.of('x',{read:'maybe'}),/no reading "maybe"/,'negative: an unknown state of the picture is refused');

// ── EngineGroups: the group and the jobs, by the registry and the vocabulary.
// What an engine of the catalog does is its package's word (`engine.jobs`, #363): the catalog's rows carry it, as the program says them
// (contract/controller.json), and a row is built here with the jobs the program would give it.
const PACKAGE_JOBS=Object.fromEntries(JSON.parse((await import('node:fs')).readFileSync(new URL('../contract/controller.json',import.meta.url),'utf8')).runners
 .filter((runner)=>Array.isArray(runner.jobs)).map((runner)=>[runner.id,runner.jobs]));
const row=(id,extra={})=>({id,name:null,registered:true,...(PACKAGE_JOBS[id]?{jobs:PACKAGE_JOBS[id]}:{}),...extra});
assert.equal(EngineGroups.shelf(row('llama-server'),RUNNERS,()=>true),'stands','an added engine that stands somewhere');
assert.equal(EngineGroups.shelf(row('ollama'),RUNNERS),'foreign','the registry says it is the user\'s to install');
assert.equal(EngineGroups.shelf({id:'vortex',registered:false},RUNNERS),'group','a catalog group runs nothing');
assert.equal(EngineGroups.shelf(row('ollama'),null,()=>true),'stands','negative: with no registry rows an engine is not called foreign by its name');
assert.deepEqual(EngineGroups.jobs(row('llama-server')),['llm']);
assert.deepEqual(EngineGroups.jobs(row('moonshine')),['asr','tts'],'the vocabulary\'s order');
assert.deepEqual(EngineGroups.jobs(row('ollama')),[],'negative: an engine whose models say their own jobs does none here, not a guessed chat');
assert.deepEqual(EngineGroups.jobs({id:'whisper',registered:false}),[],'negative: a catalog group runs nothing, whatever its id');
assert.deepEqual(EngineGroups.jobs({id:'llama-server',registered:true}),[],'negative: a row that carries no jobs does none — its id names no job');
assert.equal(EngineGroups.jobsSaid(row('moonshine')),`${en.jobAsr} · ${en.jobTts}`);
assert.equal(EngineGroups.jobsSaid(row('ollama')),'');

// ── EngineList: the search, the jobs, the groups and a row's neighbours.
const rows=[row('llama-server',{labelKey:'runnerLlama',icon:'🦙',package:'catalog'}),row('ollama',{labelKey:'runnerOllama',icon:'🟠'}),
 row('vllm',{labelKey:'runnerVllm',icon:'⚡',package:'catalog',version:'0.30.0'}),{id:'vortex',name:'Vortex',registered:false,note:'Owner <note>',icon:''},
 row('whisper',{labelKey:'runnerWhisper',icon:'🎙️'}),row('lmstudio',{labelKey:'runnerLmStudio',icon:'🟣'})];
let role='admin',writes=[],reloaded=0;
const catalog=new EngineCatalogPage({doc:{},rows:()=>rows,dictionary:()=>[{id:'ctx',carriers:{'llama-server':{}}},{id:'b',carriers:{'llama-server':{},vllm:{}}}],
 admin:()=>role==='admin',write:async(path,body)=>{writes.push([path,body]);},reload:async()=>{reloaded++;},paint:()=>{},parameters:()=>{}});
let picture='read';
const standing=(id)=>EngineStanding.of(id,{runners:RUNNERS,nodes:NODES,read:picture});
const list=new EngineList({catalog,runners:()=>RUNNERS,standing,anywhere:()=>true});
const ids=()=>list.shelves().map((g)=>[g.shelf,g.rows.map((r)=>r.id)]);
assert.deepEqual(ids(),[['stands',['llama-server','vllm','whisper']],['foreign',['ollama','lmstudio']],['group',['vortex']]],
  'three groups in their order, each in the operator\'s shared order');
list.job='asr';assert.deepEqual(ids(),[['stands',['whisper']]],'a job narrows the list to the engines that do it; an empty group is left out');
list.job='';list.query='vor';assert.deepEqual(ids(),[['group',['vortex']]],'the search reads the name');
list.query='OWNER';assert.deepEqual(ids(),[['group',['vortex']]],'and the notes, in any case');
list.query='speech';assert.deepEqual(ids(),[['stands',['whisper']]],'and the jobs, in the vocabulary\'s words');
list.query='llama whisper';assert.deepEqual(ids(),[],'every word must be found, in one engine');
assert.ok(list.rowsHtml().includes('data-t="engines-list-none"'),'a search that keeps nothing says so');
list.query='';
assert.ok(list.html().includes('data-t="engines-add-link"'),'an admin adds an engine by link, above the list (issue #224)');
role='viewer';assert.ok(!list.html().includes('data-engines-add-link'),'negative: a viewer has no such button');role='admin';
let html=list.rowsHtml();
assert.ok(html.includes('data-t="engines-group" data-t-id="stands"')&&html.includes(`${en.enginesGroupOwn} <span class="ui-count">3</span>`));
assert.ok(html.includes(en.enginesGroupForeign)&&html.includes(en.enginesGroupDictionary));
assert.ok(!html.includes('data-t-id="catalog"'),'negative: a row that does not say it is not added stands in no group «in the catalog, not added» (issue #224)');
// A row of the list as drawn: from its root (the Row part's `<div class="ui-row"`) to the next row's or the end.
const rowOf=(h,id)=>{const at=h.indexOf(`data-engine-row="${id}"`);const start=h.lastIndexOf('<div class="ui-row"',at);const end=h.indexOf('<div class="ui-row"',at);return h.slice(start,end<0?undefined:end);};
// The figure of a row (#499): a mark per machine — ⟦active⟧ where it stands, ⟦missing⟧ where not, the machines by their names — and «2/3»; the words
// «on 2 of 3 machines» and the machines' names under the pointer.
assert.ok(rowOf(html,'llama-server').includes('<span class="ui-row-value" title="on 2 of 3 machines\nStands on: Box A · Box C\nNot on: Box B">⟦active⟧⟦missing⟧⟦active⟧ 2/3</span>'),
  'a row marks the machines it stands on and counts them, and says it in words under the pointer, naming them');
assert.ok(rowOf(html,'ollama').includes('>⟦active⟧⟦missing⟧⟦missing⟧ 1/3<'));
assert.ok(!rowOf(html,'llama-server').includes('>on 2 of 3 machines<'),'negative: the words of the figure are not the row\'s text any more — they stood the same on 23 rows of 26');
assert.ok(!rowOf(html,'vllm').includes('ui-row-value'),'negative: an engine no report says draws no figure');
assert.ok(rowOf(html,'llama-server').includes(`<span class="ui-row-facts">${en.jobLlm}</span>`),'its jobs under its name');
assert.ok(!rowOf(html,'ollama').includes('ui-row-facts'),'negative: no job named, no empty line');
picture='asking';
assert.ok(!list.rowsHtml().includes('ui-row-value'),'negative: before the machines are read no row draws a figure');
const asked=list.rowsKey();picture='read';assert.notEqual(list.rowsKey(),asked,'the counts arriving move the rows\' key');
// A row's arrows name the neighbour in its group it moves past; the ends are closed.
const arrows=(h,id)=>[...rowOf(h,id).matchAll(/data-engine-move="[^"]+" data-engine-way="(-?1)" data-engine-to="([^"]*)"[^>]*?( disabled)?>/g)].map((m)=>[m[1],m[2],!!m[3]]);
assert.deepEqual(arrows(html,'vllm'),[['-1','llama-server',false],['1','whisper',false]],'vLLM moves past llama.cpp and whisper, its own group\'s');
assert.deepEqual(arrows(html,'llama-server'),[['-1','',true],['1','vllm',false]],'the first of a group cannot go up');
assert.deepEqual(arrows(html,'lmstudio'),[['-1','ollama',false],['1','',true]],'the last of a group cannot go down, whatever follows in the shared order');
list.job='asr';assert.deepEqual(arrows(list.rowsHtml(),'whisper'),[['-1','',true],['1','',true]],'a row alone in what the list shows has nowhere to go');
list.job='';
// The pills: «All» and each job some engine does.
const pills=list.pillsHtml();
assert.ok(pills.includes('data-engines-job="" data-engines-focus="job:all" data-t="engines-job-filter" data-t-id="all"')&&pills.includes(`${en.enginesJobAll} <span class="ui-count">6</span>`));
assert.ok(pills.includes('data-t-id="llm"')&&pills.includes(`${en.jobLlm} <span class="ui-count">2</span>`)&&pills.includes('data-t-id="asr"'));
assert.ok(!pills.includes('data-t-id="tts"'),'negative: a job no engine does is not offered');
list.job='tts';assert.ok(list.pillsHtml().includes('data-t-id="tts"')&&list.pillsHtml().match(/aria-pressed="true" data-engines-job="tts"/),'the job chosen stays offered, pressed');
list.job='';
assert.ok(list.html().includes('data-t="engines-search"')&&list.html().includes(`placeholder="${en.enginesSearchPlaceholder}"`));
assert.ok(list.html().includes('data-t="engine-catalog-add"')&&list.html().includes(esc(en.enginesOrderHint)),'an admin adds a group and is told the order is shared');
// A viewer reads the same list with nothing to move.
role='viewer';html=list.html();
assert.ok(!html.includes('data-engine-move')&&!html.includes('engine-catalog-grip')&&!html.includes('draggable="true"'),'a viewer has no arrows, no grip, no drag');
assert.ok(!html.includes('data-t="engine-catalog-add"')&&!html.includes(esc(en.enginesOrderHint)),'and no ＋, no word of an order he cannot change');
assert.ok(html.includes('data-engine-select="vllm"'),'but chooses an engine all the same');
role='admin';
catalog.busy=true;assert.deepEqual(arrows(list.rowsHtml(),'vllm'),[['-1','llama-server',true],['1','whisper',true]],'while a write is on its way the arrows wait');
catalog.busy=false;

// The arrow's click moves the engine to its neighbour's place in the shared order; the other groups stay where they are.
const press=(attrs)=>catalog.clicked({closest:(s)=>s==='[data-engine-move]'?{dataset:attrs}:null});
press({engineMove:'vllm',engineWay:'1',engineTo:'whisper'});await new Promise(r=>setImmediate(r));
assert.deepEqual(writes.at(-1),['/api/engine-catalog/order',{order:['llama-server','ollama','vortex','whisper','vllm','lmstudio']}],
  'down past whisper: after it, Ollama and the group untouched');
press({engineMove:'vllm',engineWay:'-1',engineTo:'llama-server'});await new Promise(r=>setImmediate(r));
assert.deepEqual(writes.at(-1),['/api/engine-catalog/order',{order:['vllm','llama-server','ollama','vortex','whisper','lmstudio']}],'up past llama.cpp: before it');
const before=writes.length;press({engineMove:'vllm',engineWay:'-1',engineTo:'gone'});await new Promise(r=>setImmediate(r));
assert.equal(writes.length,before,'negative: a neighbour the catalog no longer has moves nothing');
// A row is dragged within its group: a row of another group takes no drop.
{
  const heard={};const dragDoc={addEventListener:(type,fn)=>{(heard[type]||=[]).push(fn);}};
  const dragging=new EngineCatalogPage({doc:dragDoc,rows:()=>rows,admin:()=>true,write:async(path,body)=>{writes.push([path,body]);},
    reload:async()=>{},paint:()=>{},parameters:()=>{}});
  dragging.bind();
  const fire=(type,row)=>{let prevented=0;heard[type].forEach((fn)=>fn({target:{closest:(s)=>s==='[data-engine-row]'?row:null},preventDefault(){prevented++;},dataTransfer:{setData(){}}}));return prevented;};
  const at=(id,shelf)=>({dataset:{engineRow:id,engineShelf:shelf}});
  fire('dragstart',at('whisper','stands'));
  assert.equal(fire('dragover',at('ollama','foreign')),0,'negative: over a row of another group the drop is not offered');
  assert.equal(fire('dragover',at('llama-server','stands')),1,'over a row of its own group it is');
  const n=writes.length;fire('drop',at('ollama','foreign'));await new Promise(r=>setImmediate(r));
  assert.equal(writes.length,n,'negative: dropped on another group, it moves nothing');
  fire('drop',at('llama-server','stands'));await new Promise(r=>setImmediate(r));
  assert.deepEqual(writes.at(-1)[1].order.slice(0,2),['whisper','llama-server'],'dropped on its group\'s row, it takes that row\'s place');
}
assert.ok(rowOf(list.rowsHtml(),'llama-server').includes(`aria-label="llama.cpp · ${en.jobLlm}"`),'a screen reader hears the name and the jobs');
assert.ok(rowOf(list.rowsHtml(),'ollama').includes('aria-label="Ollama"'),'and the name alone where no job is named');

const prismSaid=list.said({id:'prism',registered:true});
assert.equal(prismSaid.dots+prismSaid.value,'⟦active⟧⟦missing⟧⟦missing⟧ 1/3','PrismML\'s row marks and counts the machines its runtime is installed on');
assert.equal(prismSaid.tip,'on 1 of 3 machines\nStands on: Box A\nNot on: Box B · Box C','and the hover says it in words and names the machines it stands on and the ones it does not');
assert.ok(rowOf(list.rowsHtml(),'llama-server').includes('title="on 2 of 3 machines\nStands on: Box A · Box C\nNot on: Box B"'),'the figure of a row carries its hover');
assert.ok(rowOf(list.rowsHtml(),'llama-server').includes('>⟦active⟧⟦missing⟧⟦active⟧ 2/3<'),'a row of the caravan\'s llama.cpp counts the builds it hears');
// The marks follow the machines' names, not the order the picture lists them in: one column of marks is one machine down the list.
{
  const shuffled=[NODES[2],NODES[0],NODES[1]];
  const again=new EngineList({catalog,runners:()=>RUNNERS,standing:(id)=>EngineStanding.of(id,{runners:RUNNERS,nodes:shuffled,read:'read'}),anywhere:()=>true});
  assert.equal(again.said({id:'llama-server',registered:true}).dots+again.said({id:'llama-server',registered:true}).value,'⟦active⟧⟦missing⟧⟦active⟧ 2/3','the same marks whatever order the machines come in');
  assert.equal(again.said({id:'ollama',registered:true}).dots+again.said({id:'ollama',registered:true}).value,'⟦active⟧⟦missing⟧⟦missing⟧ 1/3','negative: a mark is not put in the place of the machine the picture names first');
  const many=Array.from({length:EngineList.DOTS+1},(_,i)=>({id:`m${i}`,name:`Box ${i}`,llamaBinaryVersion:i%2?'b1':''}));
  const crowd=new EngineList({catalog,runners:()=>RUNNERS,standing:(id)=>EngineStanding.of(id,{runners:RUNNERS,nodes:many,read:'read'}),anywhere:()=>true});
  assert.equal(crowd.said({id:'llama-server',registered:true}).value,`3/${EngineList.DOTS+1}`,'past DOTS machines the figure stands alone: no row of a dozen marks');
  const few=Array.from({length:EngineList.DOTS},(_,i)=>({id:`m${i}`,name:`Box ${i}`,llamaBinaryVersion:'b1'}));
  const fewList=new EngineList({catalog,runners:()=>RUNNERS,standing:(id)=>EngineStanding.of(id,{runners:RUNNERS,nodes:few,read:'read'}),anywhere:()=>true});
  assert.equal(fewList.said({id:'llama-server',registered:true}).dots+fewList.said({id:'llama-server',registered:true}).value,`${'⟦active⟧'.repeat(EngineList.DOTS)} ${EngineList.DOTS}/${EngineList.DOTS}`,'boundary: DOTS machines still wear their marks');
}
picture='asking';
assert.equal(list.said({id:'llama-server',registered:true}),null,'negative: while the machines are not read there is no figure to say, not «0 of 3»');
assert.ok(!rowOf(list.rowsHtml(),'llama-server').includes('ui-row-value'),'negative: and the row draws no figure then');
picture='read';

// ── EngineCard: the passport, the band, the tabs.
let shown=[];
// The engines' comments as the card reads them (EngineComments): a count once the feed is read, the feed, the pinned.
const counts={},pins={};
const comments={count:(id)=>(id in counts?counts[id]:null),feedHtml:(id)=>`F:${id}`,pinnedHtml:(id)=>pins[id]||''};
assert.throws(()=>new EngineCard({catalog,standing}),/needs the engines' comments/,'negative: a card with no comments is refused, not drawn with a dead tab');
// What every machine says of the package (EngineInstalled.fleet, GET /api/engines/installed): Box A has it, Box B was asked and holds
// none, Box C's scout says nothing of its installs at all. A machine's versions and what is in use there are test_js_engine_versions.py's.
const FLEET=[{machine:'Box A',hostId:'h1',said:true,versions:[{version:'b8000',state:'installed',error:''}],use:null},
 {machine:'Box B',hostId:'h2',said:true,versions:[],use:null},{machine:'Box C',hostId:'h3',said:false,versions:[],use:null}];
// The engine IDs as GET /api/engine-ids lists them (engine-ids.js EngineIds): llama.cpp's two, with the commands of the aliases each holds.
const IDS={state:'read',known:true,error:'',rows:[{number:'E1',engine:'llama-server',commands:3},{number:'E5',engine:'llama-server',commands:1},
  {number:'E2',engine:'vllm',commands:7}],of(engine){return this.rows.filter((row)=>row.engine===engine);},takers:()=>[]};
const card=new EngineCard({catalog,standing,machines:(id)=>{shown.push(id);return `<div data-t="engines-machines">M:${id}</div>`;},failure:()=>'HTTP 502',comments,
  fleet:()=>FLEET,fleetState:()=>'read',ids:IDS});
catalog.selected='llama-server';html=card.html();
assert.ok(html.includes('data-t="engines-card" data-t-id="llama-server" data-t-state="engine"'));
assert.ok(html.includes('<span class="ui-win-mark" aria-hidden="true">🦙</span><strong class="ui-win-title">llama.cpp</strong>'),'the icon before the name');
assert.ok(html.includes(`<span class="ui-win-facts">${en.jobLlm}</span>`),'what it does, in the vocabulary\'s words');
assert.ok(!html.includes('data-t="engines-card-note"'),'negative: no notes, no empty line and no «no description»');
assert.ok(html.includes('data-t="engines-card-band" data-t-state="stands"')&&html.includes(`${'Machines with the engine: 2 of 3'}`)&&html.includes('ui-band--good'));
assert.deepEqual([...html.matchAll(/data-t="engines-card-tab" data-t-id="(\w+)"/g)].map((m)=>m[1]),['machines','params','comments','about'],
  'four tabs and no more: licences, installing by a link, a copy on the NAS come with their issues (#222, #224, #225, #233)');
assert.ok(html.includes('data-t="engines-card-panel" data-t-id="machines"')&&html.includes('M:llama-server'),'the machines\' tab first, drawn for this engine');
for(const missing of ['NAS','link','licen']) assert.ok(!html.toLowerCase().includes(`data-t="engines-${missing}`),`negative: no ${missing} control before it works`);
// The comments' tab: its figure once the feed is read — none before, zero when read and empty.
const commentsTab=(h)=>h.match(/data-t-id="comments"[^>]*>([^]*?)<\/button>/)[1];
assert.equal(commentsTab(html),en.enginesTabComments,'negative: a feed not read yet says no figure, not «0»');
counts['llama-server']=0;assert.equal(commentsTab(card.html()),`${en.enginesTabComments}<span class="ui-tab-count">0</span>`,'read and empty: zero, a figure');
counts['llama-server']=3;html=card.html();assert.equal(commentsTab(html),`${en.enginesTabComments}<span class="ui-tab-count">3</span>`);
assert.equal([...html.matchAll(/ui-tab-count/g)].length,1,'negative: no other tab carries the figure');
// «Machines and versions» (issue #298, variant В «Таблица и полоса NAS»): the pinned first, in a place that stands empty while none is
// pinned; a row of the versions table for EVERY machine the controller asked — a machine that holds no package says «no package» instead of
// going missing, and a scout that says nothing of its installs is named, which is not «nothing installed»; the copy on the NAS in its own
// place (#225), empty for an engine the controller keeps no copy of.
assert.ok(html.includes('<div class="engines-pinned" data-engines-pinned></div><table class="engines-versions" data-t="engines-card-versions" data-t-state="read">')
  &&html.includes('<div data-engines-copy></div><div data-t="engines-machines">M:llama-server</div>')
  &&html.indexOf('</table>')<html.indexOf('data-t="engines-version-ids-hint"')&&html.indexOf('data-t="engines-version-ids-hint"')<html.indexOf('data-engines-copy'),
  'the pinned\'s place, then the versions of the package, the hint that the engine ID chooses the version (#649), then the copy and the machines');
assert.ok(html.includes(`<th scope="col">${esc(en.enginesVerMachine)}</th>`)&&html.includes(esc(en.enginesVersionsTitle)),'the table says what it is and names its columns');
assert.deepEqual([...html.matchAll(/data-t="engines-version-row" data-t-id="(\w+)" data-t-state="(\w+)"/g)].map((m)=>`${m[1]}:${m[2]}`),
  ['h1:installed','h2:absent','h3:silent'],'a row per machine asked: its version, a said «no package», a scout silent about its installs');
assert.ok(html.includes(esc(en.enginesVerAbsent))&&html.includes(esc(en.enginesVerSilent)),'the two absences are said in different words');
assert.ok(html.includes('<code>b8000</code>')&&html.includes('<td>—</td>'),'the version in mono; where a machine has none, an em dash, not a blank');
pins['llama-server']='<div data-t="comment-pinned-list">P</div>';html=card.html();
assert.ok(html.includes('<div class="engines-pinned" data-engines-pinned><div data-t="comment-pinned-list">P</div></div><table class="engines-versions"')
  &&html.includes('<div data-t="engines-machines">'),'the pinned over the machines');
// While the machines' packages are read, and when that reading failed, the table is not drawn: an empty table would be read as
// «nowhere installed» (issue #298).
const saying=(state,words)=>new EngineCard({catalog,standing,comments,fleet:()=>FLEET,fleetState:()=>state,fleetWords:()=>words});
assert.ok(saying('asking','').html().includes('data-t="engines-card-versions" data-t-state="reading"')&&saying('asking','').html().includes(esc(en.enginesMachinesReading))
  &&!saying('asking','').html().includes('engines-version-row'),'while they are read: its words, no table of nothing');
assert.ok(saying('failed','HTTP 502').html().includes('data-t="engines-card-versions" data-t-state="failed"')
  &&saying('failed','HTTP 502').html().includes('HTTP 502'),'the reading that failed says why, in the words it failed with');
assert.ok(saying('read','').html().includes(en.enginesVersionsTitle),'read: the table');
// #499: an engine no report of a machine says (vLLM) has its table, and no box of the machines and no sentence that the page does not show
// where it stands — that sentence stood under the very table that showed it. An engine the reports say (llama.cpp) keeps its boxes.
{
  let asked=[];
  const boxes=new EngineCard({catalog,standing,machines:(id)=>{asked.push(id);return `<div data-t="engines-machines">M:${id}</div>`;},comments,fleet:()=>FLEET,fleetState:()=>'read'});
  const vllm=boxes.machinesHtml(rows.find((r)=>r.id==='vllm'));
  assert.ok(vllm.includes('data-t="engines-card-versions" data-t-state="read"')&&!vllm.includes('data-t="engines-machines"')&&!asked.includes('vllm'),
    'vLLM: its table, and no box of the machines');
  assert.ok(!vllm.includes(esc(en.enginesMachinesNotShown))&&!vllm.includes('machine-side-none'),'negative: no sentence that the page does not show where it stands');
  const linked=boxes.machinesHtml({id:'fast-engine',registered:false,package:'link',version:'v2'});
  assert.ok(linked.includes('data-t="engines-card-versions"')&&!linked.includes(esc(en.enginesMachinesNotShown)),'a package added by link: the same');
  assert.ok(boxes.machinesHtml(rows[0]).includes('M:llama-server')&&asked.includes('llama-server'),'llama.cpp, which every scout reports: its boxes stay');
  const told=new EngineCard({catalog,machines:(id)=>`<div data-t="engines-machines">M:${id}</div>`,comments,fleet:()=>FLEET,fleetState:()=>'read'});
  assert.ok(told.machinesHtml(rows.find((r)=>r.id==='vllm')).includes('M:vllm'),'boundary: a card told nothing of the standing draws the boxes, as it always did');
  // An engine of no package (Ollama: the user installs it) has no table of «no package» on every machine under a band that says where it
  // stands: one line says it has no package, and its boxes say where it is.
  const ollama=boxes.machinesHtml(rows.find((r)=>r.id==='ollama'));
  assert.ok(ollama.includes('data-t="engines-card-versions" data-t-state="no-package"')&&ollama.includes(esc(en.enginesVerNoPackage))
    &&!ollama.includes('engines-version-row')&&ollama.includes('M:ollama'),'Ollama: no package said once, its boxes under it');
  assert.ok(!ollama.includes(esc(en.enginesVerAbsent)),'negative: not «no package» on every machine');
  assert.ok(!boxes.versionsHtml(rows[0]).includes('no-package')&&boxes.versionsHtml({id:'whisper',registered:true,package:'catalog',version:null}).includes('engines-version-row'),
    'negative: a package of the catalog draws its table, a package that names no version as well');
  assert.equal(EngineCard.packaged({id:'custom',registered:true,package:null,version:null}),false,'a typed command has no package');
  assert.equal(EngineCard.packaged({id:'pinned',registered:true,version:'v1'}),true,'a row that pins a version a scout installs is a package, its source unnamed or not');
  // «How it works» of an update names «Update…» and the llama.cpp panel: an engine of no package has neither, and is not offered the guide.
  const guided=new EngineCard({catalog,standing,machines:(id)=>`M:${id}`,comments,fleet:()=>FLEET,fleetState:()=>'read',updateGuide:{open:()=>false,html:()=>''}});
  assert.ok(guided.machinesHtml(rows[0]).includes('data-t="engines-update-guide-toggle"'),'llama.cpp, a package: the guide is offered');
  assert.ok(!guided.machinesHtml(rows.find((r)=>r.id==='ollama')).includes('data-engines-update-guide'),'negative: Ollama, no package: no guide to updating one');
}
assert.equal(card.choose('comments'),true);shown=[];html=card.html();
assert.ok(html.includes('data-t="engines-card-panel" data-t-id="comments" aria-label="Comments"><div class="engines-comments" data-engines-comments>F:llama-server</div></div>'),
  'the comments\' tab holds the engine\'s feed');
assert.ok(!html.includes('data-engines-pinned')&&!shown.length,'negative: the pinned and the machines stand in their own tab, not here');
card.choose('machines');
assert.equal(card.choose('nope'),false,'negative: a word that names no tab is refused');assert.equal(card.tab,'machines');
assert.equal(card.choose('params'),true);html=card.html();
// #651 step 5.4c: its bindings are the commands of the aliases its engine IDs hold, not the meanings of the dictionary that name it (the
// catalog's stale dictionary names llama.cpp twice, and is not read).
assert.ok(html.includes('data-t="engines-card-params" data-t-state="bound">Parameter bindings: 4</p>'),'the commands of the aliases on its IDs');
assert.ok(html.includes('data-engine-parameters="llama-server"')&&html.includes('data-t="engines-card-params-open"'),'the way to its column on /params');
catalog.selected='ollama';html=card.html();
assert.ok(html.includes('class="engines-empty" data-t="engines-card-params" data-t-state="none"')&&html.includes(esc(en.enginesParamsHint))
  &&html.includes('data-engine-parameters="ollama"'),'an engine no alias says a command for says so in a place of its own, with the way in');
catalog.selected='llama-server';
for(const [state,error,words] of [['asking','',en.engineIdsReading],['failed','HTTP 502',"HTTP 502"],['failed','',en.engineIdsUnread]]){
  Object.assign(IDS,{state,known:false,error});html=card.html();
  assert.ok(html.includes(`data-t="engines-card-params" data-t-state="${state==='asking'?'reading':'failed'}">${esc(words)}</p>`)
    &&html.includes('data-t="engines-card-params-open"')&&!html.includes('Parameter bindings'),
    `negative: the IDs ${state}${error?' with words':''} — no figure, never a 0; their own words and the way in`);
}
Object.assign(IDS,{state:'read',known:true,error:''});
shown=[];card.choose('about');html=card.html();
assert.ok(html.includes('data-t="engine-catalog-editor"')&&html.includes('data-t="engine-catalog-note"'),'the editor of its name and notes, as it was');
assert.deepEqual(shown,[],'the machines are not drawn under another tab');
// The passport and the way out (issue #298, variant А): the facts of the engine in a passport of their own, the fields under them, and the
// removal below both — it used to stand among the facts, above the fields a hand reaches for.
rows[0].license='MIT';rows[0].added={from:'link',by:'owner',at:1700000000,link:{url:'https://example.test/maya',tag:'v1',commit:'de96dcbf6dd400'},
  agreed:[{spdx:'MIT',version:'v1',by:'owner',at:1700000000}]};
catalog.selected='llama-server';card.choose('about');html=card.html();
assert.ok(html.includes('data-t="engines-card-provenance" data-t-state="said"')&&html.includes(`>${esc(en.enginesPassLicense)}<`),'the passport, with the word of each row in its own column');
assert.ok(!/engines-pass dt">[^<]*License<\/dt><dd>[^<]*License/.test(html),'negative: the word of a row is not said again inside its value');
assert.ok(html.includes('>owner, ')&&html.includes('<a href="https://example.test/maya"')&&html.includes('de96dcbf6dd4'),'who added it, said once; the repository is a way in, not a line of text, with the commit it was read at');
assert.ok(html.includes(`>${esc(en.enginesPassConsent).replace('{license}','MIT')}<`)&&html.includes('>v1: owner, '),'the licence agreed to names itself, and its value says of which version and who agreed');
assert.ok(html.includes('data-t="engines-card-danger"')&&html.includes('data-t="engines-card-remove"'),'the way out stands in a zone of its own');
assert.ok(html.indexOf('data-t="engines-card-danger"')>html.indexOf('data-t="engine-catalog-save"'),'and below the fields: negative: it is not one more of them above');
delete rows[0].license;delete rows[0].added;
html=card.html();
assert.ok(!html.includes('engines-card-danger')&&!html.includes('engines-card-provenance'),'an engine the caravan does not keep says none of it, and has nothing to remove');
rows[3].added={from:'before',agreed:[]};catalog.selected='vortex';card.choose('about');html=card.html();
assert.ok(html.includes('engines-card-danger')&&html.includes('data-engine-delete="vortex"'),'a group the caravan made is taken away in the same zone, not in the middle of the form');
delete rows[3].added;
role='viewer';card.choose('about');assert.ok(!card.html().includes('engines-card-danger'),'negative: a viewer is not offered the way out');role='admin';
card.choose('machines');
// The notes: the owner's said, else the engine's own description, by the one rule.
catalog.selected='vortex';html=card.html();
assert.ok(html.includes('data-t="engines-card-note" data-t-state="said"')&&html.includes(en.engineGroupNote)&&html.includes('Owner &lt;note&gt;'));
assert.ok(html.includes('<span class="ui-win-mark" aria-hidden="true">◌</span>'),'an engine with no icon wears the neutral mark');
assert.ok(html.includes('data-t="engines-card-band" data-t-state="group"')&&html.includes(en.engineGroupNoLaunch),'a catalog group runs nowhere, and says so');
assert.ok(html.includes(en.enginesMachinesGroup),'its machines\' tab says why there are none');
assert.ok(html.includes('<div class="engines-pinned" data-engines-pinned></div><p class="machine-side-none">'),'a group keeps comments too: their pinned stand over its words');
assert.ok(!shown.includes('vortex'),'negative: no machines are drawn for a group that runs nothing');
const inferssd={id:'inferssd',name:null,labelKey:'runnerInferssd',noteKey:'runnerInferssdNote',registered:true,icon:'💽'};
rows.push(inferssd);catalog.selected='inferssd';html=card.html();
assert.ok(html.includes('data-t="engines-card-note" data-t-state="default"')&&!html.includes(`>${en.engineGroupNote}<`),'the engine\'s own description, unlabelled as the owner\'s');
assert.ok(html.includes('data-t="engines-card-band" data-t-state="unknown"')&&html.includes(en.enginesBandNotShown),'an engine no report says: its place is not shown, not «0 of 3»');
rows.pop();
// The band through the picture's states.
catalog.selected='ollama';
const bandOf=()=>card.bandHtml(rows.find((r)=>r.id===catalog.selected));
picture='asking';assert.ok(bandOf().includes('data-t-state="reading"')&&bandOf().includes(esc(en.enginesMachinesReading)));
picture='failed';assert.ok(bandOf().includes('data-t-state="failed"')&&bandOf().includes('HTTP 502')&&bandOf().includes('ui-band--bad'),'a failed reading in its own words');
picture='read';assert.ok(bandOf().includes('Machines with the engine: 1 of 3'));
const none=new EngineCard({catalog,standing:(id)=>EngineStanding.of(id,{runners:RUNNERS,nodes:[],read:'read'}),comments});
assert.ok(none.bandHtml(rows[1]).includes('data-t-state="none"')&&none.bandHtml(rows[1]).includes(en.headerMachinesNone),'no machine: the bar\'s own words');
const nowhere=new EngineCard({catalog,standing:(id)=>EngineStanding.of(id,{runners:RUNNERS,nodes:[NODES[1]],read:'read'}),comments});
assert.ok(nowhere.bandHtml(rows[1]).includes('data-t-state="absent"')&&!nowhere.bandHtml(rows[1]).includes('ui-band--good'),'installed nowhere: zero, quietly, not good');
assert.ok(!bandOf().includes('<button'),'no main button yet: what it would do comes with the installer (issue #222)');
// A new group: the card is its form.
catalog.clicked({closest:(s)=>s==='[data-engine-add]'?{dataset:{}}:null});html=card.html();
assert.ok(html.includes('data-t="engines-card" data-t-state="adding"')&&html.includes(`<strong class="ui-win-title">${en.engineCatalogAdd}</strong>`)&&html.includes('data-engine-cancel'));
assert.ok(!html.includes('data-t="engines-card-tab"'),'negative: a group not saved yet has no tabs');
console.log('engines layout: standing, groups, jobs, the list and the card of variant А OK');
'''
        probe = ROOT / "scripts/.probe_engines_layout.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"}, capture_output=True, text=True, timeout=60)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(EnginesLayoutPins().run())
