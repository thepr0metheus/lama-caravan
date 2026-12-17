#!/usr/bin/env python3
"""«＋ Add by link» on /engines (issue #224, the mockup «Добавить движок по ссылке»), by value on the real modules: the five steps of the
dialog (engine-add.js EngineAdd — what it asks of the controller and what it keeps of the answers; engine-add-view.js EngineAddView — how
each step is drawn), the groups the list puts an engine in once the caravan keeps the engines added to it (engine-groups.js
EngineGroups.shelf, EngineStanding.anywhere and .assemblies), the words a package says of itself (engine-words.js EngineWords), what the
machines installed from the packages (engine-installed.js EngineInstalled), the card's band with its one main button and the engine's
provenance (engine-card.js), and the column /params gives an engine (EngineGroups.column).

Each rule has its negative: a licence not agreed to adds nothing, a machine whose scout cannot do it is not offered, a package that does
not read is said by its place and goes no further, «installed nowhere» is said only of a picture that came, an engine not added has no
column, a package that said no words of a language says English, and a package that said none says none.

Run: python3 scripts/test_js_engine_add.py
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class EngineAddPins:
    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
const en=(await import('../static/js/i18n/en.js')).default;
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>String(en[key]||key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`),
 'i18n.errorWords':(error)=>String(error?.message??error),
 'dialogs.appConfirm':async()=>true
};
const {EngineAdd}=await import('../static/js/engine-add.js');
const {EngineAddView}=await import('../static/js/engine-add-view.js');
const {EngineGroups}=await import('../static/js/engine-groups.js');
const {EngineStanding}=await import('../static/js/engine-standing.js');
const {EngineWords}=await import('../static/js/engine-words.js');
const {EngineInstalled}=await import('../static/js/engine-installed.js');
const {EngineCard}=await import('../static/js/engine-card.js');
const {cellRunnerId}=await import('../static/js/model-jobs.js');
const esc=(s)=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');

const COMMIT='0123456789abcdef0123456789abcdef01234567';
const URL='https://example.org/forge/fast-engine';
const MACHINES=[
 {hostId:'hotel',name:'Hotel',online:true,scoutVersion:'2.58.0',installs:true,looks:true,cells:true,installed:[{engine:'fast-engine',version:'v2',state:'installed'}]},
 {hostId:'sierra',name:'Sierra',online:true,scoutVersion:'2.56.0',installs:true,looks:false,cells:true,installed:[{engine:'fast-engine',version:'v1',state:'failed'}]},
 {hostId:'proton',name:'Proton',online:true,scoutVersion:'2.58.0',installs:false,looks:true,cells:false,installed:null},
 {hostId:'charlie',name:'Charlie',online:false,scoutVersion:'',installs:false,looks:false,cells:true,installed:null},
 {hostId:'foxtrot',name:'Foxtrot',online:true,scoutVersion:'2.55.0',installs:false,looks:false,cells:true,installed:null}];
// The versions of the scout a look and an install take, as GET /api/engines/installed says them: the page keeps no copy of its own.
const NEEDS={looks:'2.58.0',installs:'2.56.0'};
const CHECK={ok:true,engine:'fast-engine',license:'MIT',licenseModels:'weights are CC-BY-4.0',copyleft:false,version:'v2',jobs:['llm'],
 name:{en:'Fast engine',ru:'Быстрый движок'},about:{en:'A fork.'},needs:{tools:['cmake']},
 commands:['$ git -c init.defaultBranch=caravan init -q','$ sh -c cmake -B build']};
const LOOK={ok:true,hostId:'hotel',found:'draft',engine:'fast-engine',added:false,toml:'format = 1\n',editable:true,
 gaps:[{at:'start.command',says:'the line that starts its server'}],check:CHECK,brief:'the words for an agent',
 look:{url:URL,tag:'v2',commit:COMMIT,tags:[],moreTags:0,files:['LICENSE'],license:{file:'LICENSE',spdx:'MIT'},readme:null}};

// A controller that answers each path as the test says, and keeps what was asked.
const asked=[];let answers={};
const call=async(path,opts={})=>{asked.push([path,opts.body??null]);const said=answers[path.split('?')[0]];
 if(said instanceof Error) throw said; return typeof said==='function'?said(opts.body,path):said;};
const clock={timers:[],setInterval(fn){this.timers.push(fn);return this.timers.length;},clearInterval(id){this.timers[id-1]=null;}};
let painted=0,changed=0;
const add=new EngineAdd({call,machines:()=>MACHINES,needs:(what)=>NEEDS[what]||null,changed:()=>{changed++;},paint:()=>{painted++;},clock});
const view=new EngineAddView(add);

// ── Step 1: the link and the machine whose scout looks.
add.start();
assert.equal(add.open,true);assert.equal(add.step,'link');
assert.equal(add.lookHost,'hotel','the first machine whose scout looks');
assert.deepEqual(add.lookers().map((m)=>m.hostId),['hotel','proton'],'a scout of 2.58.0 looks, a Mac\'s too: it has git');
assert.deepEqual(add.installers().map((m)=>m.hostId),['hotel','sierra'],'one that only reports installs nothing');
assert.equal(add.can('inspect'),false,'negative: no link, no look');
add.url=URL;assert.equal(add.can('inspect'),true);
let html=view.html();
assert.ok(html.includes('data-t="engine-add-step" data-t-id="link" data-t-state="current"')&&html.includes('data-t-id="install" data-t-state="ahead"'));
assert.ok(html.includes('data-t="engine-add-machine" data-t-id="sierra"')&&html.includes(esc(en.engineAddMachineOldScout.replace('{version}','2.56.0').replace('{need}','2.58.0'))),
  'a scout too old to look is drawn, and why: the version the controller says it takes');
assert.ok(/data-t-id="charlie" disabled/.test(html)&&html.includes(en.engineAddMachineAway),'a machine away is no choice, and says it');
answers['/api/engines/inspect']=async(body)=>({...LOOK});
await add.inspect();
assert.deepEqual(asked.at(-1),['/api/engines/inspect',{hostId:'hotel',url:URL}],'no tag said: the newest, the controller\'s to pick');
assert.equal(add.step,'describe');assert.equal(add.toml,'format = 1\n');assert.equal(add.engine,'fast-engine');

// ── Step 2: the description, its gaps, its check; the words for an agent.
html=view.html();
assert.ok(html.includes('data-t="engine-add-found" data-t-state="draft"')&&html.includes(esc(en.engineAddFoundDraft)));
assert.ok(html.includes('data-t="engine-add-gaps"')&&html.includes('<code>start.command</code>'),'a draft says its gaps');
assert.ok(html.includes('data-t="engine-add-check" data-t-state="ok"')&&html.includes('Fast engine'),'the check: the package reads, by its own name');
assert.ok(!/data-engine-add-act="next"[^>]*disabled/.test(html),'a package that reads goes on');
add.briefOpen=true;html=view.html();
assert.ok(html.includes('data-t="engine-add-brief-text"')&&html.includes('the words for an agent'),'the words for an agent, ready to copy');
answers['/api/engines/check']=async(body)=>({ok:true,brief:'new words',check:{ok:false,error:'caravan-engine.toml: words.name: a field the format makes a package say',at:'words.name',why:'required',detail:''}});
add.answer='format = 1\n[engine]\nid = "fast-engine"\n';
await add.useAnswer();
assert.deepEqual(asked.at(-1),['/api/engines/check',{toml:'format = 1\n[engine]\nid = "fast-engine"\n',link:{url:URL,tag:'v2',commit:COMMIT}}],
  'the agent\'s answer goes into the editor and is checked against the link looked at');
html=view.html();
assert.ok(html.includes('data-t="engine-add-check" data-t-state="refused"')&&html.includes('<code>words.name</code>'),'a refusal by its place');
assert.equal(add.can('next'),false,'negative: a package that does not read goes no further');
add.next();assert.equal(add.step,'describe');
assert.equal(add.look.brief,'new words','the words for an agent follow the text');
answers['/api/engines/check']=async()=>({ok:true,brief:'b',check:CHECK});
await add.recheck();add.next();assert.equal(add.step,'license');
add.back();assert.equal(add.step,'describe','a step back from the licence: the description');add.next();assert.equal(add.step,'license');

// ── Step 3: the licence and what the scout runs; the consent.
html=view.html();
assert.ok(html.includes('data-t="engine-add-license"')&&html.includes('>MIT<'),'the licence');
assert.ok(html.includes('data-t="engine-add-commands"')&&html.includes(esc('$ sh -c cmake -B build')),'what the scout will run, before it runs');
assert.ok(html.includes('data-t="engine-add-needs"')&&html.includes('programs: cmake'),'what the machine must have');
assert.ok(html.includes('data-t="engine-add-agree"'),'the consent');
assert.equal(add.can('add'),false,'negative: a licence not agreed to adds nothing');
await add.add();assert.equal(asked.filter(([path])=>path==='/api/engines/add').length,0,'nothing went');
add.agreed=true;
answers['/api/engines/add']=async(body)=>({ok:true,engine:'fast-engine',added:{from:'link',by:'owner',at:1,agreed:[{spdx:'MIT',version:'v2',by:'owner',at:1}]}});
await add.add();
assert.deepEqual(asked.at(-1),['/api/engines/add',{toml:'format = 1\n[engine]\nid = "fast-engine"\n',link:{url:URL,tag:'v2',commit:COMMIT},license:{spdx:'MIT',version:'v2'}}],
  'the package, its link, and the licence agreed to as it was shown');
assert.equal(add.step,'machine');assert.equal(changed,1,'the page reads its rows again');
assert.equal(add.consented(),true,'agreed to at this version');
add.back();assert.equal(add.step,'machine','negative: added, there is no way back to a licence agreed to already');

// ── Step 4: the machine; Step 5: the install's log.
assert.equal(add.installHost,'hotel');
html=view.html();
assert.ok(/data-t-id="proton" disabled/.test(html)&&html.includes(en.engineAddMachineReportsOnly),'a scout that only reports installs nothing, and says it');
assert.ok(/data-t-id="foxtrot" disabled/.test(html)&&html.includes(esc(en.engineAddMachineOldScout.replace('{version}','2.55.0').replace('{need}','2.56.0'))),
  'a scout too old to install: the version an install takes');
answers['/api/engines/install']=async()=>({ok:true,job:{running:true,lines:[]},trial:'planned'});
// The version's trial (#223): the scout starts it by itself once the install stands whole, and the dialog follows it.
const VERDICT={engine:'fast-engine',version:'v2',tag:'fast-engine@v2',job:'llm',model:'m/a/q.gguf',state:'passed',why:'',startedAt:1,endedAt:9,
  on:{card:0,name:'RTX 3090'},figures:{healthSeconds:6.5,askSeconds:0.4,vramMiB:[{card:0,mib:1500}],ramMiB:null},caches:[],answer:'Hello.',log:[]};
let trialBeats=0;
answers['/api/engines/trial-status']=async()=>{trialBeats++;return trialBeats===1?{running:true,tag:'fast-engine@v2',lastLine:'healthy on /health after 6.5 s',lines:['healthy on /health after 6.5 s'],next:1}
  :{running:false,done:true,rc:0,tag:'fast-engine@v2',lines:['the trial of fast-engine@v2 passed'],next:2,verdict:VERDICT};};
let beats=0;
answers['/api/engines/install-status']=async(body,path)=>{beats++;return beats===1?{running:true,lines:['$ git init'],next:1}:{running:false,done:true,rc:0,lines:['installed'],next:2};};
await add.install();
assert.deepEqual(asked.find(([path])=>path==='/api/engines/install')[1],{hostId:'hotel',engine:'fast-engine'});
await new Promise((r)=>setImmediate(r));
assert.equal(add.step,'install');assert.equal(add.ended(),'running');
assert.ok(asked.some(([path])=>path==='/api/engines/install-status?hostId=hotel&since=0'),'the log from its first line');
await clock.timers.find(Boolean)();
assert.ok(asked.some(([path])=>path==='/api/engines/install-status?hostId=hotel&since=1'),'then from where it stood');
assert.deepEqual(add.lines,['$ git init','installed']);assert.equal(add.ended(),'installed');
assert.ok(add.installJob.timer===null&&add.trials.job.timer!==null,'the install\'s beat stops when the install ends; the trial\'s begins');
await new Promise((r)=>setImmediate(r));
assert.ok(asked.some(([path])=>path==='/api/engines/trial-status?hostId=hotel&since=0'),'installed whole: the trial its scout runs is followed');
html=view.html();
assert.ok(html.includes('data-t="engine-add-ended" data-t-state="installed"')&&html.includes('data-t="engine-add-trial" data-t-state="running"')
  &&html.includes(esc(en.engineUpdateTrialRunning.replace('{version}','v2').replace('{machine}','Hotel').replace('{line}','healthy on /health after 6.5 s'))),
  'installed, and the trial that runs after it said with its last line — not drawn as passed before it has');
await clock.timers.find(Boolean)();
html=view.html();
assert.ok(html.includes('data-t="engine-add-trial" data-t-state="passed"')&&html.includes('data-t="engine-add-trial-figures"')
  &&html.includes(esc(en.enginesTrialRam.replace('{mib}','—'))+' ('+esc(en.enginesTrialUnweighed)+')'),
  'the trial passed: its answer, what it weighed, and the memory it did not weigh said as not weighed, never 0');
assert.ok(changed>0&&add.trials.job.timer===null,'the page reads its rows again once the trial ended, and its beat stops');
// A machine that does not answer, and an install its scout no longer says, are said so: neither is drawn as an install that runs.
answers['/api/engines/install-status']=async()=>({ok:false,error:'hotel: the scout did not answer in 10 s'});
add.follow();await new Promise((r)=>setImmediate(r));
assert.equal(add.ended(),'unanswered');assert.notEqual(add.timer,null,'asked again while it does not answer');
html=view.html();
assert.ok(html.includes('data-t="engine-add-ended" data-t-state="unanswered"')&&html.includes(esc('hotel: the scout did not answer in 10 s')),
  'the machine\'s silence, in its words');
answers['/api/engines/install-status']=async()=>({running:false,done:false,rc:null,lines:[],next:0});
await clock.timers.find(Boolean)();
assert.equal(add.ended(),'lost');assert.equal(add.timer,null,'no beat for an install that is gone');
html=view.html();
assert.ok(html.includes('data-t="engine-add-ended" data-t-state="lost"')&&html.includes(esc(en.engineAddInstallLost.replace('{machine}','Hotel'))),
  'an install its scout no longer says');
add.job={running:false,done:true,rc:1,error:'cmake: not found'};
assert.ok(view.html().includes('data-t-state="failed"')&&view.html().includes('cmake: not found'),'a failed install, in its words');
add.close();assert.equal(add.open,false);assert.equal(view.html(),'');

// A link to a repository of the catalog's own: its package, read-only, added with the link it was looked at.
answers['/api/engines/inspect']=async()=>({...LOOK,found:'catalog',engine:'whisper',editable:false,
 engines:[{id:'whisper',icon:'',labelKey:'',aboutKey:'',name:{en:'whisper'},about:{},version:'v1.7',added:false}],
 toml:'[engine]\nid = "whisper"\n',gaps:[],check:{...CHECK,engine:'whisper'}});
add.start();add.url=URL;await add.inspect();
assert.equal(add.step,'describe','one engine of the catalog: no choice, its description');
assert.deepEqual(add.choices(),[],'negative: one engine is no choice');
assert.ok(/data-t="engine-add-editor"[^>]* readonly/.test(view.html()),'the catalog\'s package is not edited here');
add.next();add.agreed=true;
answers['/api/engines/add']=async()=>({ok:true,engine:'whisper',added:{from:'link',agreed:[{spdx:'MIT',version:'v2'}]}});
await add.add();
assert.deepEqual(asked.at(-1),['/api/engines/add',{engine:'whisper',license:{spdx:'MIT',version:'v2'},link:{url:URL,tag:'v2',commit:COMMIT}}],
  'the catalog\'s engine by its id, with the link and the licence agreed to');
add.close();

// A repository that is several engines of the catalog: the first step asks which one — one at a time, each with its licence.
const WHISPER={id:'whisper',icon:'🎙️',labelKey:'',aboutKey:'runnerWhisperBenefits',name:{en:'whisper'},about:{},version:'v1.7',added:false};
const FAST={id:'whisper-fast',icon:'',labelKey:'',aboutKey:'',name:{en:'Whisper fast'},about:{en:'A faster fork.'},version:'v2',added:false};
const ENTRY={from:'catalog',by:'owner',at:1,agreed:[]};
let engines=[WHISPER,FAST];
answers['/api/engines/inspect']=async(body)=>({...LOOK,found:'catalog',engine:body.engine||engines.find((one)=>!one.added)?.id||'whisper',
 engines,editable:false,toml:`[engine]\nid = "${body.engine||'whisper'}"\n`,gaps:[],check:{...CHECK,engine:body.engine||'whisper'}});
add.start();add.url=URL;await add.inspect();
assert.equal(add.step,'link','several engines: the choice comes first');
assert.equal(add.chosen,'whisper','the first of the catalog\'s order, chosen');
html=view.html();
assert.ok(html.includes('data-t="engine-add-choice"')&&html.includes(esc(en.engineAddChoiceLegend)),'which engine to add, asked');
assert.ok(/data-t-id="whisper" data-t-state="free" checked/.test(html),'the one chosen, checked');
assert.ok(html.includes('whisper</strong>')&&html.includes(esc(en.runnerWhisperBenefits)),'the package names the engine and the dictionary supplies the description');
assert.ok(html.includes('Whisper fast')&&html.includes('A faster fork.')&&html.includes(esc(en.engineAddChoiceVersion.replace('{version}','v2'))),
  'by its own words, with its version');
assert.ok(html.includes('data-engine-add-act="proceed"')&&!/data-engine-add-act="proceed"[^>]*disabled/.test(html),'on with the one chosen');
add.choose('whisper-fast');assert.equal(add.chosen,'whisper-fast');
add.choose('nope');assert.equal(add.chosen,'whisper-fast','negative: no such engine is chosen');
await add.proceed();
assert.deepEqual(asked.at(-1),['/api/engines/inspect',{hostId:'hotel',url:URL,engine:'whisper-fast'}],'the one chosen looked at');
assert.equal(add.step,'describe');assert.equal(add.engine,'whisper-fast','and read: its description, its licence');
add.back();assert.equal(add.step,'link','back to the choice');
add.choose('whisper');const looks=asked.filter(([path])=>path==='/api/engines/inspect').length;
await add.proceed();assert.equal(asked.filter(([path])=>path==='/api/engines/inspect').length,looks+1,'another engine: looked at again');
add.close();
// One in the caravan already is offered, said so, and not chosen.
engines=[{...WHISPER,added:ENTRY},FAST];
add.start();add.url=URL;await add.inspect();
assert.equal(add.chosen,'whisper-fast','the first not added');
html=view.html();
assert.ok(/data-t-id="whisper" data-t-state="added" disabled/.test(html)&&html.includes(esc(en.engineAddChoiceAdded)),'in the caravan: said, not chosen');
add.choose('whisper');assert.equal(add.chosen,'whisper-fast','negative: one in the caravan is not chosen');
assert.ok(!html.includes('engine-add-choice-all-added'),'negative: one is still to add');
const lookedAt=asked.filter(([path])=>path==='/api/engines/inspect').length;
await add.proceed();
assert.equal(asked.filter(([path])=>path==='/api/engines/inspect').length,lookedAt,'the one read already is not looked at again');
assert.equal(add.step,'describe');add.back();
// All of them in the caravan: said plainly, and nothing goes on.
engines=[{...WHISPER,added:ENTRY},{...FAST,added:ENTRY}];
await add.inspect();
html=view.html();
assert.ok(html.includes('data-t="engine-add-choice-all-added"')&&html.includes(esc(en.engineAddChoiceAllAdded)),'every engine added, said');
assert.equal(add.can('proceed'),false,'negative: none to add');
assert.ok(/data-engine-add-act="proceed"[^>]*disabled/.test(html));
add.url='https://example.org/forge/another';
assert.deepEqual(add.choices(),[],'negative: another link typed: the choice of the last look is not offered');
add.close();

// ── A card opens it at the step its engine needs.
answers['/api/engines/package']=async()=>({ok:true,engine:'moonshine',from:'catalog',toml:'x',check:{...CHECK,engine:'moonshine',version:'0.1.6'}});
await add.startFor({id:'moonshine',added:false});
assert.equal(add.step,'license','not added: its licence first');
await add.startFor({id:'moonshine',added:{from:'before',agreed:[{spdx:'MIT',version:'0.1.6',by:'o',at:1}]}});
assert.equal(add.step,'machine','added and agreed to at its version: the machine');
await add.startFor({id:'moonshine',added:{from:'before',agreed:[{spdx:'MIT',version:'0.1.5',by:'o',at:1}]}});
assert.equal(add.step,'license','agreed to at another version: its licence again');
const notFound=Object.assign(new Error('no package'),{status:404});
answers['/api/engines/package']=notFound;
await add.startFor({id:'llama-server',added:false});
assert.equal(add.step,'license');assert.equal(add.check.license,null,'an engine of the program says no licence');
assert.equal(add.installable(),false,'and installs nothing');
add.installHost='hotel';assert.equal(add.can('install'),false,'negative: nothing to install, whatever the machine');
answers['/api/engines/add']=async(body)=>({ok:true,engine:'llama-server',added:{from:'catalog',agreed:[]}});
await add.add();
assert.deepEqual(asked.at(-1),['/api/engines/add',{engine:'llama-server',license:null}],'added with no licence to agree to');
assert.ok(view.html().includes('data-t="engine-add-not-installable"'),'no install button for what the caravan does not install');
answers['/api/engines/package']=Object.assign(new Error('the scout said no'),{status:502});
await add.startFor({id:'x',added:false});
assert.equal(add.error,'the scout said no','a failure is said in its words');

// ── The window's two places: the step scrolls in it, the step's buttons do not (#249).
// Where an element of the window's markup stands, as the browser would see it: the classes of the box that holds it.
const holder=(h,needle)=>{const stack=[];const re=/<(\/?)([a-z][\w-]*)((?:"[^"]*"|[^">])*?)(\/?)>/gi;let m;
  while((m=re.exec(h))){const[,close,tag,attrs,self]=m;
    if(close){stack.pop();continue;}
    if(attrs.includes(needle))return stack.at(-1)||'(the page)';
    if(self||/^(input|img|br|hr|meta|link|source)$/i.test(tag))continue;
    const cls=/(?:^|\s)class="([^"]*)"/.exec(attrs);
    stack.push(tag+(cls?cls[1].trim().split(/\s+/).map((c)=>`.`+c).join(''):''));}
  return '(nowhere)';};
const boxOf=(h)=>`<div class="modal engine-add" data-engine-add-box>${h}</div>`;
for(const step of EngineAdd.STEPS){
  add.step=step;add.guideOpen=false;add.briefOpen=true;
  const h=boxOf(view.html());
  assert.ok(h.includes('class="engine-add-actions"'),`the ${step} step has its buttons`);
  assert.equal(holder(h,'class="engine-add-actions"'),'div.modal.engine-add',
    `the buttons of the ${step} step are the window's footer, not the body's: the body scrolls, they do not`);}
add.guideOpen=true;
assert.equal(holder(boxOf(view.html()),'class="engine-add-actions"'),'div.modal.engine-add',
  'and the way out of «How it works», whose text is the longest of all, stands the same way');
add.guideOpen=false;

// ── The groups of the list, where an engine stands.
const RUNNERS=[{id:'llama-server'},{id:'ollama',engineCell:true}];
const shelf=(row,anywhere=()=>null)=>EngineGroups.shelf(row,RUNNERS,anywhere);
assert.equal(shelf({id:'vllm',registered:true,added:false}),'catalog','not added: in the catalog');
assert.equal(shelf({id:'vllm',registered:true,added:{}},()=>true),'stands');
assert.equal(shelf({id:'vllm',registered:true,added:{}},()=>false),'nowhere');
assert.equal(shelf({id:'vllm',registered:true,added:{}}),'added','negative: while nothing is read, «nowhere» is not said');
assert.equal(shelf({id:'ollama',registered:true}),'foreign','the user\'s own');
assert.equal(shelf({id:'fast',registered:false,package:'link',added:{}},()=>true),'stands','a package by link is an engine');
assert.equal(shelf({id:'vortex',registered:false}),'group');
assert.deepEqual([EngineGroups.column({added:false}),EngineGroups.column({added:{}}),EngineGroups.column({id:'vortex'})],[false,true,true],
  'a column on /params for every engine but one not added');
assert.deepEqual(EngineGroups.jobs({id:'fast',registered:false,package:'link',jobs:['tts','llm','chat']}),['llm','tts'],
  'a package by link says its jobs, in the vocabulary\'s order and words alone');

// ── Where an engine stands: a report, an install, an assembly; null before the picture.
const nodes=[{id:'hotel',servers:[{slotConfig:{RUNNER:'vllm'}},{slotConfig:{}},{}]}];
const anywhere=(id,read='read',installed=MACHINES)=>EngineStanding.anywhere(id,{runners:RUNNERS,nodes,read,installed,runnerOf:cellRunnerId});
assert.equal(anywhere('vllm'),true,'an assembly of it on a machine');
assert.equal(anywhere('llama-server'),true,'a config that names no runner is llama.cpp\'s');
assert.equal(anywhere('fast-engine'),true,'a version of its package installed');
assert.equal(anywhere('whisper'),false,'nothing of it anywhere');
assert.equal(anywhere('vllm','asking'),null,'negative: a picture not read says nothing');
assert.equal(EngineStanding.assemblies('vllm',nodes,cellRunnerId),1);
assert.equal(anywhere('fast-engine','read',[{installed:[{engine:'fast-engine',state:'failed'}]}]),false,'a failed install stands nowhere');

// ── A package's own words.
assert.equal(EngineWords.of({en:'Fast',ru:'Быстрый'},'ru'),'Быстрый');
assert.equal(EngineWords.of({en:'Fast',ru:'Быстрый'},'de'),'Fast','a language it did not say: English');
assert.equal(EngineWords.of({},'ru'),null,'negative: no words said, none made up');
assert.equal(EngineWords.of(null,'ru'),null);
assert.equal(EngineGroups.label({id:'fast',words:{name:{en:'Fast'}}}),'Fast','a package by link named by its own words');

// ── What the machines installed.
const installed=new EngineInstalled({get:async()=>({ok:true,machines:MACHINES,needs:NEEDS})});
assert.equal(installed.installs('fast-engine'),null,'negative: before the reading, no figure');
assert.equal(installed.need('looks'),null,'negative: before the reading, no version');
await installed.load();
assert.deepEqual(installed.installs('fast-engine'),{n:1,m:5});
assert.deepEqual([installed.need('looks'),installed.need('installs'),installed.need('other')],['2.58.0','2.56.0',null],'the controller\'s versions');
assert.deepEqual(installed.versions('fast-engine'),[{machine:'Hotel',hostId:'hotel',version:'v2',state:'installed'},
 {machine:'Sierra',hostId:'sierra',version:'v1',state:'failed'}],'every version a machine reports; a failed one stands nowhere (1 of 5)');
// Every machine the controller asked, each with what it says of the package (issue #298): the card draws a row for each of them, so a
// machine that was asked and holds nothing is not the same as one whose scout keeps silent about its installs. Since #306 each with all
// its versions of the package and what its assemblies start on (`use`, null where the controller says nothing of it).
const said=(one)=>`${one.hostId}:${one.said?(one.versions.map((v)=>`${v.version}/${v.state}`).join(',')||'absent'):'silent'}`;
assert.deepEqual(installed.fleet('fast-engine').map(said),['hotel:v2/installed','sierra:v1/failed','proton:silent','charlie:silent','foxtrot:silent'],
  'the two that answer with a version, the three whose scouts say nothing of their installs');
assert.deepEqual(installed.fleet('fast-engine')[0],{machine:'Hotel',hostId:'hotel',said:true,versions:[{version:'v2',state:'installed',error:''}],
  use:null,online:true,installs:true,looks:true,scoutVersion:'2.58.0',tries:false,trials:{},installers:{},trial:null,job:null},
  'a machine as the card and the update window read it: a scout that says no trial runs none, keeps none, and has no trial job (#223), nor an install job (#227); the controller names no installer of its versions (#330)');
assert.deepEqual(installed.fleet('no-such-engine').map(said),
  ['hotel:absent','sierra:absent','proton:silent','charlie:silent','foxtrot:silent'],
  'a machine that lists its packages and does not list this one says nothing is there; one that lists nothing is not made to say so');
assert.deepEqual(installed.fleet('fast-engine').length,installed.installs('fast-engine').m,'as many rows as the figure of machines asked counts');
const failed=new EngineInstalled({get:async()=>{throw new Error('HTTP 502');}});
await failed.load();assert.deepEqual([failed.state,failed.machines(),failed.installs('x'),failed.need('looks')],['failed',[],null,null],'a reading that failed says nothing');

// ── The card's band and the engine's provenance.
let role='admin';
const catalog={admin:()=>role==='admin',current:()=>null,count:()=>0,editor:()=>'',adding:false};
const comments={count:()=>null,feedHtml:()=>'',pinnedHtml:()=>''};
const card=new EngineCard({catalog,comments,assemblies:(id)=>id==='vllm'?3:0,installs:(id)=>installed.installs(id),anywhere:()=>false,
  fleet:(id)=>installed.fleet(id),fleetState:()=>installed.state,fleetWords:()=>installed.error});
let band=card.bandHtml({id:'vllm',registered:true,added:false});
assert.ok(band.includes('data-t-state="catalog"')&&band.includes('3 — their engine is not added'),'not added, and its assemblies wait for it');
assert.ok(band.includes('data-engines-act="add"'),'its main button adds it');
role='viewer';assert.ok(!card.bandHtml({id:'vllm',registered:true,added:false}).includes('<button'),'negative: a viewer has no button');role='admin';
band=card.bandHtml({id:'fast-engine',registered:false,package:'link',added:{},version:'v2'});
assert.ok(band.includes('data-t-state="stands"')&&band.includes('1 of 5')&&band.includes('data-engines-act="install"'),'installed on one machine of five');
role='viewer';assert.ok(!card.bandHtml({id:'fast-engine',registered:false,package:'link',added:{},version:'v2'}).includes('data-engines-act'),
  'negative: nor an install button for a viewer');role='admin';
band=card.bandHtml({id:'whisper',registered:false,package:'link',added:{}});
assert.ok(band.includes('data-t-state="nowhere"')&&!band.includes('data-engines-act'),'added, nowhere — and no install for a package that says no source');
band=card.bandHtml({id:'fast-engine',registered:false,package:'link',added:{},unreadable:'caravan-engine.toml: format: a version of the format this caravan does not read'});
assert.ok(band.includes('data-t-state="unreadable"')&&band.includes('ui-band--bad'),'a package that no longer reads says why');
const passport=card.passportHtml({id:'fast-engine',registered:false,package:'link',license:'MIT',
 added:{from:'link',by:'owner',at:1700000000,link:{url:URL,tag:'v2',commit:COMMIT},agreed:[{spdx:'MIT',version:'v2',by:'owner',at:1700000000}]}});
assert.ok(passport.includes(`>${esc(en.enginesPassLicense)}<`)&&passport.includes('>MIT</dd>'),'the licence: the word of the row, and what was said beside it');
assert.ok(passport.includes(`>${esc(en.enginesPassAdded)}<`)&&passport.includes('>owner, '),'who added it, and when — said once, not in the row\'s word and again in its value');
assert.ok(passport.includes(`<a href="${URL}"`)&&passport.includes('tag v2')&&passport.includes('commit 0123456789ab'),'the repository it was read from, the tag and the commit');
assert.ok(!passport.includes("target="),'negative: the link stays in this tab — the owner\'s word of 2026-10-17 holds over a mockup\'s drawing');
assert.ok(passport.includes('>Consent to MIT<')&&passport.includes('>v2: owner, '),'the licence agreed to, of which version, by whom');
assert.ok(passport.includes(`>${esc(en.enginesSourceLink)}<`),'and how it came to the caravan');
const added={from:'link',by:'owner',at:1700000000,link:{url:URL,tag:'v2',commit:COMMIT},agreed:[{spdx:'MIT',version:'v2',by:'owner',at:1700000000}]};
assert.ok(!passport.includes('engines-card-remove'),'negative: the passport says where the engine came from and offers nothing');
const danger=card.dangerHtml({id:'fast-engine',registered:false,package:'link',added});
assert.ok(danger.includes('data-t="engines-card-danger"')&&danger.includes('data-engines-act="remove" data-engines-act-id="fast-engine"'),
  'the way out of the caravan stands in a zone of its own');
role='viewer';assert.ok(!card.dangerHtml({id:'fast-engine',registered:false,package:'link',license:'MIT',added:{from:'link',agreed:[]}}).includes('engines-card-remove'),
  'negative: a viewer takes nothing out');role='admin';
assert.ok(card.passportHtml({id:'old',registered:true,license:'MIT',added:{from:'before',agreed:[]}}).includes(esc(en.enginesNoConsent)),
  'an engine of before: no licence agreed to yet, said so');
assert.ok(card.passportHtml({id:'old',registered:true,license:'MIT',added:{from:'before',agreed:[]}}).includes(esc(en.enginesAddedBefore))
  &&!card.passportHtml({id:'old',registered:true,license:'MIT',added:{from:'before',agreed:[]}}).includes(`>${esc(en.enginesPassSource)}<`),
  'and it stood here before: said once, not in the row of who added it and again in a row of its source');
assert.equal(card.passportHtml({id:'vllm',registered:true,added:false}),'','negative: an engine not added says none of it');
assert.equal(card.dangerHtml({id:'vllm',registered:true,added:false}),'','negative: nor is there a way out of a caravan it never came into');
// The versions of the package (issue #298): a row for every machine the controller asked, not one per machine that thought of answering.
const versions=card.versionsHtml({id:'fast-engine',package:'link'});
assert.deepEqual([...versions.matchAll(/data-t="engines-version-row" data-t-id="(\w+)" data-t-state="(\w+)"/g)].map((m)=>`${m[1]}:${m[2]}`),
  ['hotel:installed','sierra:failed','proton:silent','charlie:silent','foxtrot:silent'],
  'a row for each of the five machines asked: the versions the two report, and the three whose scouts say nothing of their installs');
assert.ok(versions.includes('<code>v2</code>')&&versions.includes('installed'),'Hotel\'s version, in mono, with how its install stands');
assert.ok(versions.includes(esc(en.enginesVerSilent))&&!versions.includes(esc(en.enginesVerAbsent)),
  'three scouts say nothing of their installs: that is said, and is not drawn as «no package»');
assert.deepEqual([...card.versionsHtml({id:'whisper',package:'catalog'}).matchAll(/data-t-id="(\w+)" data-t-state="(\w+)"/g)].map((m)=>`${m[1]}:${m[2]}`),
  ['hotel:absent','sierra:absent','proton:silent','charlie:silent','foxtrot:silent'],
  'a machine that lists its packages and does not list this one says «no package»; one that lists nothing stays where it was');
console.log('engine add: the five steps, the groups, the words, the installs, the band and the column OK');
'''
        probe = ROOT / "scripts/.probe_engine_add.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"}, capture_output=True, text=True, timeout=60)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(EngineAddPins().run())
