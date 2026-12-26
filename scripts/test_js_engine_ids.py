#!/usr/bin/env python3
"""The engine IDs of /engines (issue #649, step 2): their list, their form and their windows, on the real modules with a disposable fake DOM and
the answers of #648. The table itself is test_js_engine_ids_table.py's, over the whole page.

What is pinned:
  1. the list (EngineIds): read from `GET /api/engine-ids`; an answer that is not the controller's is a reading that failed, never an empty
     list; the order a drop gives is a whole permutation, written at once, and a refusal is kept and the list read again; a viewer moves
     nothing;
  2. the form (EngineIdChoices, EngineIdForm): the engines added to the caravan, the others after them only where they are asked for; the
     versions the package pins and the machines hold; an engine with no package versions has the version «none» and no rule to choose; the
     body a preview and a write take — a new ID with its name and the command to copy, a reassigned one with neither;
  3. the windows (EngineIdWindows): «＋ Engine ID» asks what moves before it writes; «Reassign…» says «Was → becomes», what the assemblies
     and commands do and the warning when the engine changes; a refusal is said in the window and the window stays; «Name…» saves and
     clears; «Delete» names the assemblies that hold an ID and offers no delete, else asks once;
  4. the drag (EngineIdsDrag): where a drop lands — before a row on its upper half, after it on the lower, last on the last row;
  5. the words: every key the block says is in all six languages, and the controller's refusals of engine ID writes are said in them.

Run: python3 scripts/test_js_engine_ids.py
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class EngineIdsPins:
    """Run the real classes with explicit IO answers and a small fake DOM."""

    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
const en=(await import('../static/js/i18n/en.js')).default;
const say=(key,vars={})=>String(en[key]??key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`);
globalThis.__stubReturns={'i18n.t':say,'i18n.errorWords':(error)=>String(error?.message||error),'dialogs.appConfirm':async()=>true};
const {EngineIds}=await import('../static/js/engine-ids.js');
const {EngineIdsDrag}=await import('../static/js/engine-ids-drag.js');
const {EngineIdChoices,EngineIdForm}=await import('../static/js/engine-id-form.js');
const {EngineIdWindows}=await import('../static/js/engine-id-windows.js');
const {AliasRefusal}=await import('../static/js/alias-refusal.js');
const settle=async(until)=>{for(let i=0;i<200&&!until();i++)await new Promise(r=>setImmediate(r));assert.ok(until(),'settled');};

// ── the data of #648
const row=(number,name,engine,version,resolved,assemblies,commands,missing=[])=>({number,name,engine,version,resolvedVersion:resolved,place:Number(number.slice(1)),assemblies,commands,missingMachines:missing});
let LIST=[
 row('E1','','llama','{package}','v1.1.0',6,14),
 row('E2','probe','llama','{exact}','b12854',0,0,[{hostId:'alpha',name:'Alpha'}]),
 row('E3','','basalt','{package}','0.5.5',1,5),
 row('E4','','ollama','{none}',null,0,0),
];
LIST[0].version={kind:'package'};LIST[1].version={kind:'exact',value:'b12854'};LIST[2].version={kind:'package'};LIST[3].version={kind:'none'};
const ENGINES=[
 {id:'llama',registered:true,package:'catalog',version:'v1.1.0',added:{from:'catalog'},name:'llama.cpp',versions:{from:'newer',newer:[{version:'b99999'}]}},
 {id:'basalt',registered:true,package:'catalog',version:'0.5.5',added:{from:'catalog'},name:'Basalt',versions:{from:'newer',newer:[{version:'0.6.0',installs:true}]}},
 {id:'ollama',registered:true,name:'Ollama',added:{from:'catalog'}},
 {id:'strata',registered:true,package:'catalog',version:'v0.2.19',added:false,name:'Strata'},
 {id:'group-x',registered:false,name:'A group of parameters'},
];
const FOLDERS={llama:[{version:'v1.1.0',state:'installed'},{version:'b12854',state:'installed'},{version:'b0001',state:'failed'}],basalt:[{version:'0.5.5',state:'installed'},{version:'0.6.0',state:'installed'}]};
const choices=new EngineIdChoices({engines:()=>ENGINES,folders:(id)=>FOLDERS[id]||[]});

// ═══ 1. the list
const calls=[];let refuse=null,previewAnswer=null,previewError=null,failRead=false;
const call=async(path,opts={})=>{
  calls.push([path,opts.body,opts.method||'GET']);
  if(path==='/api/engine-ids'){if(failRead)return {ok:true};return {ok:true,engineIds:LIST};}
  if(refuse&&path===refuse[0])throw Object.assign(new Error(refuse[1]),{status:refuse[2]||409,data:{error:refuse[1]}});
  if(path==='/api/engine-ids/preview'){if(previewError)throw previewError;return previewAnswer(opts.body);}
  if(path==='/api/engine-ids/put')return {ok:true,engineIds:LIST,engineId:{number:opts.body.number||'E5',rowId:'r-new'}};
  return {ok:true};
};
let admin=true,painted=0;
const ids=new EngineIds({call,admin:()=>admin,paint:()=>painted++});
assert.equal(ids.state,'asking');assert.equal(ids.known,false,'before the reading nothing is known');
await ids.load();
assert.equal(ids.state,'read');assert.equal(ids.rows.length,4);assert.ok(painted>=1,'drawn');
failRead=true;const bad=new EngineIds({call});await bad.load();failRead=false;
assert.equal(bad.state,'failed');assert.equal(bad.known,false,'negative: an answer with no list is a reading that failed, not an empty list');
assert.deepEqual(ids.order('E3','E2'),['E1','E3','E2','E4'],'E3 before E2');assert.deepEqual(ids.order('E1',null),['E2','E3','E4','E1'],'to the end');
calls.length=0;await ids.move('E3','E2');
assert.deepEqual(calls[0],['/api/engine-ids/order',{order:['E1','E3','E2','E4']},'POST']);assert.equal(calls[1][0],'/api/engine-ids','then the list read again');
calls.length=0;refuse=['/api/engine-ids/order','engine ids changed: reload before saving their order'];
const lost=await ids.move('E1','E3');
assert.equal(lost.done,false);assert.ok(ids.refused,'the refusal of the order is kept for the block');
assert.equal(calls.at(-1)[0],'/api/engine-ids','and the list read again — it changed meanwhile');
refuse=null;admin=false;calls.length=0;
assert.equal(ids.move('E1','E3'),false);assert.equal(calls.length,0,'negative: a viewer moves nothing');admin=true;
assert.equal(ids.move('E1','E1'),false,'negative: a row dropped on itself writes nothing');
await ids.write('remove',{number:'E4'},{});assert.equal(ids.refused,null,'a write a window asked is not kept by the block: the window says its own');

// ═══ 2. the form
assert.deepEqual(choices.list().map((one)=>one.id),['llama','basalt','ollama'],'only the engines added to the caravan: not a catalog engine not added, not a group');
assert.deepEqual(choices.list({all:true}).map((one)=>one.label),['llama.cpp','Basalt','Ollama',say('engineIdsNotAdded',{engine:'Strata'})],'a new ID may stand on an engine that is not added yet: after the others, and it says so (#760)');
assert.deepEqual(new EngineIdChoices({engines:()=>ENGINES,named:()=>[null,'','poly','basalt','poly']}).own(),['poly'],'an engine only the IDs name is offered once; one of the catalogue is not of these, and an ID may name none (#772)');
assert.deepEqual(choices.versions('llama'),['v1.1.0','b12854','b99999'],'the package\'s version first, then what a machine holds whole, then what the package names — never a failed install');
assert.deepEqual(choices.versions('ollama'),[],'an engine with no package versions has none to choose');
const fresh=EngineIdForm.fresh(choices,{engine:'basalt',exact:'0.6.0'});
assert.deepEqual(fresh.body(),{engine:'basalt',version:{kind:'exact',value:'0.6.0'}});
assert.deepEqual(EngineIdForm.fresh(choices,{engine:'basalt',exact:'9.9.9'}).version(),{kind:'package'},'a version no machine holds is not taken for exact');
const plain=EngineIdForm.fresh(choices,{});assert.equal(plain.engine,'llama','the first engine of the caravan when none is named');
plain.from='E1';plain.name=' prism ';
const {rowId:key,...making}=plain.body({making:true});assert.deepEqual(making,{engine:'llama',version:{kind:'package'},copyCommandsFrom:'E1',name:'prism'},'a new ID: its name trimmed and the command to copy');
assert.match(key,/^r-[0-9a-f]{16}$/,'and the key of the row that is to be made');assert.notEqual(plain.body({making:true}).rowId,key,'each write makes a row of its own');
assert.deepEqual([plain.body().name,plain.body().rowId],[undefined,undefined],'negative: a reassigned ID sends no name, and what is only looked at has no key');
const mine=EngineIdForm.of(LIST[1]);assert.deepEqual(mine.body(),{engine:'llama',version:{kind:'exact',value:'b12854'},number:'E2'},'a reassigned ID names its number and sends no copy');
mine.from='E1';assert.equal(mine.body().copyCommandsFrom,undefined,'negative: only a new ID copies commands (the controller refuses it for an old one)');
mine.pick(choices,'ollama');assert.deepEqual(mine.version(),{kind:'none'},'an engine with no package versions: the ID has no version');
assert.equal(mine.ready,true);
mine.pick(choices,'basalt');assert.equal(mine.kind,'package','back to an engine with versions: by package, no stale exact version of the other engine');

// ═══ 3. the windows
const dialogs=[];
const fakeDialog=()=>{const d={open:false,_html:'',listeners:{},_parts:{'[data-win-body]':{innerHTML:''},'[data-win-foot]':{innerHTML:''}},attrs:{},
  get innerHTML(){return this._html;},
  set innerHTML(v){this._html=String(v);const m=/<div class="alias-window-body" data-win-body>([\s\S]*)<\/div><footer data-win-foot>([\s\S]*)<\/footer>/.exec(this._html);
    this._parts['[data-win-body]'].innerHTML=m[1];this._parts['[data-win-foot]'].innerHTML=m[2];},
  setAttribute(k,v){this.attrs[k]=v;},addEventListener(n,f){this.listeners[n]=f;},showModal(){this.open=true;},close(){this.open=false;},remove(){this.removed=true;},
  querySelector(s){return this._parts[s]||null;},className:''};dialogs.push(d);return d;};
const doc={createElement:()=>fakeDialog(),body:{appendChild(){}},querySelectorAll:()=>dialogs.filter((d)=>!d.removed)};
const windows=new EngineIdWindows({doc,ids,choices});
// The words as a person reads them: how a name is kept apart in an Arabic sentence is test_js_engine_row.py's.
const body=()=>dialogs.at(-1)._parts['[data-win-body]'].innerHTML.replace(/<\/?bdi>/g,''), foot=()=>dialogs.at(-1)._parts['[data-win-foot]'].innerHTML;
const press=(attr)=>({closest:(s)=>s.includes(attr)?{}:null});
const field=(name,value)=>({dataset:{engineIdField:name},value});
const asked=[];
previewAnswer=(b)=>{asked.push(b);const was=LIST.find((r)=>r.number===b.number);
  return {ok:true,number:b.number||null,name:was?.name||null,engine:b.engine,version:b.version,resolvedVersion:b.version.kind==='exact'?b.version.value:b.engine==='basalt'?'0.5.5':'v1.1.0',
    engineChanged:!!was&&was.engine!==b.engine,versionChanged:true,warning:null,
    assemblies:was?.assemblies?[{cellId:'c8103',hostId:'sky',name:'Qwen3 235B'}]:[],commands:was?.commands?Array.from({length:was.commands},(_,i)=>({id:`u-${i}`,name:`a${i}`})):[],
    missingMachines:b.engine==='basalt'&&b.version.value==='0.6.0'?[{hostId:'alpha',name:'Alpha'}]:[]};};

// «＋ Engine ID»: what it would move is asked first, nothing is written
windows.openNew({engine:'basalt',exact:'0.6.0'});
await settle(()=>windows.seen);
assert.equal(dialogs.at(-1).attrs['data-t'],'engine-id-new');assert.ok(dialogs.at(-1).open);
assert.deepEqual(asked.at(-1),{engine:'basalt',version:{kind:'exact',value:'0.6.0'}},'the preview carries the form\'s engine and version');
assert.ok(body().includes('data-t="engine-id-moves" data-t-state="read"')&&body().includes(say('engineIdsMoveMissingNew',{machines:'Alpha'})),'the machines without the version are said before the write');
assert.ok(!calls.some(([p,b,m])=>m==='POST'&&p==='/api/engine-ids/put'),'negative: nothing written by opening it');
assert.ok(/<input[^>]*data-engine-id-field="name"/.test(body())&&body().includes('data-engine-id-field="from"')&&body().includes(say('engineIdsNumberNote')),'a new ID: the name, the command to start from, and that the caravan gives the number');
assert.ok(foot().includes('data-engine-id-write')&&!/data-engine-id-write[^>]* disabled/.test(foot()),'the button is on once what moves was read');
windows.formTyped({dataset:{engineIdField:'name'},value:'prism'});
windows.formChanged(field('from','E3'));
await settle(()=>windows.seen);
assert.ok(body().includes(say('engineIdsFromHint',{id:'E3',n:5})),'the command copied: how many aliases get it');
assert.ok(body().includes('value="prism"'),'the name typed stays when the window is drawn anew');
calls.length=0;await windows.write();
{const {rowId,...asked}=calls[0][1];assert.deepEqual([calls[0][0],asked,calls[0][2]],['/api/engine-ids/put',{engine:'basalt',version:{kind:'exact',value:'0.6.0'},copyCommandsFrom:'E3',name:'prism'},'POST'],'written with its name and the command to copy');}
assert.ok(dialogs.at(-1).removed,'the window closes when it was written');
// a refusal is said in the window and the window stays
windows.openNew({});await settle(()=>windows.seen);
refuse=['/api/engine-ids/put','engine id name "probe" already belongs to E2'];
await windows.write();
assert.ok(!dialogs.at(-1).removed&&body().includes(say('paramsRefuseEngineIdName',{number:'E2'})),'a refusal in the screen\'s words, the window stays');
refuse=null;
// a preview the controller refuses stops the write
previewError=Object.assign(new Error('unknown engine ghost'),{status:404,data:{error:'unknown engine ghost'}});
windows.formChanged(field('engine','ollama'));await settle(()=>windows.unread);
assert.ok(body().includes(say('paramsRefuseEngineIdEngine'))&&/data-engine-id-write[^>]* disabled/.test(foot()),'negative: a refused preview says why and the write is off');
previewError=null;
// an engine with no package versions: no rule to choose
windows.formChanged(field('engine','ollama'));await settle(()=>windows.seen);
assert.ok(body().includes('data-t="engine-id-version-none"')&&!body().includes('name="engine-id-kind"'),'an engine with no package versions: it is said, and no rule is offered');

// «Reassign…»: what moves, and the warning when the engine changes
windows.openReassign('E3',{exact:'0.6.0'});await settle(()=>windows.seen);
assert.equal(dialogs.at(-1).attrs['data-t'],'engine-id-reassign');
assert.ok(body().includes(say('engineIdsMoveWas'))&&body().includes('Basalt 0.5.5 by package')&&body().includes('Basalt 0.6.0 exact'),'«Was → becomes»');
assert.ok(body().includes(say('engineIdsMoveAssemblies',{n:1}))&&body().includes('c8103 (Qwen3 235B)')&&body().includes(say('engineIdsMoveAssembliesNote')),'the assemblies it reaches, and that running ones keep their version');
assert.ok(body().includes(say('engineIdsMoveCommands',{n:5})),'the commands');
assert.ok(!body().includes('data-engine-id-field="name"')&&!body().includes('data-engine-id-field="from"'),'negative: no name and no command to copy for an ID that exists');
assert.ok(!body().includes(say('engineIdsMoveWarn')),'negative: nothing to mind where the engine stays');
assert.ok(!body().includes(say('engineIdsMoveWarning',{id:'E3',old:'Basalt',engine:'Basalt'})),'negative: no warning where the engine stays');
windows.formChanged(field('engine','llama'));await settle(()=>windows.seen);
assert.ok(body().includes(say('engineIdsMoveWarn'))&&body().includes(say('engineIdsMoveWarning',{id:'E3',old:'Basalt',engine:'llama.cpp'})),'the engine changed: the commands of E3 were written for the old engine, said');
calls.length=0;await windows.write();
assert.deepEqual(calls[0],['/api/engine-ids/put',{engine:'llama',version:{kind:'package'},number:'E3'},'POST'],'written by its number, with no name');
const shown=dialogs.length;windows.openReassign('E9');assert.equal(dialogs.length,shown,'negative: a row that is gone meanwhile opens no window');

// the findings of the review: «exact» chosen on an ID by package holds a version; the select never shows what the form does not hold
windows.openReassign('E3');await settle(()=>windows.seen);
windows.formChanged({dataset:{engineIdField:'kind'},value:'exact'});
assert.equal(windows.form.exact,'0.5.5','«exact» on an ID by package: the version the select shows is the one the form holds');
await settle(()=>windows.seen);assert.ok(!/data-engine-id-write[^>]* disabled/.test(foot()),'and the write is on');
const orphan=new EngineIdForm({number:'E3',engine:'strata',kind:'exact',exact:'v9.9.9'});windows.form=orphan;
assert.ok(windows.engineOptions().includes('value="strata" selected')&&windows.versionHtml().includes('<option value="v9.9.9" selected>'),'an engine and a version the lists do not offer keep their own option');
windows.form=new EngineIdForm({number:'E9',engine:'',kind:'none'});
assert.ok(windows.engineOptions().includes('value="" selected'),'negative: a command-only ID shows «no engine», not the first engine');
const order=[];const racing=new EngineIds({call:()=>new Promise((r)=>order.push(r))});
const first=racing.load(),second=racing.load();order[1]({engineIds:[{number:'E1'}]});await second;order[0]({engineIds:[{number:'E1'},{number:'E2'}]});await first;
assert.equal(racing.rows.length,1,'negative: an older reading that ends last does not overwrite the newer');
dragStale:{const d=new EngineIdsDrag({doc:{addEventListener(){}},ids});d.number='E3';d.start({target:{closest:()=>null},dataTransfer:{}});assert.equal(d.number,'','a drag that is not a row\'s forgets the last row');}

// «Name…»
windows.openName('E2');
assert.equal(dialogs.at(-1).attrs['data-t'],'engine-id-name');assert.ok(body().includes('value="probe"')&&body().includes(say('engineIdsNameHint',{id:'E2'})));
windows.formTyped({dataset:{engineIdField:'name'},value:'  trial  '});
calls.length=0;windows.nameClicked(press('data-engine-id-name-save'));await settle(()=>calls.some(([p])=>p==='/api/engine-ids/put'));
assert.deepEqual(calls[0],['/api/engine-ids/put',{number:'E2',name:'trial'},'POST'],'saved: the number and the new name, trimmed');
await settle(()=>dialogs.at(-1).removed&&!ids.busy);
windows.openName('E2');calls.length=0;windows.nameClicked(press('data-engine-id-name-clear'));await settle(()=>calls.some(([p])=>p==='/api/engine-ids/put'));
assert.deepEqual(calls[0],['/api/engine-ids/put',{number:'E2',name:null},'POST'],'«Remove the name» sends null: the ID shows as its number');
await settle(()=>dialogs.at(-1).removed&&!ids.busy);
windows.openName('E2');refuse=['/api/engine-ids/put','engine id name "x" already belongs to E1'];windows.nameClicked(press('data-engine-id-name-save'));
await settle(()=>windows.refusal);assert.ok(body().includes(say('paramsRefuseEngineIdName',{number:'E1'}))&&!dialogs.at(-1).removed,'a name another ID has: said, the window stays');refuse=null;

// «Delete». Its question does not stand over another window, so the one before it is shut
const askDelete=(number)=>{windows.close();return windows.openDelete(number);};
previewAnswer=(b)=>({ok:true,assemblies:b.number==='E1'?[{cellId:'c8101',hostId:'sky',name:'Qwen3 chat'},{cellId:'c8102',hostId:'sky',name:'Qwen3-Coder'}]:[],commands:[],missingMachines:[],engine:null,version:{kind:'none'}});
await askDelete('E1');
assert.equal(dialogs.at(-1).attrs['data-t'],'engine-id-delete-held');
assert.ok(body().includes('<li>c8101 (Qwen3 chat)</li>')&&body().includes('<li>c8102 (Qwen3-Coder)</li>')&&body().includes(say('engineIdsHeldHead',{n:2})),'an ID assemblies take is not deleted: they are named');
assert.ok(dialogs.at(-1)._parts['[data-win-body]'].innerHTML.includes('<li><bdi>c8101 (Qwen3 chat)</bdi></li>'),'each kept apart: an Arabic sentence would carry the bracket to the other side');
assert.ok(!foot().includes('data-engine-id-delete-do'),'negative: and no «Delete» is offered');
const unreadPreview=previewAnswer;previewError=new Error('down');
await askDelete('E1');
assert.equal(dialogs.at(-1).attrs['data-t'],'engine-id-delete-held','negative: a preview that failed does not make an ID with 6 assemblies free — the count of the list stands');
assert.ok(body().includes(say('engineIdsHeldHead',{n:6})));previewError=null;previewAnswer=unreadPreview;
await askDelete('E4');
assert.equal(dialogs.at(-1).attrs['data-t'],'engine-id-delete');assert.ok(body().includes(say('engineIdsDeleteBody'))&&body().includes(say('engineIdsDeleteNumber',{id:'E4'})));
assert.ok(foot().includes('data-engine-id-delete-do'),'a free ID: one question');
const drawn=dialogs.length;await askDelete('E99');assert.equal(dialogs.length,drawn,'negative: no question of an ID the list has no more');await askDelete('E4');
calls.length=0;windows.deleteClicked(press('data-engine-id-delete-do'),LIST[3]);await settle(()=>calls.some(([p])=>p==='/api/engine-ids/remove'));
await settle(()=>dialogs.at(-1).removed&&!ids.busy);
assert.deepEqual(calls[0],['/api/engine-ids/remove',{number:'E4'},'POST'],'deleted by its number');
await askDelete('E2');
assert.equal(EngineIdWindows.cell({cellId:'c1',name:''}),'c1');assert.equal(EngineIdWindows.cell({cellId:'c1',name:'c1'}),'c1','negative: the same twice is said once');assert.equal(EngineIdWindows.cell({cellId:'',name:'Chat'}),'Chat');
refuse=['/api/engine-ids/remove','engine id E2 is used by assemblies: c1 (a), c2'];await windows.remove(LIST[1]);
assert.ok(body().includes(say('paramsRefuseEngineIdUsed',{where:'c1 (a), c2'}))&&!dialogs.at(-1).removed,'a refusal at the write itself (a start in between): the assemblies named, the window stays');refuse=null;

// ═══ 4. the drag
const drag=new EngineIdsDrag({doc:{addEventListener(){}},ids});
const rowEl=(number,next)=>({dataset:{engineIdDrop:number},nextElementSibling:next?{dataset:{engineIdDrop:next}}:null,getBoundingClientRect:()=>({top:100,height:40}),classList:{add(){},remove(){}}});
drag.number='E3';
assert.deepEqual(drag.place(rowEl('E2','E3'),110),{before:'E2',side:'before'},'the upper half: before that row');
assert.deepEqual(drag.place(rowEl('E2','E3'),130),null,'negative: the lower half of the row just above it: where it stands already');
assert.deepEqual(drag.place(rowEl('E1','E2'),130),{before:'E2',side:'after'},'the lower half: before the next row');
assert.deepEqual(drag.place(rowEl('E4',null),130),{before:'',side:'after'},'the lower half of the last row: to the end');
assert.equal(drag.place(rowEl('E3','E4'),110),null,'negative: a row on itself');

// ═══ 5. the words
const source=['engine-ids.js','engine-ids-view.js','engine-id-detail.js','engine-id-versions.js','engine-version-window.js','engine-version-need.js','engine-edit-window.js','engine-adding.js','engine-id-windows.js','engine-id-form.js','engine-ids-drag.js','alias-refusal.js']
  .map((f)=>fs.readFileSync(`static/js/${f}`,'utf8')).join('\n');
const langs={};for(const l of ['en','ru','zh','es','de','ar']) langs[l]=(await import(`../static/js/i18n/${l}.js`)).default;
const used=new Set([...source.matchAll(/\bt\(\s*"([A-Za-z.]+)"/g)].map((m)=>m[1]).filter((k)=>/^(engineIds|engineRow|engineVersion|engineEdit|paramsRefuseEngineId)/.test(k)));
for(const key of ['paramsRefuseEngineIdUsed','paramsRefuseEngineIdFolder','paramsRefuseEngineIdVersion','paramsRefuseEngineIdEngine','paramsRefuseEngineIdOrder','paramsRefuseEngineIdNameBad']) used.add(key);
assert.ok(used.size>60,'the block says a lot, and all of it is checked');
for(const key of used) for(const l of Object.keys(langs)) assert.ok(langs[l][key],`the key ${key} has words in ${l}`);
const answered=(raw)=>new AliasRefusal(Object.assign(new Error(raw),{status:409,data:{error:raw}}));
for(const [raw,key] of [['engine id E1 is used by assemblies: c1','paramsRefuseEngineIdUsed'],['exact version "b1" names no folder','paramsRefuseEngineIdFolder'],
  ['ollama has no package versions: version must be none','paramsRefuseEngineIdVersion'],['E7 runs from package versions: choose package or exact','paramsRefuseEngineIdVersion'],
  ['unknown engine ghost','paramsRefuseEngineIdEngine'],['engine ids changed: reload before saving their order','paramsRefuseEngineIdOrder'],
  ['engine id name must be 1–40 characters','paramsRefuseEngineIdNameBad'],['engine id list is full','paramsRefuseEngineIdFull']]) {
  assert.equal(answered(raw).words,say(key,key==='paramsRefuseEngineIdUsed'?{where:'c1'}:{}),`«${raw}» is said by ${key}`);
}
assert.equal(answered('something new').known,false,'negative: a sentence the page does not know is said by the general one');
console.log('engine ids: the list, the form, the windows, the drag and the words OK');
'''
        probe = ROOT / "scripts/.probe_engine_ids.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"}, capture_output=True, text=True, timeout=60)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(EngineIdsPins().run())
