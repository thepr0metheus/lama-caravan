#!/usr/bin/env python3
"""The states of an engine on /engines (issue #227, the second round of mockups, the owner's choice of 2026-11-30), on the real modules:
one rule of where an engine stands over the fleet (engine-state.js EngineState) — a version installing, a failed trial, a version past the
pin no machine holds, a frozen package, a machine aside — read by the list's note (engine-list.js) and the card's band (engine-card.js)
alike; the headline of a failed trial in the page's words and its box under the version's row (engine-trial-view.js); the version past
the pin at the machine that lacks it, the frozen package's reason at the top of the tab; the list's figure for packages and its licence,
and no copy on the NAS since #715. The page's wiring is read off its source.

Each rule with its negative: no state while the machines are not read, nor for an engine not added; a version installing has no start
time — since #715 the controller reads no install job of a scout —, no live log and no button; a trial refused or passed has no stage; a
version held anywhere is no news; a version past the pin and a frozen package have no «Update…» and no «Install on a machine…»: an agent
installs a version, by the words of the window «Install an engine» (#714).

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
const {EngineCard}=await import('../static/js/engine-card.js');
const {EngineList}=await import('../static/js/engine-list.js');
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
const MACHINES=[
 {hostId:'sierra',name:'Sierra',online:true,scoutVersion:'2.66.0',cells:true,tries:true,
  installed:[mark('transcribe','b6a6aca','installed'),mark('transcribe','v0.5.2','installing'),mark('ik','t0002','installed'),
             mark('strata-ds','v0.2.13.1','installed'),mark('prism','b10743','installed'),mark('prism','b12232','installed'),mark('basalt','0.5.5','installed')],
  uses:{transcribe:{state:'pin',version:'b6a6aca',chosen:null},prism:{state:'chosen',version:'b12232',chosen:'b12232'},basalt:{state:'pin',version:'0.5.5',chosen:null}},
  trials:{transcribe:{b6a6aca:PASSED},ik:{t0002:FAILED}}},
 {hostId:'proton',name:'Proton',online:true,scoutVersion:'2.66.0',cells:true,tries:true,
  installed:[mark('prism','b10743','installed')],uses:{prism:{state:'pin',version:'b10743',chosen:null}},trials:{}},
 {hostId:'mute',name:'Mute',online:false,scoutVersion:'',cells:true,installed:null}];
const installed=new EngineInstalled({get:async()=>({ok:true,machines:MACHINES,needs:{trials:'2.65.0'}})});
await installed.load();
const added={from:'catalog',by:'owner',at:1700000000,agreed:[]};
const ROWS={
 transcribe:{id:'transcribe',registered:true,license:'MIT',version:'b6a6aca',added,
   versions:{from:'newer',newer:[{version:'v0.5.2',released:'2026-11-29',notes:'v0.2.0 to v0.5.1 came between'}]}},
 ik:{id:'ik',registered:true,license:'MIT',version:'t0002',added,versions:{from:'tags',url:'https://github.com/ikawrakow/ik_llama.cpp'}},
 'strata-ds':{id:'strata-ds',registered:true,license:'MIT',version:'v0.2.13.1',added,versions:{from:'frozen',why:'Strata runs DeepSeek up to 0.2.13.1'}},
 prism:{id:'prism',registered:true,license:'MIT',version:'b10743',added,versions:{from:'newer',newer:[{version:'b12232',released:'2026-11-26',notes:'the fork at build 12232'}]}},
 basalt:{id:'basalt',registered:true,license:'MIT',version:'0.5.5',added,versions:{from:'newer',newer:[
   {version:'0.6.0',released:'2026-11-28',notes:'Gemma 4 joins'},{version:'0.7.0',released:'2026-12-01',notes:''}]}},
};
const state=(id,fleet=installed.fleet(id))=>EngineState.read(ROWS[id],fleet,'read');

// ── EngineState: one rule, the most pressing first.
{
  const s=state('transcribe');
  assert.deepEqual(s.installing,[{hostId:'sierra',machine:'Sierra',version:'v0.5.2'}]);
  pin(s.main().kind==='installing','a version installing on a machine, said by the scout\'s word');
  const withJob=state('transcribe',installed.fleet('transcribe').map((one)=>({...one,job:{running:true,startedAt:1764500000,tag:'transcribe@v0.5.2'}})));
  pin(!('startedAt' in withJob.installing[0]),'negative: no start time, not even from a job a machine row still carries — the controller reads no install job (#715)');
  pin(s.newer.length===0,'negative: a version past the pin that a machine holds — installing too — is no news');
  pin(state('ik').main().kind==='failed'&&state('ik').failed[0].version==='t0002'&&state('ik').failed[0].record===FAILED,'a version whose last trial failed, with its record');
  pin(state('transcribe').failed.length===0,'negative: a trial that passed is no failure');
  const basalt=state('basalt');
  pin(basalt.main().kind==='newer'&&basalt.newer.map((v)=>v.version).join()==='0.6.0,0.7.0','the versions past the pin no machine holds');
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

// ── The card: its band by the state, the rows under a version, the foot of a machine.
let current=ROWS.transcribe,role='admin';
const catalog={admin:()=>role==='admin',current:()=>current,count:()=>0,editor:()=>'',adding:false};
const comments={count:()=>null,feedHtml:()=>'',pinnedHtml:()=>''};
const card=new EngineCard({catalog,comments,fleet:(id)=>installed.fleet(id),fleetState:()=>'read',installs:(id)=>installed.installs(id),
  versionActs:{busy:()=>false,refusal:()=>'',trialOn:()=>null}});
const band=(id)=>{current=ROWS[id];return card.bandHtml(ROWS[id]);};
{
  let b=band('transcribe');
  pin(b.includes('data-t-state="installing"')&&b.includes('ui-band--busy')&&b.includes(esc(say('enginesBandInstalling',{version:'v0.5.2',machine:'Sierra'}))),
    'installing: the band says which version, and where');
  pin(b.includes(esc(say('enginesBandInstallingKeeps',{version:'b6a6aca'})))&&!b.includes('<button'),'what its assemblies run on meanwhile, and no button: waiting is no act');
  b=band('ik');
  pin(b.includes('data-t-state="trial-failed"')&&b.includes('ui-band--bad')&&b.includes(esc(say('enginesBandTrialFailed',{version:'t0002',machine:'Sierra'})))
    &&b.includes(esc(en.enginesTrialStageHealth))&&b.includes('data-t="engines-card-trial" data-t-id="sierra:t0002"')&&b.includes(esc(en.enginesTrialAgain)),
    'a failed trial: the band says it, where it stopped, and «Run the trial again» on that version');
  b=band('basalt');
  pin(b.includes('data-t-state="stands"')&&b.includes('data-t="engines-card-band-note" data-t-state="newer"')&&b.includes('0.6.0'),
    'a version past the pin: the band of where it stands, and its line');
  pin(!b.includes('<button')&&!b.includes('data-engines-act="install"')&&!b.includes('data-engines-version-act="update"'),
    'negative: no «Update…» and no «Install on a machine…» in the band — an agent installs a version (#714, #715)');
  b=band('strata-ds');
  pin(b.includes('data-t-state="frozen"')&&b.includes(esc(say('enginesBandFrozen',{version:'v0.2.13.1'}))),'frozen: its line under the band');
  b=band('prism');
  pin(b.includes('data-t-state="aside"')&&b.includes(esc(say('enginesBandAsideNewer',{machine:'Sierra',version:'b12232',pin:'b10743'}))),'a machine aside, past the package');
  role='viewer';pin(!band('ik').includes('<button')&&!band('basalt').includes('<button'),'a viewer sees the states with no button');role='admin';
  const blind=new EngineCard({catalog,comments,fleet:(id)=>installed.fleet(id),fleetState:()=>'asking',installs:()=>null,
    versionActs:{busy:()=>false,refusal:()=>'',trialOn:()=>null}});
  pin(!blind.bandHtml(ROWS.ik).includes('trial-failed')&&!blind.bandHtml(ROWS.basalt).includes('engines-card-band-note'),'negative: no state while the machines are not read');
}
{
  current=ROWS.transcribe;
  let v=card.versionsHtml(ROWS.transcribe);
  pin(v.includes(esc(en.enginesInstallInstalling))&&!v.includes(' · '+esc(en.enginesInstallInstalling)),'the row of an install says it installs');
  pin(!v.includes('engines-install-log'),'negative: no live log under it — the controller follows no install (#715)');
  current=ROWS.ik;v=card.versionsHtml(ROWS.ik);
  pin(v.includes('data-t="engines-version-trial-row" data-t-id="sierra:t0002"')&&v.includes('data-t="engines-trial-box"'),'a failed trial: its box under the row');
  const row=v.slice(v.indexOf('data-t="engines-version-row" data-t-id="sierra"'),v.indexOf('data-t="engines-version-trial-row"'));
  pin(!row.includes('engines-version-trial-run')&&!row.includes('engines-version-delete'),'its trial and its removal are the box\'s, not twice in the row');
  const inBox=v.slice(v.indexOf('data-t="engines-trial-box"'));
  pin(/ui-btn--main"[^>]*data-engines-version-act="trial"/.test(inBox)&&inBox.includes('data-engines-version-act="delete"'),'the box carries «Run the trial again», the main one, and «Delete version»');
  current=ROWS.basalt;v=card.versionsHtml(ROWS.basalt);
  pin(v.includes('data-t="engines-version-newer" data-t-id="0.6.0"')&&v.includes('Gemma 4 joins')&&v.includes(esc(EngineCard.day('2026-11-28'))),
    'a version past the pin at the machine that lacks it: its day and the package\'s words');
  pin(v.includes('data-t="engines-version-newer" data-t-id="0.7.0"')&&!v.includes('data-engines-version-act="update"'),
    'each version past the pin said, and no «Update…»: an agent installs it (#714, #715)');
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
  pin(!tab.includes('engines-version-frozen')&&!tab.includes('data-engines-version-act="update"'),
    'negative: the frozen package said once, at the top — no «no update» line at a machine, where no «Update…» stands for others either (#715)');
  current=ROWS.ik;
  pin(!card.machinesHtml(ROWS.ik).includes('data-t="engines-frozen"'),'negative: a package that is not frozen has no such block');
}

// ── The list: the figure for a package, its facts, the state under the figure.
{
  const rows=[...Object.values(ROWS),{id:'idle',registered:true,license:'MIT',version:'v1',added,versions:{from:'tags',url:'u'}}];
  const listCatalog={rows:()=>rows,admin:()=>true,current:()=>null,rowHtml:(row,opts)=>JSON.stringify({id:row.id,...opts})+'\n',messageHtml:()=>'',addHtml:()=>''};
  let read='read';
  const list=new EngineList({catalog:listCatalog,runners:()=>[],anywhere:()=>true,installs:(id)=>installed.installs(id),fleet:(id)=>installed.fleet(id),
    fleetState:()=>read,kept:()=>true});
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
  pin(d.basalt.facts.includes('MIT')&&!d.basalt.facts.includes('NAS'),'its licence; negative: no copy on the NAS, whatever a caller of before hands it (#715)');
  const before=list.rowsKey();read='asking';d=drawn();
  pin(!d.ik.note&&before!==list.rowsKey(),'negative: no word while the machines are not read, and the rows are drawn again when it comes');
}

// ── The page's wiring, read off its source.
{
  const page=(await import('node:fs')).readFileSync(new URL('../static/js/engines-page.js',import.meta.url),'utf8');
  pin(page.includes('this.refreshBand();'),'the machines moved: the band is drawn anew');
  pin(!/InstallLog|installLog|install-log|InstallLogAct/.test(page),'negative: no follower of installs and no log of one on the page (#715)');
  pin(page.includes('fleetState: () => this.installed.state'),'the list reads the machines\' installs');
  pin(!/EngineCop|copyView|copyAct|data-engines-copy|engine-cop(y|ies)/.test(page),'negative: no copy on the NAS on the page: its block, its acts, its module went in #715');
}
console.log(pass.map((why)=>`  ok  ${why}`).join('\n'));
console.log(`js engine states OK: ${pass.length} pins — the one rule of states, the trial's box, the band, the table, the list`);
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
