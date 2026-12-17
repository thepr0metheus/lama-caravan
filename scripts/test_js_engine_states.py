#!/usr/bin/env python3
"""The states of an engine on /engines (issue #227, the second round of mockups, the owner's choice of 2026-11-30), on the real modules:
one rule of where an engine stands over the fleet (engine-state.js EngineState) — a version installing, a failed trial, a version past the
pin no machine holds, a frozen package, a machine aside — read by the list's note (engine-list.js) and the card's band (engine-card.js)
alike; the headline of a failed trial in the page's words and its box under the version's row (engine-trial-view.js); the live log of an
install under its row, variant А (engine-install-log.js InstallLog and InstallSteps: the package's steps counted by the lines its scout
says, a memory scope around a command included); the version past the pin at the machine that lacks it, the frozen package's reason at the
top of the tab, the way back named with its version; the list's figure for packages, its licence and its copy on the NAS
(engine-copy-view.js EngineCopyView.kept). The page's wiring is read off its source.

Each rule with its negative: no state while the machines are not read, nor for an engine not added; an install whose job the machine does
not report has no time; a trial refused or passed has no stage; a package whose lines do not read has no step; a fetch line of the plan is
no step's words; a version held anywhere is no news; «Update…» in the band only where one machine holds the engine.

Run: python3 scripts/test_js_engine_states.py
"""
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const en=(await import('../static/js/i18n/en.js')).default;
const {translate,Dating}=await import('../static/js/i18n-data.js');
globalThis.__stubValues={'i18n.lang':'en'};
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>translate('en',key,vars),
 'i18n.errorWords':(error)=>error?.message||String(error),
 'dialogs.appConfirm':async()=>true,
};
const {EngineInstalled}=await import('../static/js/engine-installed.js');
const {EngineState}=await import('../static/js/engine-state.js');
const {EngineTrialView}=await import('../static/js/engine-trial-view.js');
const {InstallLog,InstallSteps}=await import('../static/js/engine-install-log.js');
const {EngineCard}=await import('../static/js/engine-card.js');
const {EngineList}=await import('../static/js/engine-list.js');
const {EngineCopies}=await import('../static/js/engine-copies.js');
const {EngineCopyView}=await import('../static/js/engine-copy-view.js');
const esc=(s)=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
const say=(key,vars={})=>translate('en',key,vars);
const pass=[];
const pin=(cond,why)=>{assert.ok(cond,why);pass.push(why);};

// ── The fleet, as GET /api/engines/installed says it.
const mark=(engine,version,state)=>({engine,version,state,path:`/home/u/engines/${engine}/${version}`,error:''});
const FAILED={verdict:{state:'failed',why:'the engine ended before it answered its health: signal SIGFPE',model:'Inkling-2-Mini-Q4_K_M.gguf',
  on:{cpu:true},figures:{healthSeconds:null,askSeconds:null,ramMiB:null},caches:[],endedAt:1764500000,
  log:['trying ik@t0002 on Inkling-2-Mini-Q4_K_M.gguf (llm): its health, then one request','# the engine ended: signal SIGFPE']}};
const PASSED={verdict:{state:'passed',why:'',model:'m.gguf',on:{card:1,name:'NVIDIA GeForce RTX 3090'},figures:{healthSeconds:3.1,askSeconds:0.8,ramMiB:388},caches:[],endedAt:1764400000}};
const JOB={running:true,done:false,rc:null,startedAt:1764500000,tag:'transcribe@v0.5.2',lastLine:'[ 39%] Building'};
const MACHINES=[
 {hostId:'sierra',name:'Sierra',online:true,scoutVersion:'2.66.0',installs:true,looks:true,cells:true,tries:true,
  installed:[mark('transcribe','b6a6aca','installed'),mark('transcribe','v0.5.2','installing'),mark('ik','t0002','installed'),
             mark('strata-ds','v0.2.13.1','installed'),mark('prism','b10743','installed'),mark('prism','b12232','installed'),mark('basalt','0.5.5','installed')],
  uses:{transcribe:{state:'pin',version:'b6a6aca',chosen:null},prism:{state:'chosen',version:'b12232',chosen:'b12232'},basalt:{state:'pin',version:'0.5.5',chosen:null}},
  trials:{transcribe:{b6a6aca:PASSED},ik:{t0002:FAILED}},job:JOB},
 {hostId:'proton',name:'Proton',online:true,scoutVersion:'2.66.0',installs:true,looks:true,cells:true,tries:true,
  installed:[mark('prism','b10743','installed')],uses:{prism:{state:'pin',version:'b10743',chosen:null}},trials:{}},
 {hostId:'mute',name:'Mute',online:false,scoutVersion:'',installs:false,looks:false,cells:true,installed:null}];
const installed=new EngineInstalled({get:async()=>({ok:true,machines:MACHINES,needs:{installs:'2.56.0',looks:'2.58.0',trials:'2.65.0'}})});
await installed.load();
const added={from:'catalog',by:'owner',at:1700000000,agreed:[]};
const ROWS={
 transcribe:{id:'transcribe',registered:true,license:'MIT',version:'b6a6aca',added,
   versions:{from:'newer',newer:[{version:'v0.5.2',released:'2026-11-29',notes:'v0.2.0 to v0.5.1 came between',installs:true}]}},
 ik:{id:'ik',registered:true,license:'MIT',version:'t0002',added,versions:{from:'tags',url:'https://github.com/ikawrakow/ik_llama.cpp'}},
 'strata-ds':{id:'strata-ds',registered:true,license:'MIT',version:'v0.2.13.1',added,versions:{from:'frozen',why:'Strata runs DeepSeek up to 0.2.13.1'}},
 prism:{id:'prism',registered:true,license:'MIT',version:'b10743',added,versions:{from:'newer',newer:[{version:'b12232',released:'2026-11-26',notes:'the fork at build 12232',installs:true}]}},
 basalt:{id:'basalt',registered:true,license:'MIT',version:'0.5.5',added,versions:{from:'newer',newer:[
   {version:'0.6.0',released:'2026-11-28',notes:'Gemma 4 joins',installs:true},{version:'0.7.0',released:'2026-12-01',notes:'',installs:false}]}},
};
const state=(id,fleet=installed.fleet(id))=>EngineState.read(ROWS[id],fleet,'read');

// ── EngineState: one rule, the most pressing first.
{
  const s=state('transcribe');
  assert.deepEqual(s.installing,[{hostId:'sierra',machine:'Sierra',version:'v0.5.2',startedAt:1764500000}]);
  pin(s.main().kind==='installing','a version installing on a machine, with the start its install job says');
  const noJob=state('transcribe',installed.fleet('transcribe').map((one)=>({...one,job:null})));
  pin(noJob.installing[0].startedAt===null,'negative: an install whose job the machine does not report has no time, not a guessed one');
  const other=state('transcribe',installed.fleet('transcribe').map((one)=>({...one,job:one.job&&{...one.job,tag:'transcribe@v9'}})));
  pin(other.installing[0].startedAt===null,'negative: the job of another version is not this install\'s');
  pin(s.newer.length===0,'negative: a version past the pin that a machine holds — installing too — is no news');
  pin(state('ik').main().kind==='failed'&&state('ik').failed[0].version==='t0002'&&state('ik').failed[0].record===FAILED,'a version whose last trial failed, with its record');
  pin(state('transcribe').failed.length===0,'negative: a trial that passed is no failure');
  const basalt=state('basalt');
  pin(basalt.main().kind==='newer'&&basalt.newer.map((v)=>`${v.version}:${v.installs}`).join()==='0.6.0:true,0.7.0:false','the versions past the pin no machine holds, installable or not');
  pin(state('basalt',[]).newer.length===0,'negative: an engine no machine holds has no news of versions: its first install is the band\'s');
  pin(state('strata-ds').main().kind==='frozen'&&state('strata-ds').frozen==='Strata runs DeepSeek up to 0.2.13.1','a frozen package, with its words');
  const prism=state('prism');
  pin(prism.newer.length===0&&prism.main().kind==='aside'&&prism.main().machine==='Sierra'&&prism.main().newer===true,
    'a machine on a chosen version that is not the pin, said as past the package where the package names it');
  pin(prism.aside.length===1,'negative: a machine on the package\'s version is not aside');
  const onPin=state('prism',installed.fleet('prism').map((one)=>({...one,use:{state:'chosen',version:'b10743',chosen:'b10743'}})));
  pin(onPin.aside.length===0,'negative: the package\'s own version chosen for a machine is not aside');
  pin(EngineState.read(ROWS.prism,installed.fleet('prism'),'asking')===null&&EngineState.read({...ROWS.prism,added:false},installed.fleet('prism'),'read')===null,
    'negative: no state while the machines are not read, nor for an engine not added');
  pin(EngineState.of({id:'x',version:'1',added},[]).main()===null,'nothing pressing: no state to say');
}

// ── A failed trial: where it stopped, in the page's words.
{
  const rec=(verdict)=>({verdict:{state:'failed',...verdict}});
  pin(EngineTrialView.stage(rec({figures:{healthSeconds:null}}))==='health','no seconds to health: the engine never got ready');
  pin(EngineTrialView.stage(rec({figures:{healthSeconds:2.5,askSeconds:null}}))==='ask','ready, no seconds of the request: no answer');
  pin(EngineTrialView.stage(rec({figures:{healthSeconds:2.5,askSeconds:0.4}}))==='answer','it answered, and the answer was refused');
  pin(EngineTrialView.stage(rec({figures:{healthSeconds:2.5,askSeconds:0.4},caches:[{folder:'~/.cache/huggingface',download:true}]}))==='download',
    'a model the engine downloaded by itself, whatever it answered');
  pin(EngineTrialView.stage(PASSED)===null&&EngineTrialView.stage({verdict:{state:'refused',why:'no room'}})===null&&EngineTrialView.stage(null)===null,
    'negative: a trial that passed, one refused before it ran, or none, stopped nowhere');
  const one=installed.fleet('ik')[0];
  const box=EngineTrialView.boxHtml(one,'ik','t0002',FAILED,'<button>acts</button>');
  pin(box.includes('data-t="engines-trial-stage" data-t-state="health"')&&box.includes(esc(en.enginesTrialStageHealth)),'the headline in the page\'s words');
  pin(box.includes(`data-t="engines-trial-why">${esc(FAILED.verdict.why)}</code>`),'the scout\'s own words beside it');
  pin(box.includes('Inkling-2-Mini-Q4_K_M.gguf')&&box.includes(esc(en.enginesTrialCpu))&&box.includes(esc(en.enginesTrialCachesNone)),'the model, where it ran, the caches that did not grow');
  pin(box.includes(esc(say('enginesTrialGate',{version:'t0002'}))),'what it means for assemblies, with the version');
  pin(box.includes('data-t="engines-trial-lines"')&&box.includes('# the engine ended: signal SIGFPE')&&box.includes(esc(say('enginesTrialLines',{n:2}))),'the engine\'s last lines, counted');
  pin(box.includes(`${esc(Dating.of('en').dateTime(1764500000))}`)&&box.includes('<button>acts</button>'),'its day, and the acts handed to it');
  const old={verdict:{...FAILED.verdict,caches:undefined,log:undefined,model:'',on:null}};
  const bare=EngineTrialView.boxHtml(one,'ik','t0002',old);
  pin(!bare.includes(esc(en.enginesTrialCachesLabel))&&!bare.includes('engines-trial-lines')&&!bare.includes(esc(en.enginesTrialModel))&&!bare.includes(esc(en.enginesTrialWhere)),
    'negative: what an old record does not hold takes no row — no «did not grow» for caches it never weighed');
  pin(EngineTrialView.where({card:0,name:'RTX 5090'})===say('enginesTrialWhereCard',{card:0,name:'RTX 5090'})&&EngineTrialView.where(null)===''&&EngineTrialView.where({cpu:true})==='',
    'where: the card with its model; on the processor the figures say it, once');
  pin((box.match(new RegExp(esc(en.enginesTrialCpu),'g'))||[]).length===1&&!box.includes(esc(en.enginesTrialWhere)),'negative: «on the processor» said once, not as a row of its own too');
  const cell=EngineTrialView.cellHtml(one,'ik','t0002',null,null,{brief:true});
  pin(cell.includes(esc(en.enginesTrialFailed))&&!cell.includes('engines-version-trial-why'),'the row\'s cell keeps the badge and the day; the why stands in the box');
}

// ── The steps of a package's install, by the lines its scout says.
const COMMANDS=['# fetch https://x/a.tar.gz; it is unpacked only when its SHA-256 is abc and no member leaves the folder','$ tar -xf {home}/.caravan-download -C {home} --no-same-owner',
  '# fetch https://x/w.bin as {home}/w.bin; it is kept only when its SHA-256 is def',
  '$ sh -c cmake -S . -B build','# libtranscribe compiled: a few minutes with CUDA','$ sh -c cmake --build build --parallel 4','$ sh -c test -f build/lib.so'];
{
  const steps=new InstallSteps(COMMANDS);
  pin(steps.count===4,'the source and each command: four steps');
  pin(steps.reached(['installing transcribe@v0.5.2'])===1,'before any command: the source');
  pin(steps.reached(['$ sh -c cmake -S . -B build','# libtranscribe compiled: a few minutes with CUDA',
    '$ systemd-run --user --scope -p MemoryMax=8G sh -c cmake --build build --parallel 4','[ 39%] Building'])===3,
    'a command run inside a memory scope is still its step: the line ends with it');
  pin(steps.said(3,['# libtranscribe compiled: a few minutes with CUDA'])==='libtranscribe compiled: a few minutes with CUDA','a step\'s words, once the log says them');
  pin(steps.said(3,[])==='','negative: words the log has not said yet are not drawn');
  pin(steps.said(2,['# fetch https://x/w.bin as {home}/w.bin; it is kept only when its SHA-256 is def'])==='','negative: the plan\'s fetch line before a command of no words is no step\'s words');
  pin(steps.reached(['$ git fetch x'])===1&&steps.reached(['$ sh -c cmake -S . -B build --other'])===1,'negative: another command is no step');
  pin(new InstallSteps(['$ python3 -m venv venv','$ {home}/venv/bin/pip install x']).count===0&&new InstallSteps(null).count===0,'negative: a package of no command has no steps to count');
}

// ── The live log under the version's row (variant А).
const clock={timers:[],setInterval(fn){this.timers.push(fn);return this.timers.length;},clearInterval(id){this.timers[id-1]=null;}};
const asked=[];let status={running:true,done:false,startedAt:1764500000,tag:'transcribe@v0.5.2',next:1284,
  lines:['installing transcribe@v0.5.2 into /home/u/engines/transcribe/v0.5.2','# libtranscribe compiled: a few minutes with CUDA',
         '$ systemd-run --user --scope sh -c cmake --build build --parallel 4','[ 39%] Building CUDA object mmq.cu.o']};
let fail=null;
const call=async(path)=>{asked.push(path);if(fail) throw new Error(fail);
  if(path.startsWith('/api/engines/package')) return {ok:true,check:{commands:COMMANDS}};
  if(path.startsWith('/api/engines/install-status')) return status;return {ok:true};};
const painted=[];let ended=0;
const NOW=(1764500000+370)*1000;
const log=new InstallLog({call,clock,now:()=>NOW,paint:(host)=>painted.push(host),changed:async()=>{ended++;}});
const tick=()=>new Promise((r)=>setImmediate(r));
{
  pin(log.follow('transcribe',installed.fleet('transcribe'))===true&&log.followers.size===1&&log.followers.has('sierra'),'the install running on the card\'s engine is followed');
  await tick();await tick();
  pin(asked.includes('/api/engines/install-status?hostId=sierra&since=0')&&asked.includes('/api/engines/package?engine=transcribe'),'its log from its first line, and its package\'s lines, once');
  pin(log.follow('transcribe',installed.fleet('transcribe'))===false,'a second drawing begins no second follower');
  const html=log.html('sierra');
  pin(html.includes(esc(say('enginesInstallLogTitle',{version:'v0.5.2'})))&&html.includes('Sierra')&&html.includes(esc(say('enginesInstallSince',{time:Dating.of('en').time(1764500000)}))),
    'its head: the version, the machine, since when');
  pin(html.includes(esc(say('enginesInstallElapsed',{min:6,sec:10}))),'and how long it goes, by the moment handed in');
  pin(html.includes('data-t="engines-install-step" data-t-state="3"')&&html.includes(esc(say('enginesInstallStep',{at:3,of:4})))&&html.includes('libtranscribe compiled'),
    'the step it is at, of the package\'s steps, in the package\'s words');
  pin(html.includes('[ 39%] Building CUDA object mmq.cu.o')&&html.includes(esc(say('enginesInstallLogShown',{n:4,m:1284}))),'its lines, and how many of how many');
  pin(html.includes(esc(say('enginesInstallLogNext',{version:'v0.5.2',column:en.enginesVerTrial}))),'what comes after: the trial its scout runs by itself');
  log.toggle('sierra','fold');
  const folded=log.html('sierra');
  pin(folded.includes('[ 39%] Building CUDA object mmq.cu.o')&&!folded.includes('installing transcribe@v0.5.2 into')&&folded.includes('aria-expanded="false"'),'folded: the last line alone');
  log.toggle('sierra','fold');
  pin(log.toggle('ghost','fold')===false&&log.toggle('sierra','other')===false,'negative: a machine followed by nobody, or an act of no name, moves nothing');
  const card=installed.fleet('transcribe')[0];
  pin(log.rowHtml('transcribe',card,'v0.5.2',5).includes('data-engines-install-log="sierra"')&&log.rowHtml('transcribe',card,'b6a6aca',5)===''&&log.rowHtml('ik',card,'v0.5.2',5)==='',
    'the row of the log stands under the very version installing, and nowhere else');
  fail='HTTP 502';await clock.timers[0]();
  pin(log.html('sierra').includes(esc(say('enginesInstallLogUnanswered',{error:'HTTP 502'}))),'a machine that does not answer is said so, in its words');
  fail=null;status={...status,running:false,done:true,rc:0,lines:['installed transcribe@v0.5.2'],next:1285};await clock.timers[0]();
  pin(ended===1&&clock.timers.every((t)=>t===null),'its end reads the machines again, and the beat stops');
  pin(log.follow('ik',installed.fleet('ik'))===false&&log.followers.size===0,'another engine on the card: the follower is let go');
  const quiet=new InstallLog({call:async()=>{throw new Error('409');},clock,now:()=>NOW});
  quiet.follow('transcribe',installed.fleet('transcribe'));await tick();await tick();
  pin(!quiet.html('sierra').includes('engines-install-step'),'negative: a package whose lines do not read gives no step');
  quiet.follow('',[]);
  pin(new InstallLog({call,clock}).follow('transcribe',installed.fleet('transcribe').map((one)=>({...one,job:null})))===false,
    'negative: a version said installing with no job running on it is not followed');
}

// ── The card: its band by the state, the rows under a version, the foot of a machine.
let current=ROWS.transcribe,role='admin';
const catalog={admin:()=>role==='admin',current:()=>current,count:()=>0,editor:()=>'',adding:false};
const comments={count:()=>null,feedHtml:()=>'',pinnedHtml:()=>''};
const live=new InstallLog({call,clock,now:()=>NOW});
const card=new EngineCard({catalog,comments,fleet:(id)=>installed.fleet(id),fleetState:()=>'read',installs:(id)=>installed.installs(id),
  versionActs:{busy:()=>false,refusal:()=>'',trialOn:()=>null},installLog:live,now:()=>NOW});
const band=(id)=>{current=ROWS[id];return card.bandHtml(ROWS[id]);};
{
  status={running:true,done:false,startedAt:1764500000,tag:'transcribe@v0.5.2',next:4,lines:['[ 39%] Building']};
  let b=band('transcribe');
  pin(b.includes('data-t-state="installing"')&&b.includes('ui-band--busy')&&b.includes(esc(say('enginesBandInstalling',{version:'v0.5.2',machine:'Sierra'})))
    &&b.includes(esc(say('enginesBandInstallingFor',{min:6}))),'installing: the band says which version, where, and how long');
  pin(b.includes(esc(say('enginesBandInstallingKeeps',{version:'b6a6aca'})))&&!b.includes('<button'),'what its assemblies run on meanwhile, and no button: waiting is no act');
  b=band('ik');
  pin(b.includes('data-t-state="trial-failed"')&&b.includes('ui-band--bad')&&b.includes(esc(say('enginesBandTrialFailed',{version:'t0002',machine:'Sierra'})))
    &&b.includes(esc(en.enginesTrialStageHealth))&&b.includes('data-t="engines-card-trial" data-t-id="sierra:t0002"')&&b.includes(esc(en.enginesTrialAgain)),
    'a failed trial: the band says it, where it stopped, and «Run the trial again» on that version');
  b=band('basalt');
  pin(b.includes('data-t-state="stands"')&&b.includes('data-t="engines-card-band-note" data-t-state="newer"')&&b.includes('0.6.0')
    &&b.includes('data-t="engines-card-act" data-t-id="update"')&&b.includes('data-engines-version-host="sierra"'),
    'a version past the pin: the band of where it stands, its line, and «Update…» on the one machine that holds it');
  pin(/data-t="engines-card-act" data-t-id="install"/.test(b)&&!/ui-btn--main"[^>]*data-engines-act="install"/.test(b),'«Install on a machine…» stays, no longer the main button');
  const two=new EngineCard({catalog,comments,fleet:()=>[...installed.fleet('basalt'),{...installed.fleet('basalt')[0],hostId:'echo',machine:'Echo'}],fleetState:()=>'read',
    installs:()=>({n:2,m:3}),versionActs:{busy:()=>false,refusal:()=>'',trialOn:()=>null},now:()=>NOW});
  pin(!two.bandHtml(ROWS.basalt).includes('data-t-id="update"')&&two.bandHtml(ROWS.basalt).includes('data-t-state="newer"'),
    'negative: where two machines hold it, the band says the version and picks no machine for the person');
  b=band('strata-ds');
  pin(b.includes('data-t-state="frozen"')&&b.includes(esc(say('enginesBandFrozen',{version:'v0.2.13.1'}))),'frozen: its line under the band');
  b=band('prism');
  pin(b.includes('data-t-state="aside"')&&b.includes(esc(say('enginesBandAsideNewer',{machine:'Sierra',version:'b12232',pin:'b10743'}))),'a machine aside, past the package');
  role='viewer';pin(!band('ik').includes('<button')&&!band('basalt').includes('<button'),'a viewer sees the states with no button');role='admin';
  const blind=new EngineCard({catalog,comments,fleet:(id)=>installed.fleet(id),fleetState:()=>'asking',installs:()=>null,
    versionActs:{busy:()=>false,refusal:()=>'',trialOn:()=>null},now:()=>NOW});
  pin(!blind.bandHtml(ROWS.ik).includes('trial-failed')&&!blind.bandHtml(ROWS.basalt).includes('engines-card-band-note'),'negative: no state while the machines are not read');
}
{
  current=ROWS.transcribe;
  live.follow('transcribe',installed.fleet('transcribe'));await tick();await tick();
  let v=card.versionsHtml(ROWS.transcribe);
  pin(v.includes(esc(`${en.enginesInstallInstalling} · ${say('enginesInstallSince',{time:Dating.of('en').time(1764500000)})}`)),'the row of an install says since when');
  pin(v.includes('data-t="engines-install-log-row" data-t-id="sierra"')&&v.indexOf('data-t="engines-install-log-row"')>v.indexOf('<code>v0.5.2</code>'),'its live log right under its row');
  live.follow('',[]);
  current=ROWS.ik;v=card.versionsHtml(ROWS.ik);
  pin(v.includes('data-t="engines-version-trial-row" data-t-id="sierra:t0002"')&&v.includes('data-t="engines-trial-box"'),'a failed trial: its box under the row');
  const row=v.slice(v.indexOf('data-t="engines-version-row" data-t-id="sierra"'),v.indexOf('data-t="engines-version-trial-row"'));
  pin(!row.includes('engines-version-trial-run')&&!row.includes('engines-version-delete'),'its trial and its removal are the box\'s, not twice in the row');
  const inBox=v.slice(v.indexOf('data-t="engines-trial-box"'));
  pin(/ui-btn--main"[^>]*data-engines-version-act="trial"/.test(inBox)&&inBox.includes('data-engines-version-act="delete"'),'the box carries «Run the trial again», the main one, and «Delete version»');
  current=ROWS.basalt;v=card.versionsHtml(ROWS.basalt);
  pin(v.includes('data-t="engines-version-newer" data-t-id="0.6.0" data-t-state="installs"')&&v.includes('Gemma 4 joins')&&v.includes(esc(EngineCard.day('2026-11-28'))),
    'a version past the pin at the machine that lacks it: its day and the package\'s words');
  pin(/data-t-id="0\.6\.0"[\s\S]*?ui-btn--main"[^>]*data-engines-version-act="update"/.test(v),'with «Update…» in its line');
  pin(v.includes('data-t="engines-version-newer" data-t-id="0.7.0" data-t-state="unpinned"')&&v.includes(esc(en.enginesVerNewerUnpinned)),
    'a version whose archive is not pinned yet says so, with no button');
  pin((v.match(/data-engines-version-act="update"/g)||[]).length===1,'negative: one «Update…» at the machine, not a second plain one beside the line');
  pin(!v.includes('data-t="engines-card-offer"'),'negative: the line under the table no longer repeats them');
  current=ROWS.prism;v=card.versionsHtml(ROWS.prism);
  const proton=v.split('<tbody').find((part)=>part.includes('data-t-id="proton"'))||'';
  const sierra=v.split('<tbody').find((part)=>part.includes('data-t-id="sierra"'))||'';
  pin(proton.includes('data-t="engines-version-newer" data-t-id="b12232"')&&!sierra.includes('engines-version-newer'),'only the machine that lacks it is told of it');
  pin(!sierra.includes('engines-version-follow')&&!sierra.includes('data-engines-version-act="follow"'),
    'negative: no «Roll back to the package\'s version» at the machine — the engine ID chooses the version (#649)');
  current=ROWS['strata-ds'];
  const tab=card.machinesHtml(ROWS['strata-ds']);
  pin(tab.includes('data-t="engines-frozen"')&&tab.includes('data-t="engines-frozen-why">Strata runs DeepSeek up to 0.2.13.1</span>')
    &&tab.indexOf('data-t="engines-frozen"')<tab.indexOf('data-t="engines-card-versions"'),'a frozen package: its reason at the top of the tab, before the table');
  pin(tab.includes('data-t="engines-version-frozen" data-t-id="sierra"')&&!tab.includes('data-engines-version-act="update"'),'«no update» where «Update…» stands for others, and no button');
  current=ROWS.ik;
  pin(!card.machinesHtml(ROWS.ik).includes('data-t="engines-frozen"'),'negative: a package that is not frozen has no such block');
}

// ── The list: the figure for a package, its facts, the state under the figure.
{
  const copies=new EngineCopies({call:async()=>({store:{usable:true},copies:[{engine:'basalt',version:'0.5.5',state:'whole',checked:{ok:true}},
    {engine:'ik',version:'t0002',state:'whole',checked:{ok:false}}],savable:{basalt:{version:'0.5.5',savable:true},ik:{version:'t0002',savable:true},prism:{version:'b10743',savable:true}}})});
  await copies.load();
  const view=new EngineCopyView({copies});
  pin(view.kept(ROWS.basalt)===true&&view.kept(ROWS.ik)===false&&view.kept(ROWS.prism)===false,'a copy kept whole; a broken one is none; none is none');
  pin(view.kept(ROWS.transcribe)===null&&new EngineCopyView({copies:new EngineCopies({call:async()=>{throw new Error('x');}})}).kept(ROWS.basalt)===null,
    'negative: an engine whose copy the controller does not speak of, or copies not read: nothing said');
  const rows=[...Object.values(ROWS),{id:'idle',registered:true,license:'MIT',version:'v1',added,versions:{from:'tags',url:'u'}}];
  const listCatalog={rows:()=>rows,admin:()=>true,current:()=>null,rowHtml:(row,opts)=>JSON.stringify({id:row.id,...opts})+'\n',messageHtml:()=>'',addHtml:()=>''};
  let read='read';
  const list=new EngineList({catalog:listCatalog,runners:()=>[],anywhere:()=>true,installs:(id)=>installed.installs(id),fleet:(id)=>installed.fleet(id),
    fleetState:()=>read,kept:(row)=>view.kept(row)});
  const drawn=()=>Object.fromEntries([...list.rowsHtml().matchAll(/\{"id":[^\n]*\}(?=\n)/g)].map((m)=>JSON.parse(m[0])).map((o)=>[o.id,o]));
  let d=drawn();
  pin(d.prism.dots+d.prism.value==='⟦missing⟧⟦active⟧⟦active⟧ 2/3'&&d.prism.valueTitle.startsWith(say('enginesOnMachines',{n:2,m:3}))&&d.prism.valueTitle.includes('Sierra · Proton')
    &&d.prism.valueTitle.includes('Mute'),'a package\'s figure by the versions the machines hold — a mark per machine by its name (#499) —, in words and the machines named under the pointer');
  pin(!d.idle.value&&!d.idle.note,'negative: a package no machine holds draws no «0 of 3» and no word: its group says it');
  pin(d.transcribe.note===en.enginesNoteInstalling&&d.transcribe.noteTone==='busy','installing: its word, busy');
  pin(d.ik.note===en.enginesNoteTrialFailed&&d.ik.noteTone==='bad','a failed trial: its word, bad');
  pin(d.basalt.note===en.enginesNoteNewer&&d.basalt.noteTone==='act','a version past the pin: its word, in the act tone');
  pin(d['strata-ds'].note===en.enginesNoteFrozen&&d['strata-ds'].noteTone==='','frozen: its word, still');
  pin(d.prism.note===en.enginesNoteAsideNewer,'a machine aside, past the package');
  pin(d.basalt.facts.includes('MIT')&&d.basalt.facts.includes(en.enginesFactCopy)&&!d.ik.facts.includes(en.enginesFactCopy),'its licence, and a copy kept on the NAS');
  const before=list.rowsKey();read='asking';d=drawn();
  pin(!d.ik.note&&before!==list.rowsKey(),'negative: no word while the machines are not read, and the rows are drawn again when it comes');
}

// ── The page's wiring, read off its source.
{
  const page=(await import('node:fs')).readFileSync(new URL('../static/js/engines-page.js',import.meta.url),'utf8');
  pin(/new InstallLog\(\{ call: get, paint: \(hostId\) => this\.paintInstallLog\(hostId\), changed: \(\) => this\.reloadInstalled\(\) \}\)/.test(page),
    'one follower of the card\'s installs: a beat draws its log, an end reads the machines again');
  pin(page.includes('installLog: this.installLog')&&page.includes('this.followInstalls();')&&page.includes('this.refreshBand();'),
    'the card draws the logs, every drawing follows the installs, and a beat moves the band');
  pin(page.includes('[data-engines-install-log-act="fold"]')&&page.includes('enginesInstallLogAct === "end"'),'the log\'s fold and its «follow the end» answered');
  pin(page.includes('kept: (row) => this.copyView.kept(row)')&&page.includes('fleetState: () => this.installed.state'),'the list reads the machines\' installs and the copies');
}
console.log(pass.map((why)=>`  ok  ${why}`).join('\n'));
console.log(`js engine states OK: ${pass.length} pins — the one rule of states, the trial's box, the install's log, the band, the table, the list`);
'''


class EngineStatesPins:
    def run(self):
        probe = ROOT / "scripts/.probe_engine_states.tmp.mjs"
        probe.write_text(PROBE)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"},
                                    capture_output=True, text=True, timeout=120)
            print(result.stdout or result.stderr)
            if result.returncode and result.stdout:
                print(result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == "__main__":
    raise SystemExit(EngineStatesPins().run())
