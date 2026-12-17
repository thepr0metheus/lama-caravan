#!/usr/bin/env python3
"""The versions of an engine on the machines (issue #306, part 2), on the real modules: what every machine says of an engine's versions
and what its assemblies start on (engine-installed.js EngineInstalled.fleet); the card's table of them (engine-card.js EngineCard) — a row
per version a machine holds, the version in use marked as the controller says it (the one chosen for the machine, else the package's),
the IDs that take each version («Taken by: …», #649) and an admin's «Delete version» on a row — off, with why, where an ID takes the
version —, «Update…» on a machine and neither «Use» nor «Follow the package's version» anywhere, a chosen version the machine
lost said out loud, what the package offers beside its version said under the table, a frozen package's reason in its words and no
«Update…» for it; the acts on a row and what they send (engine-version-acts.js EngineVersionActs: each asks first, a refusal kept in the
scout's words, the hold let go on every way out); and the update window (engine-update.js EngineUpdate, engine-update-view.js): the tags
of a repository newest first by the machine's own scout or exactly the versions a package names past its pin, the pin and the versions
held marked, the licence of the version chosen read from that tag and the consent asked only where it is missing — its words first where
it differs from the last one —, a licence the caravan cannot name refused with no install, the consent recorded before the install, the
install followed as every install is (engine-install-job.js), then the two ways on (#649: reassign an engine ID, add one) and no «Use»; and, on every step, where the version's trial
stands (#223, its own pins: scripts/test_js_engine_trial.py).

Each rule with its negative. i18n and dialogs are stubbed: the words are English as the table says them, the confirm window writes down
what it is asked and answers as told. The page's wiring is read off its source, as test_js_client_llama_update.py reads the board's.

Run: python3 scripts/test_js_engine_versions.py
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
const en=(await import('../static/js/i18n/en.js')).default;
const {translate}=await import('../static/js/i18n-data.js');
const asked=[];let answer=true;
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>translate('en',key,vars),
 'i18n.errorWords':(error)=>error?.message||String(error),
 'dialogs.appConfirm':async(message,opts)=>{asked.push({message,danger:opts?.danger,label:opts?.confirmLabel});return answer;},
};
const {EngineInstalled}=await import('../static/js/engine-installed.js');
const {EngineCard}=await import('../static/js/engine-card.js');
const {EngineVersionActs}=await import('../static/js/engine-version-acts.js');
const {EngineUpdate}=await import('../static/js/engine-update.js');
const {EngineUpdateView}=await import('../static/js/engine-update-view.js');
const {InstallJob}=await import('../static/js/engine-install-job.js');
const esc=(s)=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
const say=(key,vars={})=>translate('en',key,vars);
const pass=[];
const pin=(cond,why)=>{assert.ok(cond,why);pass.push(why);};

// ── What the machines say, as GET /api/engines/installed answers it (`uses`: EngineUse::json of the controller).
const row=(version,state,error='')=>({engine:'strata',version,state,path:`/home/u/engines/strata/${version}`,error});
const MACHINES=[
 {hostId:'sierra',name:'Sierra',online:true,scoutVersion:'2.60.0',installs:true,looks:true,cells:true,
  installed:[row('v0.2.19','installed'),row('v0.2.21','installed'),row('v0.2.22','failed','cmake: not found')],
  uses:{strata:{state:'chosen',version:'v0.2.21',chosen:'v0.2.21'}}},
 {hostId:'proton',name:'Proton',online:true,scoutVersion:'2.60.0',installs:true,looks:true,cells:true,
  installed:[row('v0.2.19','installed')],uses:{strata:{state:'pin',version:'v0.2.19',chosen:null}}},
 {hostId:'hotel',name:'Hotel',online:true,scoutVersion:'2.60.0',installs:true,looks:true,cells:true,
  installed:[row('v0.2.21','installed')],uses:{strata:{state:'missing',version:null,chosen:'v0.2.18'}}},
 {hostId:'india',name:'India',online:true,scoutVersion:'2.57.0',installs:true,looks:false,cells:true,installed:[],uses:{}},
 {hostId:'mute',name:'Mute',online:false,scoutVersion:'',installs:false,looks:false,cells:true,installed:null}];
const installed=new EngineInstalled({get:async()=>({ok:true,machines:MACHINES,needs:{installs:'2.56.0',looks:'2.58.0'}})});
await installed.load();
{
  const fleet=installed.fleet('strata');
  assert.deepEqual(fleet.map((one)=>`${one.hostId}:${one.said?one.versions.map((v)=>v.version).join(',')||'none':'silent'}:${one.use?.state||'-'}`),
    ['sierra:v0.2.19,v0.2.21,v0.2.22:chosen','proton:v0.2.19:pin','hotel:v0.2.21:missing','india:none:-','mute:silent:-']);
  pin(true,'every machine asked, each with every version it holds and what its assemblies start on, as the controller says it');
  pin(fleet[0].versions[2].error==='cmake: not found','a failed install keeps its words');
  pin(installed.fleet('strata')[3].use===null&&installed.fleet('basalt')[0].use===null,
    'negative: a machine the controller says nothing of for an engine has no `use` — never a made-up «the package\'s version»');
  pin(installed.machine('strata','proton').machine==='Proton'&&installed.machine('strata','ghost')===null,'one machine of the fleet, or none');
}

// ── The card's table.
let role='admin';
const STRATA={id:'strata',registered:true,package:'catalog',license:'MIT',version:'v0.2.19',labelKey:'runnerStrata',
  added:{from:'catalog',by:'owner',at:1700000000,agreed:[{spdx:'MIT',version:'v0.2.19',by:'owner',at:1700000000}]},
  versions:{from:'tags',url:'https://github.com/Niko1221/Strata.git'}};
const catalog={admin:()=>role==='admin',current:()=>STRATA,count:()=>0,editor:()=>'',adding:false};
const comments={count:()=>null,feedHtml:()=>'',pinnedHtml:()=>''};
let busy=false,refusal='';
const card=new EngineCard({catalog,comments,fleet:(id)=>installed.fleet(id),fleetState:()=>'read',
  versionActs:{busy:()=>busy,refusal:()=>refusal}});
const rowsOf=(html,host)=>html.split('<tbody').filter((part)=>part.includes(`data-t="engines-version-machine" data-t-id="${host}"`))[0]||'';
{
  const html=card.versionsHtml(STRATA);
  const ids=[...html.matchAll(/data-t="engines-version-row" data-t-id="(\w+)" data-t-state="(\w+)"/g)].map((m)=>`${m[1]}:${m[2]}`);
  assert.deepEqual(ids,['sierra:installed','sierra:installed','sierra:failed','proton:installed','hotel:installed','india:absent','mute:silent']);
  pin(true,'a row per version a machine holds; a machine that holds none, and one whose scout says nothing, keep one row each');
  pin(html.includes(`<th scope="col">${esc(en.enginesVerActs)}</th>`),'an admin\'s table has a column for its acts');
  const sierra=rowsOf(html,'sierra');
  pin(/<code>v0\.2\.21<\/code> <span class="ui-badge ui-badge--good" data-t="engines-version-in-use" data-t-state="chosen">/.test(sierra)
    &&sierra.includes(esc(en.enginesVerInUseChosen)),'the version chosen for the machine is marked in use, said so');
  pin((sierra.match(/engines-version-in-use/g)||[]).length===1,'negative: one version in use on a machine, no other row marked');
  pin(rowsOf(html,'proton').includes('data-t-state="pin"')&&rowsOf(html,'proton').includes(esc(en.enginesVerInUsePin)),
    'no choice: the package\'s version is in use, said as the package\'s');
  pin(!sierra.includes('engines-version-use')&&!sierra.includes('data-engines-version-act="use"')&&!html.includes(esc(en.enginesVerActs+'x')),
    'negative: no «Use» on any row — the version is the engine ID\'s choice, not the machine\'s (#649)');
  pin(sierra.includes('data-t="engines-version-delete" data-t-id="sierra:v0.2.19"')&&sierra.includes('data-t="engines-version-delete" data-t-id="sierra:v0.2.22"')
    &&!sierra.includes('data-t="engines-version-delete" data-t-id="sierra:v0.2.21"'),'«Delete version» on what is not in use, a failed one too; none on the one in use');
  pin(sierra.includes('data-t="engines-version-error">cmake: not found</span>'),'a failed install says its error');
  pin(sierra.includes('data-engines-version-act="delete" data-engines-version-engine="strata" data-engines-version-host="sierra" data-engines-version-id="v0.2.19"'),
    'a row\'s act names the engine, the machine and the version');
  pin(sierra.includes('data-t="engines-version-update" data-t-id="sierra"'),'a machine of the engine has «Update…»');
  pin(!html.includes('engines-version-follow')&&!html.includes('data-engines-version-act="follow"'),
    'negative: «Follow the package\'s version» is gone from every machine, the one with a chosen version too');
  const hotel=rowsOf(html,'hotel');
  pin(hotel.includes('data-t="engines-version-note" data-t-id="hotel" data-t-state="missing"')&&hotel.includes('v0.2.18')
    &&hotel.includes(esc(say('enginesVerMissing',{version:'v0.2.18'}))),'a chosen version the machine lost is said out loud, with its version');
  pin(!hotel.includes('engines-version-in-use'),'negative: and no row is drawn in use there');
  pin(!rowsOf(html,'india').includes('engines-version-update')&&!rowsOf(html,'mute').includes('engines-version-update'),
    'negative: a machine that holds no version has no «Update…»: its first install is the band\'s');
  pin(html.includes('data-t="engines-card-offer" data-t-state="tags"'),'under the table, what the package offers: the tags of its repository');
  busy=true;
  pin(!/data-t="engines-version-(delete|update)"[^>]*>/.test(card.versionsHtml(STRATA).replace(/data-t="engines-version-(delete|update)"[^>]* disabled>/g,'')),
    'a write on its way holds every act');
  busy=false;refusal='sierra: the cell c22007 runs on strata@v0.2.19: stop it first';
  pin(card.versionsHtml(STRATA).includes('data-t="engines-version-refusal">sierra: the cell c22007 runs on strata@v0.2.19: stop it first</p>'),
    'a refusal stands above the table in the scout\'s words');
  refusal='';
  const lacking=new EngineCard({catalog,comments,fleet:()=>[{...installed.fleet('strata')[1],use:{state:'none',version:null,chosen:null}}],fleetState:()=>'read'});
  const idle=lacking.versionsHtml({...STRATA,version:'v0.2.23'});
  pin(idle.includes(`class="engines-card-hint is-refused" data-t="engines-version-note" data-t-id="proton" data-t-state="none">${esc(say('enginesVerNone',{version:'v0.2.23'}))}</p>`)
    &&!idle.includes('engines-version-in-use'),'the package\'s version the machine lacks, no other chosen: nothing in use, and that a start is refused is said');
  role='viewer';
  const seen=card.versionsHtml(STRATA);
  pin(!seen.includes('data-engines-version-act')&&!seen.includes(esc(en.enginesVerActs))&&seen.includes('engines-version-in-use'),
    'a viewer sees the versions and what is in use, with no act and no column for them');
  role='admin';
}
// What a package offers, said under the table; «Update…» only where something can be installed.
{
  const offer=(versions,version='0.5.5')=>card.offerHtml({id:'x',version,versions});
  const frozen={from:'frozen',why:'Strata runs DeepSeek up to 0.2.13.1'};
  pin(offer(frozen,'v0.2.13.1')==='','a frozen package\'s reason leaves the line under the table: it stands at the top of the tab (#227)');
  const ds={...STRATA,id:'strata-ds',version:'v0.2.13.1',versions:frozen};
  pin(!EngineCard.updates(ds)&&!new EngineCard({catalog:{...catalog,current:()=>ds},comments,fleet:(id)=>installed.fleet('strata'),fleetState:()=>'read'})
    .versionsHtml(ds).includes('engines-version-update'),'negative: a frozen package offers no «Update…»');
  const newer={from:'newer',newer:[{version:'0.6.0',released:'2026-11-28',installs:true},{version:'0.7.0',released:'2026-12-01',installs:false}]};
  pin(offer(newer)==='','the versions a package names past its pin leave the line under the table: they stand at the machines that lack them (#227)');
  pin(offer({from:'newer',newer:[]}).includes('data-t-state="catalog"'),'none named past the pin: the catalog\'s words');
  pin(offer(null)===''&&offer({from:'tags',url:'u'},null)==='','negative: a package that says no source offers nothing, and says nothing');
  const added={added:{agreed:[]}};
  pin(EngineCard.updates({...added,versions:{from:'tags',url:'u'}})&&EngineCard.updates({...added,versions:newer}),'tags, or a version the caravan installs: «Update…»');
  pin(!EngineCard.updates({...added,versions:{from:'newer',newer:[{version:'0.7.0',installs:false}]}})&&!EngineCard.updates({...added,versions:{from:'newer',newer:[]}})
    &&!EngineCard.updates({added:false,versions:{from:'tags',url:'u'}}),'negative: nothing to install, or an engine not added: no «Update…»');
}

// ── Who takes a version (#649): the engine IDs the controller reads, under each version, and the hint that the ID chooses.
{
  const IDS=[{number:'E1',name:'',engine:'strata',version:{kind:'package'},resolvedVersion:'v0.2.19',assemblies:2,commands:3,missingMachines:[]},
             {number:'E2',name:'probe',engine:'strata',version:{kind:'exact',value:'v0.2.22'},resolvedVersion:'v0.2.22',assemblies:0,commands:0,missingMachines:[]},
             {number:'E3',name:'',engine:'basalt',version:{kind:'package'},resolvedVersion:'v0.2.19',assemblies:1,commands:1,missingMachines:[]}];
  const ids={known:true,takers:(engine,version)=>IDS.filter((r)=>r.engine===engine&&r.resolvedVersion===version)};
  const withIds=(given)=>new EngineCard({catalog,comments,fleet:(id)=>installed.fleet(id),fleetState:()=>'read',ids:given});
  const html=withIds(ids).versionsHtml(STRATA), sierra=rowsOf(html,'sierra');
  const line=(key)=>sierra.match(new RegExp(`data-t="engines-version-takes" data-t-id="${key}" data-t-state="(\\w+)">([^]*?)</div>`));
  pin(line('sierra:v0.2.19')[1]==='taken'&&line('sierra:v0.2.19')[2].includes(esc(en.enginesVerTakes))&&line('sierra:v0.2.19')[2].includes('<b class="eid-number">E1</b>'),
    'a version an ID takes says who: «Taken by: E1»');
  pin(line('sierra:v0.2.19')[2].includes(`<span class="engines-version-why" data-t="engines-version-why">${esc(say('enginesVerTakenWhy',{ids:'E1'}))}</span>`),
    'under «Taken by» the page says why the version stays, next to it: the engine ID E1 takes it');
  pin(!line('sierra:v0.2.21')[2].includes('engines-version-why'),'negative: a version no ID takes says nothing of a reason to keep it');
  pin(line('sierra:v0.2.22')===null,'negative: a failed install is not a version anyone takes — no line under it');
  pin(line('sierra:v0.2.21')[1]==='none'&&line('sierra:v0.2.21')[2]===esc(en.enginesVerTakesNone),'a version no ID takes says that nobody does');
  pin(!/<b class="eid-number">E3<\/b>/.test(sierra),'negative: an ID of another engine on the same version is not named');
  pin(/<span class="engines-version-taker"><b class="eid-number">E2<\/b> <span class="eid-name">· probe<\/span><\/span>/.test(withIds({known:true,takers:()=>[IDS[1]]}).versionsHtml(STRATA)),
    'an ID with a name is said with it, «E2 · probe»');
  const off=sierra.match(/<button[^>]*data-t="engines-version-delete" data-t-id="sierra:v0\.2\.19"[^>]*>/)[0];
  pin(off.includes(' disabled')&&off.includes(`title="${esc(en.enginesVerTakenKeep)}"`)&&!off.includes('data-engines-version-act'),
    '«Delete version» of a version an ID takes is off, with why on it, and presses nothing');
  pin(/data-t="engines-version-delete" data-t-id="sierra:v0\.2\.22"[^>]*data-engines-version-act="delete"|data-engines-version-act="delete"[^>]*data-t-id="sierra:v0\.2\.22"/.test(sierra.replace(/\n/g,' ')),
    'a version no ID takes keeps its «Delete version»');
  pin(card.versionsHtml(STRATA).includes('data-t-state="unread"'),'negative: IDs not read → each version says it is not known who takes it, never «nobody»');
  pin(!card.versionsHtml(STRATA).includes('data-t-state="none">')||!card.versionsHtml(STRATA).includes(esc(en.enginesVerTakesNone)),
    'and the version is not drawn free to delete on the strength of a list nobody read');
  pin(html.includes('data-t="engines-version-ids-hint"')&&html.includes('data-engine-ids-act="goto"')&&html.includes(esc(en.enginesVerHint)),
    'under the table: the ID chooses the version, with the way to the block «Engine IDs»');
}

// ── The version in use that is the machine's only one (#481): removed where no assembly of the engine stands on it there.
{
  const UNSLOTH={id:'unsloth',registered:true,package:'link',version:'2025-03',added:{from:'link',agreed:[]}};
  const only={version:'2025-03',state:'installed',error:''};
  const alone={machine:'Proton',hostId:'proton',said:true,online:true,tries:false,trials:{},installers:{},versions:[only],use:{state:'pin',version:'2025-03',chosen:null}};
  let on={read:'read',names:[]};const askedOf=[];
  const drawn=(machine=alone)=>new EngineCard({catalog,comments,fleet:()=>[machine],fleetState:()=>'read',versionActs:{busy:()=>false,refusal:()=>''},
    held:(id,host)=>{askedOf.push(`${id}@${host}`);return on;}}).versionsHtml(UNSLOTH);
  const remove='data-t="engines-version-delete" data-t-id="proton:2025-03"';
  const note=(state,words)=>`<p class="engines-card-hint" data-t="engines-version-note" data-t-id="proton" data-t-state="${state}">${esc(words)}</p>`;
  let html=drawn();
  pin(html.includes(remove)&&!html.includes('engines-version-note')&&askedOf.includes('unsloth@proton'),
    'the only version of a machine, in use, no assembly of the engine there: «Delete version» is offered, with nothing to explain');
  pin(drawn({...alone,use:{state:'chosen',version:'2025-03',chosen:'2025-03'}}).includes(remove),'and the same for the only version chosen for the machine');
  on={read:'read',names:['Qwen3 8B','c22002']};html=drawn();
  pin(!html.includes('engines-version-delete')&&html.includes(note('held',say('enginesVerDeleteHeld',{names:'Qwen3 8B, c22002'}))),
    'assemblies stand on it: no «Delete version», and the reason names them');
  pin(en.enginesVerDeleteHeld.includes('{names}'),'the words carry the names');
  on={read:'asking',names:[]};html=drawn();
  pin(!html.includes('engines-version-delete')&&html.includes(note('asking',en.enginesMachinesReading)),
    'negative: the machines not read yet: «no assembly» is not made up of it, and that they are being read is said');
  on={read:'failed',names:[]};html=drawn();
  pin(!html.includes('engines-version-delete')&&html.includes(note('failed',en.enginesMachinesUnread)),'negative: nor of a reading that failed');
  const blind=new EngineCard({catalog,comments,fleet:()=>[alone],fleetState:()=>'read',versionActs:{busy:()=>false,refusal:()=>''}});
  pin(!blind.versionsHtml(UNSLOTH).includes('engines-version-delete'),'negative: a card told nothing of the assemblies offers no removal of the version in use');
  on={read:'read',names:['c22002']};role='viewer';
  pin(!drawn().includes('engines-version-note'),'negative: a viewer, who removes nothing, is told no reason');
  role='admin';
  // Two versions: as before — the one in use is not removed, the other is, and no reason is said of either.
  const two={...alone,versions:[only,{version:'2025-04',state:'installed',error:''}]};
  for (const names of [[],['c22002']]) {
    on={read:'read',names};const both=drawn(two);
    assert.ok(!both.includes(remove)&&both.includes('data-t="engines-version-delete" data-t-id="proton:2025-04"')&&!both.includes('engines-version-note'));
  }
  pin(true,'two versions: the one in use keeps no «Delete version», the other has it, as before — assemblies or none');
  on={read:'read',names:[]};
  pin(!drawn({...alone,versions:[{...only,state:'installing'}]}).includes('engines-version-delete'),'negative: a version being installed is not removed');
  // A failed trial puts the removal in its box: the same rule holds there.
  const broken={...alone,tries:true,trials:{'2025-03':{verdict:{state:'failed',why:'no answer',model:'m.gguf',on:null,figures:null,caches:[],endedAt:1764400000}}}};
  const inBox=(html)=>html.slice(html.indexOf('data-t="engines-trial-box"'));
  pin(inBox(drawn(broken)).includes(remove),'a failed trial on the only version, no assembly: its box removes it, as before');
  on={read:'read',names:['c22002']};html=drawn(broken);
  pin(html.includes('data-t="engines-trial-box"')&&!html.includes('engines-version-delete')&&html.includes(note('held',say('enginesVerDeleteHeld',{names:'c22002'}))),
    'a failed trial on a version assemblies stand on: its box does not remove it either, and the reason is said');
}

// ── The acts on a row.
const sent=[];let failWith=null,changed=0;
const call=async(path,opts={})=>{sent.push({path,method:opts.method||'GET',body:opts.body});if(failWith){const e=new Error(failWith);throw e;}return {ok:true};};
const paints=[];
const acts=new EngineVersionActs({call,changed:async()=>{changed++;},paint:()=>paints.push(acts.busy()),name:(id)=>id==='strata'?'Strata':id,
  machine:(id,host)=>installed.machine(id,host)});
const reset=()=>{sent.length=0;asked.length=0;paints.length=0;answer=true;failWith=null;changed=0;acts.words='';};
{
  reset();
  pin(EngineVersionActs.ACTS.join()==='delete,trial','the acts of this class are «Delete version» and the trial: no «Use» and no «Follow the package\'s version» (#649)');
  for (const gone of ['use','follow']) {
    reset();
    pin(!(await acts.press({enginesVersionAct:gone,enginesVersionEngine:'strata',enginesVersionHost:'sierra',enginesVersionId:'v0.2.19'}))&&sent.length===0&&asked.length===0,
      `negative: a press that names «${gone}» does nothing and sends nothing — POST /api/engines/use is not asked from the card`);
  }
  reset();failWith='sierra: the cell c22007 (q.gguf) runs on strata@v0.2.22: stop it first';
  await acts.press({enginesVersionAct:'delete',enginesVersionEngine:'strata',enginesVersionHost:'sierra',enginesVersionId:'v0.2.22'});
  assert.deepEqual(sent,[{path:'/api/engines/uninstall',method:'POST',body:{hostId:'sierra',engine:'strata',version:'v0.2.22'}}]);
  pin(asked[0].danger===true&&asked[0].label===en.enginesVerDelete&&asked[0].message===say('enginesVerDeleteConfirm',{engine:'Strata',version:'v0.2.22',machine:'Sierra'}),
    '«Delete version» asks in the danger window');
  pin(acts.refusal('strata')===failWith&&!acts.busy()&&changed===0,'the scout\'s refusal is kept in its words, and the hold let go: nothing drawn as done');
  pin(acts.refusal('basalt')==='','negative: it stays with its engine, not on the card of another');
  reset();
  pin(!(await acts.press({enginesVersionAct:'update',enginesVersionEngine:'strata',enginesVersionHost:'sierra'}))&&!(await acts.press({}))&&sent.length===0,
    'negative: «Update…» is the window\'s, and a press that names nothing does nothing');
  acts.writing='/api/engines/uninstall';
  pin(!(await acts.press({enginesVersionAct:'delete',enginesVersionEngine:'strata',enginesVersionHost:'sierra',enginesVersionId:'v0.2.19'}))&&asked.length===0,
    'negative: a second press while a write is on its way is not taken');
  acts.writing='';
}

// ── The update window: a package from git, on a machine whose scout looks.
const clock={timers:[],setInterval(fn){this.timers.push(fn);return this.timers.length;},clearInterval(id){this.timers[id-1]=null;}};
const TAGS=[{tag:'v0.2.23',commit:'a'.repeat(40)},{tag:'v0.2.22',commit:'b'.repeat(40)},{tag:'v0.2.21',commit:'c'.repeat(40)},
 {tag:'v0.2.19',commit:'d'.repeat(40)}];
const MIT_FILE={file:'LICENSE',spdx:'MIT'};
let looks={},statuses=[],calls=[];
const answers=async(path,opts={})=>{
  calls.push({path,method:opts.method||'GET',body:opts.body});
  if(path.startsWith('/api/engines/package')) return {ok:true,engine:'strata',from:'catalog',check:{license:'MIT',licenseModels:'Qwen weights are their own',version:'v0.2.19'}};
  if(path==='/api/engines/inspect'){const tag=opts.body.tag||'v0.2.19';const said=looks[tag]||{tag,commit:'d'.repeat(40),license:MIT_FILE};
    return {ok:true,look:{url:opts.body.url,tag,commit:said.commit,tags:TAGS,moreTags:3,license:said.license}};}
  if(path==='/api/engines/consent') return {ok:true,engine:'strata',added:{...STRATA.added,agreed:[...STRATA.added.agreed,{spdx:opts.body.spdx,version:opts.body.version,by:'owner',at:1700000100}]}};
  if(path==='/api/engines/install') return {ok:true,job:{running:true,tag:`strata@${opts.body.tag}`}};
  if(path.startsWith('/api/engines/install-status')) return statuses.shift()||{running:true,lines:[],next:0};
  throw new Error(`no route ${path}`);
};
let refreshed=0;
const up=new EngineUpdate({call:answers,machine:(id,host)=>installed.machine(id,host),needs:(what)=>installed.need(what),name:()=>'Strata',
  changed:async()=>{refreshed++;},clock});
const idsRows=[{number:'E1',name:'',engine:'strata',version:{kind:'package'},resolvedVersion:'v0.2.19',assemblies:2,commands:3,missingMachines:[]},
               {number:'E2',name:'probe',engine:'strata',version:{kind:'exact',value:'v0.2.21'},resolvedVersion:'v0.2.21',assemblies:0,commands:0,missingMachines:[]},
               {number:'E3',name:'',engine:'basalt',version:{kind:'package'},resolvedVersion:'0.5.5',assemblies:1,commands:1,missingMachines:[]}];
const idsNow={known:true,adminNow:true,admin(){return this.adminNow;},takers:(engine,version)=>idsRows.filter((r)=>r.engine===engine&&r.resolvedVersion===version),
              of:(engine)=>idsRows.filter((r)=>r.engine===engine)};
const view=new EngineUpdateView(up,{ids:idsNow});
{
  await up.start(STRATA,'sierra');
  assert.deepEqual(calls.map((c)=>`${c.method} ${c.path}`),['GET /api/engines/package?engine=strata','POST /api/engines/inspect']);
  assert.deepEqual(calls[1].body,{hostId:'sierra',url:'https://github.com/Niko1221/Strata.git',engine:'strata'});
  pin(true,'the package\'s facts, then its repository\'s tags by the scout of THIS machine, the engine of the catalog named');
  const listed=up.choices().map((one)=>`${one.version}:${one.free?'free':one.why}${one.pin?':pin':''}${one.held?`:${one.held}`:''}`);
  assert.deepEqual(listed,['v0.2.23:free','v0.2.22:free:failed','v0.2.21:held:installed','v0.2.19:held:pin:installed']);
  pin(up.chosen==='v0.2.23','newest first, and the newest the machine does not hold is chosen first');
  pin(true,'the pin and what the machine holds are marked; one held whole is not offered again, one that failed is');
  let html=view.html();
  pin(html.includes('data-t="engine-update-version" data-t-id="v0.2.23" data-t-state="free" checked')&&html.includes('data-t-id="v0.2.21" data-t-state="held" disabled'),
    'the window draws them as such');
  pin(html.includes(esc(en.engineUpdatePin))&&html.includes('data-t="engine-update-more"'),'the package\'s version named; older tags said to be left out');
  pin(html.includes(`data-t="engine-update-trial" data-t-state="ahead">${esc(en.engineUpdateTrialAhead)}</p>`),
    'before the install it says the trial comes after it, by itself (#223) — no result drawn before there is one');
  up.choose('v0.2.21');pin(up.chosen==='v0.2.23','negative: a version the machine holds whole cannot be chosen');
  up.choose('v0.2.22');pin(up.chosen==='v0.2.22','one whose install failed can');
  up.choose('v0.2.23');
  looks['v0.2.23']={commit:'a'.repeat(40),license:MIT_FILE};
  calls.length=0;await up.next();
  assert.deepEqual(calls.map((c)=>c.body),[{hostId:'sierra',url:'https://github.com/Niko1221/Strata.git',tag:'v0.2.23',engine:'strata'}]);
  pin(up.step==='license'&&up.licence()==='MIT','the licence of the version chosen is read from that tag\'s own file');
  pin(!up.consented()&&!up.differs()&&!up.can('install'),'MIT as the last consent, but not for this version: asked, and the install waits for it');
  html=view.html();
  pin(html.includes('data-t="engine-update-differs" data-t-state="same"')&&html.includes('data-t="engine-update-agree"')&&!html.includes('Qwen weights'),
    'a licence the same as the last: the question, without the licence\'s words again');
  pin(/data-t="engine-update-install" disabled/.test(html),'negative: the install is off until the consent');
  up.agreed=true;pin(up.can('install'),'ticked, it goes');
  calls.length=0;await up.install();
  assert.deepEqual(calls.map((c)=>`${c.path} ${JSON.stringify(c.body)}`).slice(0,2),
    ['/api/engines/consent {"engine":"strata","version":"v0.2.23","spdx":"MIT"}','/api/engines/install {"hostId":"sierra","engine":"strata","tag":"v0.2.23"}']);
  pin(true,'the consent to that exact version is recorded first, then the tag installed on this machine');
  pin(up.step==='install'&&up.ended()==='running'&&up.consented(),'its log followed; the consent stands');
  statuses=[{running:false,done:true,rc:0,lines:['$ git fetch --depth 1','installed'],next:2}];
  await clock.timers.find(Boolean)();
  pin(up.ended()==='installed'&&refreshed===1&&clock.timers.every((one)=>one===null),'the install ends: the machines read again, the beat stops');
  html=view.html();
  pin(html.includes('data-t="engine-update-ended" data-t-state="installed"')&&html.includes('installed</pre>')&&!html.includes('engine-update-use'),
    'installed: its log, and no «Use» on this machine — the engine ID chooses the version (#649)');
  pin(html.includes(esc(say('engineUpdateAfter')))&&html.includes(esc(say('engineUpdateAfterWhy',{version:'v0.2.23'}))),
    'it says that the version stands and no ID takes it, so the assemblies do not take it on their own');
  const reassign=html.match(/data-engine-update-act="reassign" data-engine-update-id="(\w+)"/g)||[];
  pin(reassign.length===2&&html.includes('data-engine-update-id="E1"')&&html.includes('data-engine-update-id="E2"')&&!html.includes('data-engine-update-id="E3"'),
    'the first way on: one «Reassign …» for each ID of this engine, and none for an ID of another');
  pin(html.includes(esc(say('engineUpdateReassignBtn',{id:'E2 · probe'})))&&html.includes(esc(say('engineUpdateNewBtn',{version:'v0.2.23'})))
    &&html.includes('data-engine-update-act="new-id"'),'the second way on: «＋ Engine ID with v0.2.23»; an ID with a name is said with it');
  pin(typeof up.use==='undefined'&&typeof up.used==='undefined'&&calls.every((c)=>c.path!=='/api/engines/use'),
    'negative: the window has no «Use» and asks POST /api/engines/use of nobody');
  idsNow.known=false;
  const unread=view.html();
  pin(unread.includes('data-t="engine-update-after-why" data-t-state="unread"')&&!unread.includes('data-engine-update-act="reassign"')&&!unread.includes('new-id'),
    'negative: IDs not read: the window says so and offers neither way on');
  idsNow.known=true;idsNow.adminNow=false;
  const viewer=view.html();
  pin(!viewer.includes('data-engine-update-act="reassign"')&&!viewer.includes('data-engine-update-cards')&&viewer.includes('engine-update-after-why'),
    'negative: a viewer is told, and has no button that writes');
  idsNow.adminNow=true;
  idsRows.push({number:'E4',name:'',engine:'strata',version:{kind:'exact',value:'v0.2.23'},resolvedVersion:'v0.2.23',assemblies:0,commands:0,missingMachines:[]});
  const taken=view.html();
  pin(taken.includes(esc(say('engineUpdateAfterTaken',{ids:'E4'})))&&!taken.includes(esc(say('engineUpdateAfter'))),
    'a version an ID already takes says who, and not that nobody does');
  idsRows.pop();
  up.close();pin(!up.open&&view.html()==='','closed, nothing is drawn');
}
// A licence the caravan cannot name, a licence that differs, a machine that cannot take a version.
{
  looks['v0.2.23']={commit:'a'.repeat(40),license:{file:'LICENSE',spdx:null}};
  await up.start(STRATA,'sierra');await up.next();
  pin(!up.nameable()&&!up.can('install')&&view.html().includes('data-t="engine-update-license" data-t-state="unknown"'),
    'a licence file the caravan does not recognize: said, and no install');
  looks['v0.2.23']={commit:'a'.repeat(40),license:null};
  up.back();await up.next();
  pin(view.html().includes('data-t="engine-update-license" data-t-state="missing"'),'no licence file at all: said so too');
  looks['v0.2.23']={commit:'a'.repeat(40),license:{file:'COPYING',spdx:'GPL-3.0-only'}};
  up.back();await up.next();
  const html=view.html();
  pin(up.differs()&&html.includes('data-t="engine-update-differs" data-t-state="differs"')&&html.includes('Qwen weights')
    &&html.includes(esc(en.engineAddCopyleft)),'a licence other than the last: its words first — the models\' licences, the GPL\'s process — then the question');
  up.close();
  calls.length=0;await up.start(STRATA,'india');
  pin(calls.length===1&&up.cannot()===say('engineAddMachineOldScout',{version:'2.57.0',need:'2.58.0'})&&!up.can('next')
    &&view.html().includes('data-t="engine-update-cannot"'),'a scout that does not look at repositories is said so, and nothing is asked of it');
  up.close();
  await up.start(STRATA,'mute');
  pin(up.cannot()===en.engineAddMachineAway,'negative: nor of a machine away');
  up.close();
}
// A package from an archive: exactly the versions it names past its pin, under its own licence; one not pinned yet not offered.
{
  const BASALT={id:'basalt',registered:true,package:'catalog',license:'MIT',version:'0.5.5',added:{from:'catalog',agreed:[{spdx:'MIT',version:'0.5.5',by:'owner',at:1}]},
    versions:{from:'newer',newer:[{version:'0.7.0',released:'2026-12-01',installs:false},{version:'0.6.0',released:'2026-11-28',notes:'Gemma 4',installs:true}]}};
  const basaltMachine={machine:'Sierra',hostId:'sierra',said:true,versions:[{version:'0.5.5',state:'installed',error:''}],use:{state:'pin',version:'0.5.5',chosen:null},
    online:true,installs:true,looks:false,scoutVersion:'2.56.0'};
  const arch=new EngineUpdate({call:async(path,opts={})=>{calls.push({path,body:opts.body});
      return path.startsWith('/api/engines/package')?{ok:true,check:{license:'MIT'}}:{ok:true,job:{running:true}};},
    machine:()=>basaltMachine,needs:()=>'2.58.0',name:()=>'Basalt',clock});
  calls.length=0;await arch.start(BASALT,'sierra');
  pin(calls.length===1&&!arch.cannot(),'no repository to look at: no scout is asked, and an old one that does not look still installs');
  assert.deepEqual(arch.choices().map((one)=>`${one.version}:${one.free?'free':one.why}`),['0.7.0:unpinned','0.6.0:free']);
  pin(arch.chosen==='0.6.0','exactly the versions the package names; one whose archive it does not pin is offered, not chosen');
  await arch.next();
  pin(arch.step==='license'&&arch.licence()==='MIT'&&calls.length===1,'the package\'s licence, with no look');
  arch.agreed=true;calls.length=0;await arch.install();
  assert.deepEqual(calls.map((c)=>`${c.path} ${JSON.stringify(c.body)}`),
    ['/api/engines/consent {"engine":"basalt","version":"0.6.0","spdx":"MIT"}','/api/engines/install {"hostId":"sierra","engine":"basalt","tag":"0.6.0"}',
     '/api/engines/install-status?hostId=sierra&since=0 undefined']);
  pin(true,'its consent, then its install by its version, then its log from its first line');
  arch.close();
  const basaltView=new EngineUpdateView(arch);
  await arch.start(BASALT,'sierra');
  const html=basaltView.html();
  pin(html.includes('data-t="engine-update-version" data-t-id="0.7.0" data-t-state="unpinned" disabled')&&html.includes(esc(en.engineUpdateUnpinned))
    &&html.includes('2026-11-28 · Gemma 4'),'drawn with its day and notes, the unpinned one with why');
  arch.close();
}
// The follower of an install is one for the add dialog and the window: its reading of a job's record.
{
  assert.deepEqual([null,{ok:false},{running:true},{running:false},{done:true,rc:0},{done:true,rc:1}].map((job)=>InstallJob.ended(job)),
    ['','unanswered','running','lost','installed','failed']);
  pin(true,'not started, a machine that does not answer, running, gone, installed, failed — six states, one reading');
}

for (const why of pass) console.log("  ok  " + why);
console.log(`js engine versions OK: ${pass.length} pins — the machines, the card's table, its acts, the update window, the install's follower`);
'''


def wiring():
    """The page puts the parts together: the card's version acts go through EngineVersionActs and «Update…» to EngineUpdate, the window
    has its overlay in the page's shell, the add dialog follows its install by the same follower, and no route is called by hand in the
    page itself."""
    page = (ROOT / "static/js/engines-page.js").read_text(encoding="utf-8")
    html = (ROOT / "static/engines.html").read_text(encoding="utf-8")
    add = (ROOT / "static/js/engine-add.js").read_text(encoding="utf-8")
    problems = []
    if "new EngineVersionActs(" not in page or "this.versionActs.press(press.dataset)" not in page:
        problems.append("engines-page.js must hand a version's act to EngineVersionActs")
    if "this.update.start(row, hostId)" not in page or "new EngineUpdate(" not in page:
        problems.append("engines-page.js must open «Update…» through EngineUpdate")
    if re.search(r'"/api/engines/(use|consent|uninstall)"', page):
        problems.append("engines-page.js calls a route of the versions by hand: the acts and the window own them")
    if 'id="engineUpdateOverlay"' not in html or "data-engine-update-box" not in html:
        problems.append("engines.html has no overlay for the update window (engineUpdateOverlay, data-engine-update-box)")
    if html.find('id="engineUpdateOverlay"') > html.find('id="confirmOverlay"'):
        problems.append("the update window's overlay must stand before the confirm window's: its questions are asked over it")
    if "new InstallJob(" not in add or re.search(r"call\(`/api/engines/install-status", add):
        problems.append("engine-add.js follows its install by hand again: InstallJob is the one follower")
    # #649: the version is the engine ID's choice, not the machine's. No page of the frontend asks the route that chose it for a machine.
    for file in sorted((ROOT / "static/js").glob("*.js")):
        if "/api/engines/use" in file.read_text(encoding="utf-8"):
            problems.append(f"{file.name} asks POST /api/engines/use: «Use» and «Follow the package's version» are gone, the engine ID chooses (#649)")
    if 'id="enginesIds"' not in html:
        problems.append("engines.html has no place for the block «Engine IDs» (enginesIds)")
    if "new EngineIds(" not in page or "new EngineIdWindows(" not in page or "this.idsClicked(target)" not in page:
        problems.append("engines-page.js must hand the engine IDs to EngineIds, their windows to EngineIdWindows and their presses to idsClicked")
    css = (ROOT / "static/css/engines.css").read_text(encoding="utf-8")
    foot = re.search(r"\.engines-versions tr\.engines-version-foot td \{([^}]*)\}", css)
    if not foot or "white-space: normal" not in foot.group(1):
        problems.append("engines.css: the cell under a machine's rows is its row's first, which does not wrap: a sentence there would push "
                        "the acts out of the card (#568)")
    return problems


def main():
    problems = wiring()
    if problems:
        print("js engine versions FAILED (wiring):")
        for line in problems:
            print("  - " + line)
        raise SystemExit(1)
    print("  ok  the page hands the acts and «Update…» to their classes, the window has its overlay, one follower of an install")
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_engine_versions.tmp.mjs"
    probe.write_text(PROBE)
    try:
        result = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), cwd=ROOT,
                                env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs",
                                     "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"},
                                capture_output=True, text=True, timeout=60)
        print(result.stdout, end="")
        print(result.stderr, end="", file=sys.stderr)
    finally:
        probe.unlink(missing_ok=True)
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
