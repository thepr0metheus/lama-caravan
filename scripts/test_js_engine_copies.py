#!/usr/bin/env python3
"""The copy of an engine's version on the NAS on /engines (issue #225; variant А: a block of the card's tab «Machines and versions»), by
value on the real modules: what the page asks of the controller and keeps of its answers (engine-copies.js EngineCopies — the copies
read, a save naming the machine whose scout makes a snapshot and wheels, a check, a removal, a job followed to its end and the copies
read again), how the block is drawn (engine-copy-view.js EngineCopyView — the version the package pins; a copy kept whole with its size,
its pieces and its last check; a copy without all of its version's wheels (#323); a copy with a piece missing or found broken; an
inventory that does not read; the copies of other
versions; a job running, another's job, a job failed; the refusals of the licence, the source and the store; an admin's acts and the
machine chosen), the card's tab that carries it (engine-card.js) and the page's confirm before a removal (engines-page.js copyAct).

Each rule has its negative: copies not read are said so and never «no copy»; a copy with a piece missing, found broken at its check or
whose inventory does not read is never «whole»; a viewer has no button, and a press of his does nothing; a machine whose scout cannot
make a copy's pieces is not offered, and a save the controller makes alone names no machine; a licence that does not let a copy be kept
and a store that takes none give no save; a removal not confirmed removes nothing; a group of the catalog has no copy.

Run: python3 scripts/test_js_engine_copies.py
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class EngineCopiesPins:
    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
const en=(await import('../static/js/i18n/en.js')).default;
const confirms=[];let confirmed=false;
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>String(en[key]||key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`),
 'i18n.errorWords':(error)=>String(error?.message??error),
 'dialogs.appConfirm':async(...args)=>{confirms.push(args);return confirmed;}
};
const {EngineCopies}=await import('../static/js/engine-copies.js');
const {EngineCopyView}=await import('../static/js/engine-copy-view.js');
const {EngineCard}=await import('../static/js/engine-card.js');
const {EnginesPage}=await import('../static/js/engines-page.js');
const esc=(s)=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
const say=(key,vars={})=>esc(String(en[key]).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`));
const MiB=2**20;
const day=(at)=>new Date(at*1000).toLocaleString();

// The copies as GET /api/engines/copies says them (EngineCopies::list): the store, every copy, what each package would be copied as, the job.
const STORE={root:'/data/engines',usable:true,refused:null,limitBytes:100*2**30,usedBytes:30*2**30,freeBytes:2*2**40};
const ARCHIVE={kind:'archive',name:'basalt-0.5.5.tar.gz',url:'https://example.org/basalt-0.5.5.tar.gz',sha256:'a'.repeat(64),bytes:20*MiB};
const WHOLE={format:1,engine:'basalt',version:'0.5.5',source:{archive:{}},license:'MIT',pieces:[ARCHIVE],savedBy:'owner',savedAt:1700000000,
 checked:{at:1700000000,how:'saved',ok:true,broken:null},bytes:20*MiB,state:'whole',missing:[]};
const FETCHED={kind:'fetch',name:'engine.tar.gz',url:'https://example.org/engine.tar.gz',sha256:'e'.repeat(64),bytes:445*MiB};
const SNAPSHOT={kind:'git',name:'source.tar.gz',url:'https://example.org/forge/strata',sha256:'b'.repeat(64),bytes:300*MiB,
 commit:'0123456789abcdef0123456789abcdef01234567',madeOn:'hotel'};
const WHEELS={kind:'wheels',name:'wheels.tar.gz',url:null,sha256:'c'.repeat(64),bytes:900*MiB,python:'3.12.3',count:41,madeOn:'hotel'};
const GIT={format:1,engine:'strata-ds',version:'v0.2.13.1',source:{git:{}},license:'Apache-2.0',pieces:[FETCHED,SNAPSHOT,{...WHEELS,python:null}],
 savedBy:'owner',savedAt:1700002000,checked:{at:1700002000,how:'saved',ok:true,broken:null},bytes:1645*MiB,state:'whole',missing:[]};
const SAVABLE={
 basalt:{version:'0.5.5',savable:true,machine:false,refused:null},
 'strata-ds':{version:'v0.2.13.1',savable:true,machine:true,refused:null},
 closed:{version:'1.0',savable:false,machine:false,refused:{why:'own',id:'LicenseRef-Closed',words:'a copy of closed@1.0 is not kept'}},
 whisper:{version:null,savable:false,machine:false,refused:{why:'source',id:'',words:'whisper: its package says no source'}}};
const IDLE={running:false,kind:null,tag:'',startedAt:0,finishedAt:null,done:false,ok:false,error:null,lines:[],next:0,dropped:0};
const listed=(over={})=>({ok:true,store:STORE,copies:[WHOLE],savable:SAVABLE,job:IDLE,...over});
// The machines as GET /api/engines/installed says them: `copies` — its scout makes a copy's pieces (2.60.0, a machine of assemblies).
const MACHINES=[
 {hostId:'charlie',name:'Charlie',online:true,copies:true,installed:[]},
 {hostId:'hotel',name:'Hotel',online:true,copies:true,installed:[{engine:'strata-ds',version:'v0.2.13.1',state:'installed'}]},
 {hostId:'proton',name:'Proton',online:true,copies:false,installed:[{engine:'strata-ds',version:'v0.2.13.1',state:'installed'}]},
 {hostId:'sierra',name:'Sierra',online:false,copies:true,installed:[]}];

// A controller that answers each path as the test says, and keeps what was asked.
const asked=[];let answers={};
const call=async(path,opts={})=>{asked.push([path,opts.method||'GET',opts.body??null]);const said=answers[path.split('?')[0]];
 if(said instanceof Error) throw said; return typeof said==='function'?said(opts.body,path):said;};
const clocked=()=>({timers:[],setInterval(fn){this.timers.push(fn);return this.timers.length;},clearInterval(id){this.timers[id-1]=null;},
 live(){return this.timers.filter(Boolean).length;}});
const clock=clocked();
let changed=0,admin=true,machines=MACHINES;
const copies=new EngineCopies({call,changed:()=>{changed++;},clock});
const view=new EngineCopyView({copies,machines:()=>machines,need:(what)=>what==='copies'?'2.60.0':null,admin:()=>admin});

// ── Not read: said so, never «no copy».
answers['/api/engines/copies']=new Error('HTTP 500: the NAS did not answer');
await copies.load();
assert.equal(copies.state,'failed');
let html=view.html({id:'basalt'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="unknown"')&&html.includes(say('enginesCopiesUnread',{error:'HTTP 500: the NAS did not answer'})),
  'copies not read are said so, with why');
assert.ok(!html.includes(say('enginesCopyNone'))&&!html.includes('<button'),'negative: never «no copy is kept», and nothing to press');
assert.equal(copies.copyOf('basalt','0.5.5'),null);assert.equal(copies.store(),null);assert.deepEqual(copies.othersOf('basalt','0.5.5'),[]);
answers['/api/engines/copies']={ok:true};
await copies.load();
assert.equal(copies.error,'no copies in the answer','an answer without its copies is no reading');

// ── Read: a copy kept whole, its pieces, the store's figures; an admin's acts.
answers['/api/engines/copies']=listed();
await copies.load();
assert.equal(copies.state,'read');assert.equal(copies.job(),null,'no job since the controller started is none');
assert.equal(clock.live(),0,'and nothing is followed');
html=view.html({id:'basalt'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="whole"'));
assert.ok(html.includes('data-t="engines-copy-version"')&&html.includes(say('enginesCopyVersion',{version:'0.5.5'})),'the version the package pins');
assert.ok(html.includes('data-t="engines-copy-mark" data-t-state="whole"')
  &&html.includes(say('enginesCopyWhole',{size:'20 MiB',how:en.enginesCopyHowSaved,day:day(1700000000)})),
  'kept, its size, the hash matches as it was saved, and when');
assert.ok(html.includes('data-t="engines-copy-piece" data-t-id="archive"')&&html.includes(`${say('enginesCopyPieceArchive')} · <code>basalt-0.5.5.tar.gz</code> · 20 MiB`)
  &&html.includes(`<code title="${'a'.repeat(64)}">${'a'.repeat(12)}</code>`),'each piece: what it is, its name, its size, its hash');
assert.ok(html.includes('data-t="engines-copy-usage"')
  &&html.includes(`${say('enginesCopyStoreUsage',{used:'30.0 GB',limit:'100 GB'})} · ${say('enginesCopyStoreFree',{free:'2.0 TB'})}`),
  'what the copies take of their limit, and the room left on the disk');
assert.ok(html.includes('data-engine-copy-act="save" data-t="engines-copy-save" data-engine-copy-id="basalt" data-engine-copy-version="0.5.5"')
  &&html.includes(say('enginesCopySaveAgain')),'a copy kept is saved again');
assert.ok(html.includes('data-engine-copy-act="check" data-t="engines-copy-check"')&&html.includes('data-engine-copy-act="delete" data-t="engines-copy-delete"'),
  'checked again, deleted');
assert.ok(!html.includes('data-t="engines-copy-host"')&&!html.includes('data-t="engines-copy-other"'),
  'negative: an archive is the controller\'s to fetch — no machine asked for —, and no other version is kept');
assert.equal(view.hostFor('basalt','0.5.5'),null,'negative: and its save names no machine, though some could make one');
machines=[...MACHINES,{hostId:'foxtrot',name:'Foxtrot',online:true,copies:true,installed:[{engine:'basalt',version:'0.5.5',state:'installed'}]}];
html=view.html({id:'basalt'});
assert.ok(html.includes('data-t="engines-copy-host"')&&html.includes(say('enginesCopyWheelsFrom')),'an archive\'s wheels: from a machine where its version stands');
assert.ok(html.includes(`<option value="">${say('enginesCopyNoWheels')}</option><option value="foxtrot" selected>Foxtrot</option>`),
  'that machine first; none — the archive alone — is a choice too');
assert.ok(!html.includes('value="charlie"')&&!html.includes('value="hotel"'),'negative: not a machine where the version does not stand: it has no wheels of it');
assert.equal(view.hostFor('basalt','0.5.5'),'foxtrot','the save names it');
view.choose('basalt','');
assert.equal(view.hostFor('basalt','0.5.5'),null,'the person chose none: the archive alone');
assert.ok(view.html({id:'basalt'}).includes(`<option value="" selected>${say('enginesCopyNoWheels')}</option>`));
view.choose('basalt','foxtrot');machines=MACHINES;
admin=false;html=view.html({id:'basalt'});
assert.ok(html.includes('data-t="engines-copy-mark" data-t-state="whole"')&&!html.includes('<button')&&!html.includes('<select'),
  'negative: a viewer sees the copy and has nothing to press');
admin=true;

// ── Not whole: a piece missing, a check that found one broken; a check again that found them whole.
answers['/api/engines/copies']=listed({copies:[{...WHOLE,state:'broken',missing:['basalt-0.5.5.tar.gz']}]});
await copies.load();html=view.html({id:'basalt'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="broken"')&&html.includes('data-t="engines-copy-mark" data-t-state="missing"')
  &&html.includes(say('enginesCopyMissing',{pieces:'basalt-0.5.5.tar.gz'})),'a piece missing: not whole, and which');
assert.ok(!html.includes(say('enginesCopyWhole',{size:'20 MiB',how:en.enginesCopyHowSaved,day:day(1700000000)})),'negative: never drawn whole');
const rotten={at:1700000500,how:'checked',ok:false,broken:'basalt-0.5.5.tar.gz: its SHA-256 is 00ff now'};
answers['/api/engines/copies']=listed({copies:[{...WHOLE,checked:rotten}]});
await copies.load();html=view.html({id:'basalt'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="broken"')&&html.includes('data-t="engines-copy-mark" data-t-state="broken"')
  &&html.includes(say('enginesCopyBroken',{why:rotten.broken,day:day(1700000500)})),'found broken at its last check: which piece, and when');
answers['/api/engines/copies']=listed({copies:[{...WHOLE,checked:{at:1700000900,how:'checked',ok:true,broken:null}}]});
await copies.load();
assert.ok(view.html({id:'basalt'}).includes(say('enginesCopyWhole',{size:'20 MiB',how:en.enginesCopyHowChecked,day:day(1700000900)})),
  'the mark is the last check\'s, and says it was one');
// Issue #323: its pieces whole and not all of its version's wheels — the controller's words why, never drawn whole; found broken at its
// check, it is broken whatever its wheels.
const gap='sierra-pc: basalt@0.5.5 is not installed whole on this machine, and its source is no pip packages';
answers['/api/engines/copies']=listed({copies:[{...WHOLE,state:'partial',gap}]});
await copies.load();html=view.html({id:'basalt'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="partial"')&&html.includes('data-t="engines-copy-mark" data-t-state="partial"')
  &&html.includes(say('enginesCopyPartial',{size:'20 MiB',how:en.enginesCopyHowSaved,day:day(1700000000),gap})),'kept without all of its wheels: why');
assert.ok(html.includes('class="engines-copy-state bad"')&&!html.includes('data-t-state="whole"'),
  'negative: a copy without all of its wheels is marked, and never drawn whole');
answers['/api/engines/copies']=listed({copies:[{...WHOLE,state:'partial',gap,checked:rotten}]});
await copies.load();html=view.html({id:'basalt'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="broken"')&&html.includes(say('enginesCopyBroken',{why:rotten.broken,day:day(1700000500)})),
  'negative: found broken at its check, a copy without all of its wheels is broken');

// ── An inventory that does not read; the copies of other versions.
answers['/api/engines/copies']=listed({copies:[
 {unreadable:'/data/engines/versions/basalt/0.5.5.json',why:'pieces[1].sha256: not a SHA-256'},
 {...WHOLE,version:'0.3.2',pieces:[{...ARCHIVE,name:'basalt-0.3.2.tar.gz',sha256:'d'.repeat(64),bytes:18*MiB}],bytes:18*MiB},
 {...WHOLE,version:'0.4.0',state:'broken',missing:['basalt-0.4.0.tar.gz'],bytes:19*MiB},
 {...WHOLE,version:'0.4.1',state:'partial',gap:'the copy does not say which Python packages the version takes',bytes:21*MiB},
 {unreadable:'/data/engines/versions/basalt/0.1.0.json',why:'not an object'},
 {unreadable:'/data/engines/versions/strata/v0.2.19.json',why:'not an object'}]});
await copies.load();
assert.deepEqual(copies.unreadableOf('basalt').map((one)=>one.version),['0.5.5','0.1.0'],'an inventory that does not read is its engine\'s by its folder');
assert.deepEqual(copies.othersOf('basalt','0.5.5').map((one)=>one.version),['0.3.2','0.4.0','0.4.1']);
html=view.html({id:'basalt'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="broken"')&&html.includes('data-t="engines-copy-mark" data-t-state="unreadable"')
  &&html.includes(say('enginesCopyUnreadable',{file:'/data/engines/versions/basalt/0.5.5.json',why:'pieces[1].sha256: not a SHA-256'})),
  'the pinned version\'s inventory does not read: said, with its file and why');
assert.ok(!html.includes(say('enginesCopyNone')),'negative: not «no copy is kept»');
assert.ok(html.includes(say('enginesCopyOthers')),'the copies of other versions, and that an install takes none of them');
assert.ok(html.includes('data-t="engines-copy-other" data-t-id="0.3.2" data-t-state="whole"><code>0.3.2</code> · 18 MiB <button'),'one whole, its size');
assert.ok(html.includes(`data-t="engines-copy-other" data-t-id="0.4.0" data-t-state="broken"><code>0.4.0</code> · 19 MiB · ${say('enginesCopyOtherBroken')}`),
  'one not whole, said');
assert.ok(html.includes(`data-t="engines-copy-other" data-t-id="0.4.1" data-t-state="partial"><code>0.4.1</code> · 21 MiB · ${say('enginesCopyOtherPartial')}`),
  'one without all of its wheels, said (#323)');
assert.ok(html.includes('data-engine-copy-act="delete" data-t="engines-copy-delete" data-engine-copy-id="basalt" data-engine-copy-version="0.3.2"'),
  'a copy of another version is deleted from here: nowhere else does it show');
assert.ok(html.includes('data-t="engines-copy-other" data-t-id="0.1.0" data-t-state="unreadable"')
  &&html.includes(say('enginesCopyUnreadable',{file:'/data/engines/versions/basalt/0.1.0.json',why:'not an object'})),
  'another version\'s inventory that does not read is said too');
assert.ok(!html.includes('data-engine-copy-version="0.1.0"'),'negative: and offered no deletion, which the controller refuses for what it cannot read');
assert.ok(!html.includes('v0.2.19'),'negative: another engine\'s inventory is not this one\'s');
assert.ok(!html.includes('data-engine-copy-act="check"'),'negative: a copy that does not read is not checked, it is saved again');
admin=false;assert.ok(!view.html({id:'basalt'}).includes('<button'),'negative: a viewer deletes no copy of another version');admin=true;

// ── None kept, a repository: the machine whose scout makes it.
answers['/api/engines/copies']=listed({copies:[]});
await copies.load();html=view.html({id:'strata-ds'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="none"')&&html.includes('data-t="engines-copy-mark" data-t-state="none"')
  &&html.includes(say('enginesCopyNone')),'none kept, said');
assert.ok(html.includes(say('enginesCopySave'))&&!html.includes('data-t="engines-copy-check"')&&!html.includes('data-t="engines-copy-delete"'),
  'saved; negative: nothing to check or delete');
assert.deepEqual(view.makers().map((machine)=>machine.hostId),['charlie','hotel'],'on line, of a scout that makes copies: not one too old, not one away');
assert.equal(view.maker('strata-ds','v0.2.13.1'),'hotel','the machine where the version stands comes first: its wheels go into the copy');
assert.ok(html.includes('data-t="engines-copy-host"')&&html.includes(`<option value="hotel" selected>${say('enginesCopyMachineInstalled',{name:'Hotel'})}</option>`),
  'a repository\'s copy is a machine\'s scout\'s to make: which, and why that one');
assert.ok(html.includes('<option value="charlie">Charlie</option>')&&!html.includes('value="proton"')&&!html.includes('value="sierra"'),
  'negative: a machine that cannot is not offered');
view.choose('strata-ds','charlie');
assert.equal(view.hostFor('strata-ds','v0.2.13.1'),'charlie','the person\'s choice holds, and the save names it');
assert.ok(view.html({id:'strata-ds'}).includes('<option value="charlie" selected>Charlie</option>'));
machines=MACHINES.filter((machine)=>machine.hostId==='hotel'||machine.hostId==='proton');
html=view.html({id:'strata-ds'});
assert.ok(html.includes('data-t="engines-copy-machine"')&&html.includes(say('enginesCopyMachine'))&&html.includes('>Hotel<')&&!html.includes('<select'),
  'one machine can make the copy: it is named, and a box of one choice is not drawn');
view.choose('strata-ds','');
machines=MACHINES.filter((machine)=>machine.hostId==='proton');
html=view.html({id:'strata-ds'});
assert.ok(html.includes('data-t="engines-copy-no-machine"')&&html.includes(say('enginesCopyNoMachine',{version:'2.60.0'})),
  'no machine can: said, with the scout a copy takes');
assert.ok(!html.includes('data-t="engines-copy-save"')&&!html.includes('<select'),'negative: and no save');
assert.equal(view.hostFor('strata-ds','v0.2.13.1'),null);
machines=MACHINES;

// ── Why none can be kept: the licence, the source, the store.
html=view.html({id:'closed'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="refused"')&&html.includes('data-t="engines-copy-refused" data-t-state="own"')
  &&html.includes(say('enginesCopyRefusedOwn',{id:'LicenseRef-Closed'})),'a licence that does not let a copy be kept: said, by its id');
assert.ok(!html.includes('data-t="engines-copy-save"'),'negative: no save');
html=view.html({id:'whisper'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="refused"')&&html.includes('data-t="engines-copy-refused" data-t-state="source"')
  &&html.includes(say('enginesCopyRefusedSource'))&&!html.includes('data-t="engines-copy-version"'),'a package that says no source: nothing to copy, no version');
assert.equal(view.html({id:'llama-server'}),'','negative: an engine the controller says nothing of has no block');
answers['/api/engines/copies']=listed({copies:[],store:{...STORE,usable:false,refused:{why:'missing',words:'not there'},usedBytes:0,freeBytes:null}});
await copies.load();html=view.html({id:'basalt'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="store"')&&html.includes('data-t="engines-copy-store" data-t-state="missing"')
  &&html.includes(say('enginesCopyStoreMissing',{root:'/data/engines'})),'a store that is not there: said, with its folder');
assert.ok(!html.includes('data-t="engines-copy-save"')&&!html.includes('data-t="engines-copy-usage"'),'negative: no save, no figures of a store that takes none');

// ── A save: the machine named, the job followed, its last lines, the copies read again when it ends.
answers['/api/engines/copies']=listed({copies:[]});
await copies.load();
asked.length=0;changed=0;
const SAVING={...IDLE,running:true,kind:'save',tag:'strata-ds@v0.2.13.1',startedAt:1700001000};
answers['/api/engines/copies/save']=async()=>({...SAVING});
let beats=0;
answers['/api/engines/copies/status']=async()=>{beats++;
 return beats===1?{...SAVING,lines:['1','2','3','4','5','6','7'],next:7}
  :{...SAVING,running:false,done:true,ok:true,finishedAt:1700001100,lines:['every piece of strata-ds@v0.2.13.1 is kept'],next:8};};
await copies.save('strata-ds','v0.2.13.1','hotel');
assert.deepEqual(asked[0],['/api/engines/copies/save','POST',{engine:'strata-ds',version:'v0.2.13.1',hostId:'hotel'}],'the save names the machine');
assert.equal(copies.running('strata-ds@v0.2.13.1'),true);assert.equal(clock.live(),1,'its job is followed');
assert.ok(changed>=2,'the block is drawn as the press goes and when it is taken');
html=view.html({id:'strata-ds'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="running"')&&html.includes('data-t="engines-copy-job" data-t-state="running"'));
assert.ok(/data-t="engines-copy-save"[^>]*disabled/.test(html),'negative: no second press while a job runs');
const elsewhere=view.html({id:'basalt'});
assert.ok(elsewhere.includes('data-t="engines-copy-job" data-t-state="other"')&&elsewhere.includes(say('enginesCopyOtherJob',{tag:'strata-ds@v0.2.13.1'})),
  'another engine\'s block says the job that runs');
await clock.timers[0]();
assert.deepEqual(asked.at(-1),['/api/engines/copies/status?since=0','GET',null],'its lines from the first');
assert.deepEqual(copies.lines,['2','3','4','5','6','7'],'its last lines kept');assert.equal(copies.next,7);
assert.ok(view.html({id:'strata-ds'}).includes(say('enginesCopySaving',{line:'7'})),'the last line said');
answers['/api/engines/copies']=listed({copies:[GIT],job:{...SAVING,running:false,done:true,ok:true,lines:[],next:8}});
await clock.timers[0]();
assert.deepEqual(asked.slice(-2).map(([path])=>path),['/api/engines/copies/status?since=7','/api/engines/copies'],'read on, then the copies again');
assert.equal(clock.live(),0,'a job that ended is followed no more');
html=view.html({id:'strata-ds'});
assert.ok(html.includes('data-t="engines-copy" data-t-state="whole"')&&!html.includes('data-t="engines-copy-job"'),'the copy kept; a job that went well says nothing more');
assert.ok(html.includes(`data-t="engines-copy-piece" data-t-id="fetch">${say('enginesCopyPieceFetch')} · <code>engine.tar.gz</code> · 445 MiB`),'a file beside the source');
assert.ok(html.includes(`data-t="engines-copy-piece" data-t-id="git">${say('enginesCopyPieceGit',{commit:'0123456789ab'})} · <code>source.tar.gz</code>`),
  'the snapshot of the repository, at its commit');
assert.ok(html.includes(`data-t="engines-copy-piece" data-t-id="wheels">${say('enginesCopyPieceWheelsUnsaid',{count:41})} · <code>wheels.tar.gz</code>`),
  'wheels of a Python not said: said so');
answers['/api/engines/copies']=listed({copies:[{...GIT,pieces:[WHEELS]}]});
await copies.load();
assert.ok(view.html({id:'strata-ds'}).includes(say('enginesCopyPieceWheels',{count:41,python:'3.12.3'})),'and of the Python said');

// ── A check refused, a job that failed, a removal; a page opened while a job runs.
asked.length=0;
answers['/api/engines/copies/check']=new Error('a copy job runs: the save of basalt@0.5.5');
await copies.check('strata-ds','v0.2.13.1');
assert.deepEqual(asked[0],['/api/engines/copies/check','POST',{engine:'strata-ds',version:'v0.2.13.1'}]);
assert.equal(copies.failure,'a copy job runs: the save of basalt@0.5.5');assert.equal(clock.live(),0,'negative: a refusal follows no job');
assert.equal(copies.acting,'','and holds no press');
assert.ok(view.html({id:'strata-ds'}).includes('data-t="engines-copy-failure"')&&view.html({id:'strata-ds'}).includes(esc(copies.failure)),
  'a refusal is said where the copy is drawn');
answers['/api/engines/copies']=listed({copies:[GIT],job:{...SAVING,kind:'check',running:false,done:true,ok:false,error:'strata-ds@v0.2.13.1 is not whole: git said no'}});
await copies.load();
html=view.html({id:'strata-ds'});
assert.ok(html.includes('data-t="engines-copy-job" data-t-state="failed"')&&html.includes(say('enginesCopyFailed',{error:'strata-ds@v0.2.13.1 is not whole: git said no'})),
  'a job that failed says why');
asked.length=0;
answers['/api/engines/copies/delete']=new Error('no copy of basalt@0.3.2');
await copies.remove('basalt','0.3.2');
assert.deepEqual(asked.map(([path,method,body])=>[path,method,body]),
  [['/api/engines/copies/delete','POST',{engine:'basalt',version:'0.3.2'}],['/api/engines/copies','GET',null]],'the removal, then the copies read again');
assert.equal(copies.failure,'no copy of basalt@0.3.2','a removal refused is said');
const opened=clocked();
const late=new EngineCopies({call,clock:opened});
answers['/api/engines/copies']=listed({job:{...IDLE,running:true,kind:'check',tag:'basalt@0.5.5',lines:[],next:3}});
await late.load();
assert.equal(opened.live(),1,'a page opened while a job runs follows it');
const lateView=new EngineCopyView({copies:late,admin:()=>true});
assert.ok(lateView.html({id:'basalt'}).includes('data-t="engines-copy" data-t-state="running"')&&lateView.html({id:'basalt'}).includes(say('enginesCopyChecking',{line:''})),
  'a check that runs, said as one');

// ── The card's tab carries the block; a group of the catalog has none.
const comments={count:()=>null,feedHtml:()=>'',pinnedHtml:()=>''};
const catalog={admin:()=>true,current:()=>null,count:()=>0,editor:()=>'',adding:false};
answers['/api/engines/copies']=listed();
await copies.load();
const card=new EngineCard({catalog,comments,copy:(row)=>view.html(row)});
const tab=card.machinesHtml({id:'basalt',registered:true});
assert.ok(tab.includes('<div data-engines-copy><div class="engines-card-copy" data-t="engines-copy" data-t-state="whole">'),
  'the tab «Machines and versions» carries the copy, in a place of its own its job redraws alone');
const group=card.machinesHtml({id:'cpu-threads'});
assert.ok(!group.includes('data-engines-copy')&&group.includes(say('enginesMachinesGroup')),'negative: a group of the catalog has no copy, and says it runs on none');
const down=new EngineCopies({call:async()=>{throw new Error('HTTP 502');},clock:clocked()});
await down.load();
const downCard=new EngineCard({catalog,comments,copy:(row)=>new EngineCopyView({copies:down}).html(row)});
assert.ok(downCard.machinesHtml({id:'basalt',registered:true}).includes('data-t="engines-copy" data-t-state="unknown"'),'copies not read are said on an engine');
const downGroup=downCard.machinesHtml({id:'cpu-threads'});
assert.ok(!downGroup.includes('data-engines-copy')&&downGroup.includes(say('enginesMachinesGroup')),
  'negative: and not on a group, which has no copy to read and still says it runs on none');

// ── The page: a deletion asks first, a viewer's press does nothing, a save names a machine only when its copy takes one.
const page=new EnginesPage({getElementById:()=>null,defaultView:{location:{search:''}}},call);
page.engines=[{id:'basalt',name:'Basalt',registered:true},{id:'strata-ds',name:'Strata · DeepSeek',registered:true}];
page.state='read';page.role='admin';
await page.copies.load();
const press=(act,id,version)=>({closest:(selector)=>selector==='[data-engine-copy-act]'
 ?{dataset:{engineCopyAct:act,engineCopyId:id,engineCopyVersion:version}}:null});
asked.length=0;confirmed=false;
assert.equal(await page.copyAct(press('delete','basalt','0.5.5')),true);
assert.equal(confirms.length,1,'a deletion asks first');
assert.equal(confirms[0][0],String(en.enginesCopyDeleteConfirm).replace('{engine}','Basalt').replace('{version}','0.5.5'),'which copy, by the engine\'s name');
assert.deepEqual(confirms[0][1],{danger:true,confirmLabel:en.enginesCopyDelete},'as a danger, under the button\'s own words');
assert.deepEqual(asked,[],'negative: not confirmed, nothing removed');
confirmed=true;answers['/api/engines/copies/delete']={ok:true};
await page.copyAct(press('delete','basalt','0.5.5'));
assert.deepEqual(asked[0],['/api/engines/copies/delete','POST',{engine:'basalt',version:'0.5.5'}],'confirmed: removed');
asked.length=0;answers['/api/engines/copies/save']=async()=>({...IDLE});
await page.copyAct(press('save','basalt','0.5.5'));
assert.deepEqual(asked[0],['/api/engines/copies/save','POST',{engine:'basalt',version:'0.5.5'}],'an archive\'s save names no machine');
answers['/api/engines/installed']={ok:true,machines:MACHINES,needs:{installs:'2.56.0',looks:'2.58.0',copies:'2.60.0'}};
await page.installed.load();
asked.length=0;
await page.copyAct(press('save','strata-ds','v0.2.13.1'));
assert.deepEqual(asked[0],['/api/engines/copies/save','POST',{engine:'strata-ds',version:'v0.2.13.1',hostId:'hotel'}],
  'a repository\'s names the machine chosen');
asked.length=0;
await page.copyAct(press('save','basalt','0.5.5'));
assert.deepEqual(asked[0],['/api/engines/copies/save','POST',{engine:'basalt',version:'0.5.5'}],'negative: an archive whose version stands nowhere names none');
page.role='viewer';asked.length=0;confirms.length=0;
assert.equal(await page.copyAct(press('delete','basalt','0.5.5')),false);
assert.deepEqual([asked.length,confirms.length],[0,0],'negative: a viewer\'s press asks nothing and removes nothing');
console.log('engine copies: the reading, the mark, the pieces, the other versions, the refusals, the machine, the job, the card and the confirm OK');
'''
        probe = ROOT / "scripts/.probe_engine_copies.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"}, capture_output=True, text=True, timeout=60)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(EngineCopiesPins().run())
