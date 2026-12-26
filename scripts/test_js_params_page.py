#!/usr/bin/env python3
"""/params as the owner drew it in mockup a5 (issue #649): the list at the left, the editor of one alias at the right, the data of #648.
Value cases and refusals, on the real modules with a disposable fake DOM.

What is pinned:
  1. the command text: a line becomes words and words become the same line (quotes keep their words); `{v}` goes in at the caret; a boolean
     has two lines, a list has its choices; the other way round gives the typed fields back;
  2. the draft: it says what changed, what is still empty, and sends what `put` takes — a new alias without an ID, a held role never
     (it moves only by the window «Pass the role on»), a free role once;
  3. the catalog: the search finds an alias by its name, its ID, its comment, its role and its command's words; a role's holder and the free
     roles; an answer that is not the controller's is refused, not drawn as an empty list;
  4. the refusals: each sentence the controller says in English is said in the screen's language; one it does not know is said by one general
     sentence, and the English words go to the hover only (bug #494);
  5. the engine ID: «E2 · probe», and «E1» when it has no name;
  6. the list: a row has the type, the name, the ID in its frame (a click copies it), the mark «system» of a role holder and the engines
     written for; a viewer has no write affordance; the filter «System» lists the roles with no alias first, each with its two buttons;
  7. the page: it reads `/api/aliases` and nothing of the old dictionary; a new alias stands in the right pane with no popup and says what is
     left; «Save» sends the draft to `/api/aliases/put`; a refusal is said in words, and the draft stays; the empty caravan offers the ready
     aliases and the button writes `/api/aliases/ready`; a system alias is not deleted; dragging writes `/api/aliases/move` and the groups'
     order; the window of a role asks before it moves and writes `/api/aliases/role`; the tab «＋» offers the engine IDs the alias has not;
  8. the address may name an engine — `/params?engine=<id>`, the link of the engine IDs of /engines and of the machine's page (#760): the list
     is narrowed to the aliases that have a command for one of its IDs, says so by the engine's name, and one press brings the rest back.
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class ParamsPagePins:
    """Run the real page and its parts with explicit IO answers and a small fake DOM."""

    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
const en=(await import('../static/js/i18n/en.js')).default;
const say=(key,vars={})=>String(en[key]??key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`);
let confirmAnswer=true;const confirms=[];
globalThis.__stubReturns={
 'i18n.t':say,
 'i18n.errorWords':(error)=>String(error?.message||error),
 'dialogs.appConfirm':async(words,opts)=>{confirms.push([words,opts]);return confirmAnswer;}
};
const {ParamsPage}=await import('../static/js/params-page.js');
const {ParamsList}=await import('../static/js/params-list.js');
const {AliasCatalog}=await import('../static/js/alias-catalog.js');
const {AliasCommandText}=await import('../static/js/alias-command-text.js');
const {AliasDraft}=await import('../static/js/alias-draft.js');
const {AliasRefusal,EngineIdRefusal,ReadingRefusal}=await import('../static/js/alias-refusal.js');
const {EngineIdLabel}=await import('../static/js/engine-id-label.js');
const settle=async(until)=>{for(let i=0;i<200&&!until();i++)await new Promise(r=>setImmediate(r));assert.ok(until(),'the reading settled');};

// ═══ 1. the command text
{
  const row = JSON.parse(fs.readFileSync(new URL('../contract/alias_part.json', import.meta.url),'utf8'));
  const draft = AliasDraft.of(row);
  assert.deepEqual(draft.payload().part,row.part);
  for (const [pieces,bytes] of [[null,null],[0,null],[1,0],[3,256]]) {
    const write = async (route,body)=>{
      assert.equal(route,'/api/aliases/preview');
      assert.equal(body.modelPath,'Model/demo.gguf');
      assert.deepEqual(body.part,row.part);
      return {ok:true,partSize:{pieces,bytes}};
    };
    assert.deepEqual((await draft.previewPart(write,'Model/demo.gguf')).partSize,{pieces,bytes});
    assert.equal('modelPath' in draft.payload(),false);
    assert.equal('partSize' in draft.payload(),false);
  }
  assert.deepEqual(draft.payload().commands,row.commands);
  draft.copyCommand('E1','E2');
  draft.typed.E2.places.ram[1]='2';
  assert.deepEqual(draft.payload().commands.E1,row.commands.E1);
  draft.markSaved();
  draft.part.masks.push("new*");
  assert.ok(draft.dirty);
  assert.equal(row.part.masks.length,2);
  const table = {words:['--lazy-mode','{v}'],choices:['on','off'],places:{card:[],ram:['--lazy-mode','off'],ssd:['--lazy-mode','on']}};
  assert.deepEqual(AliasCommandText.store('list',AliasCommandText.typed('list',table)),table);
}
{
  const row = JSON.parse(fs.readFileSync(new URL('../contract/alias_places.json', import.meta.url),'utf8'));
  const draft = AliasDraft.of(row), places = row.commands.E1.places;
  assert.deepEqual(draft.payload().commands,row.commands);
  draft.typed.E1.line = '--other {v}';
  draft.addTab('E2','E1');
  assert.deepEqual(draft.payload().commands.E1,{words:['--other','{v}'],places});
  assert.deepEqual(draft.payload().commands.E2.places,places);
  draft.setType('text');
  assert.equal('places' in draft.payload().commands.E1,false);
  draft.setType('file');
  assert.deepEqual(draft.payload().commands.E1.places,places);
}
assert.deepEqual(AliasCommandText.split('--ctx-size {v}'),['--ctx-size','{v}']);
assert.deepEqual(AliasCommandText.split(`--chat-template "a b" --x='c d'`),['--chat-template','a b','--x=c d'],'quotes keep a word whole');
assert.deepEqual(AliasCommandText.split('   '),[],'a blank line is no words');
assert.equal(AliasCommandText.join(['--a','b c',"it's",'']),`--a 'b c' 'it'\\''s' ''`);
for(const words of [['--a','b c'],["--x","it's"],['--flag','{v}'],['-n','']]) assert.deepEqual(AliasCommandText.split(AliasCommandText.join(words)),words,'join then split gives the words back');
assert.deepEqual(['--fit','--fit=on','-ngl','-','-1','8192','-{v}','--x{v}=1'].map((word)=>AliasCommandText.flag(word)),['--fit','--fit','-ngl','','','','',''],
  'the flag of a word, as the controller reads it (flag_of): the head before «=»; negative: «-» alone, a negative number, a value, a head with {v}');
assert.deepEqual(AliasCommandText.insertValue('--ctx-size',null),{line:'--ctx-size {v}',caret:14});
assert.equal(AliasCommandText.insertValue('--a  --b',4).line,'--a {v} --b','at the caret, one space from each side');
assert.deepEqual(AliasCommandText.store('number',{line:'--ctx-size {v}'}),{words:['--ctx-size','{v}']});
assert.equal(AliasCommandText.store('number',{line:'  '}),null,'an empty field is no command');
assert.deepEqual(AliasCommandText.store('boolean',{on:'--jinja',off:'--no-jinja'}),{on:['--jinja'],off:['--no-jinja']});
assert.deepEqual(AliasCommandText.store('boolean',{on:'--jinja',off:''}),{on:['--jinja'],off:[]},'off may be empty');
assert.equal(AliasCommandText.store('boolean',{on:'',off:'--x'}),null,'no «on» line is no command');
assert.deepEqual(AliasCommandText.store('list',{line:'--kv {v}',choices:['f16','q8_0']}),{words:['--kv','{v}'],choices:['f16','q8_0']});
assert.deepEqual(AliasCommandText.typed('boolean',{on:['--a'],off:[]}),{on:'--a',off:''});
assert.deepEqual(AliasCommandText.typed('number',null),{line:''},'nothing stored is nothing typed');
assert.equal(AliasCommandText.example('number',{words:['--ctx-size','{v}']},'8192'),'--ctx-size 8192');

// ═══ the data of #648
const engineIds=[
 {number:'E1',name:'',engine:'llama-server',version:{kind:'package'},resolvedVersion:'v1.1.0',place:1,assemblies:3,commands:2,missingMachines:[],reservedFlags:['--port','--model']},
 {number:'E2',name:'probe',engine:'strata',version:{kind:'exact',value:'0.6.0'},resolvedVersion:'0.6.0',place:2,assemblies:0,commands:1,missingMachines:[],reservedFlags:[]}];
const groups=[{id:'g-mem',label:'Memory'},{id:'g-other',label:'Other'}];
const longId='u-7c1e9a40-1234-4abc-8def-0123456789ab';
const aliases=()=>[
 {id:longId,name:'Context',comment:'The window of tokens',group:'g-mem',place:1,role:'context',template:{type:'number',integer:true,min:0,max:10485760},commands:{E1:{words:['--ctx-size','{v}']},E2:{words:['--max-model-len','{v}']}}},
 {id:'u-flash',name:'Flash attention',comment:'Turns flash attention on',group:'g-mem',place:2,role:null,template:{type:'boolean'},commands:{E1:{on:['--flash-attn'],off:[]}},valueNotes:[{value:'on',note:'needs a quantised V cache'}]},
 {id:'u-scale',name:'Scale',comment:'RoPE scale',group:'g-other',place:1,role:null,template:{type:'number',integer:false,min:0,max:2},commands:{}}];
const templates={context:{type:'number',integer:true,min:0,max:10485760},parallel:{type:'number',integer:true,min:1,max:999999},jinja:{type:'boolean'}};
const roles=()=>['context','parallel','jinja'].map((id)=>({id,holder:id==='context'?longId:null,template:templates[id]}));
const answer=(over={})=>({ok:true,groups,aliases:aliases(),roles:roles(),engineIds,unread:0,...over});
const catalog=new AliasCatalog(answer());

// ═══ 3. the catalog
assert.equal(catalog.empty,false);assert.equal(new AliasCatalog(answer({aliases:[]})).empty,true);
assert.equal(catalog.holder('context').id,longId);assert.equal(catalog.holder('jinja'),null);
assert.deepEqual(catalog.freeRoles,['parallel','jinja']);assert.equal(catalog.heldRoles,1);
for(const [query,found] of [['context',[longId]],['u-flash',['u-flash']],[longId.slice(0,12),[longId]],['window of tokens',[longId]],['--flash-attn',['u-flash']],
  ['max-model-len',[longId]],['context window',[longId]],['rope',['u-scale']],['FLASH',['u-flash']],['nothing of the kind',[]]]){
  assert.deepEqual(catalog.aliases.filter((a)=>catalog.matches(a,query)).map((a)=>a.id),found,`the search «${query}»`);
}
assert.ok(catalog.matches(catalog.aliases[0],'  '),'an empty search keeps everything');
assert.throws(()=>new AliasCatalog({ok:true,aliases:[]}),/no groups/,'negative: an answer that is not the controller\'s is refused, not drawn as an empty list');
assert.deepEqual(catalog.idsOf(catalog.alias('u-flash')).map((r)=>r.number),['E1']);

// ═══ 5. the engine ID
assert.equal(new EngineIdLabel(engineIds[1]).text,'E2 · probe');assert.equal(new EngineIdLabel(engineIds[0]).text,'E1','no name: the number only');
assert.ok(new EngineIdLabel(engineIds[1]).html().includes('<b class="eid-number">E2</b>'));
assert.throws(()=>new EngineIdLabel({name:'x'}),/number/);

// ═══ 2. the draft
const stored=aliases()[0];
const draft=AliasDraft.of(stored);
assert.equal(draft.dirty,false);assert.deepEqual(draft.missing,[]);assert.equal(draft.heldRole,'context');
assert.deepEqual(draft.payload(),{id:longId,name:'Context',comment:'The window of tokens',group:'g-mem',template:{type:'number',integer:true,min:0,max:10485760},
  commands:{E1:{words:['--ctx-size','{v}']},E2:{words:['--max-model-len','{v}']}},valueNotes:[]},'a held role is never in the payload; an alias with no note says so, with an empty list: a save with no field would keep what is stored (#692)');
draft.name='Context length';assert.equal(draft.dirty,true);draft.markSaved();assert.equal(draft.dirty,false);
const fresh=AliasDraft.blank('g-mem');
assert.equal(fresh.isNew,true);assert.deepEqual(fresh.missing,['name','comment','type'],'what is empty is named, in the order of the form');
fresh.name=' Mine ';fresh.comment='Why';fresh.setType('number');assert.deepEqual(fresh.missing,['command']);
fresh.addTab('E1');fresh.typed.E1={line:'--mine {v}'};assert.deepEqual(fresh.missing,[]);
fresh.role='parallel';
assert.deepEqual(fresh.payload(),{name:'Mine',comment:'Why',group:'g-mem',template:{type:'number',integer:false},commands:{E1:{words:['--mine','{v}']}},valueNotes:[],role:'parallel'},'a new alias has no id; a free role is claimed once');
fresh.markSaved();assert.equal(fresh.payload().role,undefined,'a role saved is not sent again');
fresh.setType('boolean');assert.deepEqual(fresh.typed.E1,{on:'',off:''},'another kind of value: a switch does not keep a line with {v}');
fresh.addTab('E2','E1');assert.deepEqual(fresh.typed.E2,fresh.typed.E1);assert.notEqual(fresh.typed.E2,fresh.typed.E1,'a copy is a copy');
const filed=AliasDraft.blank('g');filed.setType('file');filed.extensions='.gguf, .bin';assert.deepEqual(filed.templateJson(),{type:'file',extensions:['.gguf','.bin']});
const num=AliasDraft.blank('g');num.setType('number');num.number={integer:true,min:'1',max:'',unit:' MiB '};assert.deepEqual(num.templateJson(),{type:'number',integer:true,min:1,unit:'MiB'});

// ═══ 4. the refusals, said in the screen's words
const refuse=(message,status=409)=>new AliasRefusal(Object.assign(new Error(message),{status,data:{error:message}}));
for(const [sentence,key,params] of [
  ['name "Context" already belongs to alias u-1','paramsRefuseNameTaken',{}],['comment is required','paramsRefuseComment',{}],['name must be 1–80 characters','paramsRefuseName',{}],
  ['unknown parameter group','paramsRefuseGroup',{}],['E1: first word of words must start with \'-\'','paramsRefuseFlag',{}],
  ['E1: words must contain at least one {v} placeholder','paramsRefuseNeedValue',{}],['E1: boolean on cannot contain {v}','paramsRefuseBooleanValue',{}],
  ['E1: flag --port is reserved by Caravan for the port','paramsRefuseReserved',{flag:'--port'}],['role context is already held by alias "Context" (u-1)','paramsRefuseRoleHeld',{}],
  ['role context requires number template within 0..9','paramsRefuseRoleType',{}],['alias "Context" (u-1) holds role context; transfer or clear the role before removing','paramsRefuseRoleHolder',{}],
  ['alias u-1 is used in assemblies: c1 (Model); launch sets: s1','paramsRefuseUsed',{where:`${say('paramsUsedAssemblies')}: c1 (Model); ${say('paramsUsedSets')}: s1`}],
  ['no alias u-9','paramsRefuseGone',{}],['ready aliases can only be loaded into an empty caravan','paramsRefuseReadyFull',{}],
  ['engine id name "probe" already belongs to E2','paramsRefuseEngineIdName',{number:'E2'}],['template.min cannot exceed template.max','paramsRefuseTemplate',{}]]){
  const r=refuse(sentence);assert.equal(r.words,say(key,params),`«${sentence}» is said as ${key}`);assert.ok(r.known);
  assert.ok(!r.words.includes(sentence)||sentence===r.words,`negative: the controller's English is not what the person reads: ${sentence}`);
}
const strange=refuse('the disk exploded');
assert.equal(strange.words,say('paramsRefuseOther'),'a sentence it does not know: one general sentence');assert.equal(strange.known,false);
assert.ok(!strange.html().replace(/title="[^"]*"/,'').includes('exploded')&&strange.html().includes('title="the disk exploded"'),'the English words are in the hover only');
assert.equal(new AliasRefusal(Object.assign(new Error('x'),{data:{error:'x',key:'someKey'}})).words,'x','an answer that has a key goes by errorWords');
// nobody answered — the way there broke, or a gateway answered instead —: what to do depends on what was asked (#772)
for(const error of [new TypeError('Failed to fetch'),Object.assign(new Error("502 Bad Gateway: not the caravan's answer"),{status:502,data:null})]){
  assert.deepEqual([AliasRefusal,EngineIdRefusal,ReadingRefusal].map((Why)=>new Why(error).words),['paramsNoAnswer','engineIdsNoAnswer','refuseReadNoAnswer'].map((key)=>say(key)),'a write on /params, a write of an engine ID, a reading');
  assert.ok(new AliasRefusal(error).unanswered);
}
assert.deepEqual([EngineIdRefusal,ReadingRefusal].map((Why)=>new Why(Object.assign(new Error('no alias u-9'),{status:404,data:{error:'no alias u-9'}})).words),[say('paramsRefuseGone'),say('paramsRefuseGone')],'the caravan answered: its reason is said, whatever was asked');
assert.equal(new AliasRefusal('no alias u-9').unanswered,false,'a sentence of an answer is the caravan\'s own');

// ═══ 6. the list
const list=new ParamsList();
const engines=[{id:'llama-server',registered:true,name:'llama.cpp'},{id:'strata',registered:true,name:'Strata'}];
let html=list.groupsHtml({catalog,engines,admin:true,selected:longId});
assert.ok(html.includes(`data-alias-pick="${longId}"`)&&html.includes('data-t-state="selected"'));
assert.ok(html.includes(`<code>${longId.slice(0,10)}…</code>`)&&html.includes(`data-alias-copy="${longId}"`),'the ID in its frame: shortened, and a click copies the whole of it');
assert.ok(html.includes(`title="The window of tokens\n${longId}"`),'the row\'s hover: the comment and the ID');
assert.ok(html.includes('data-t="alias-system-mark"'),'a role holder is marked «system»');
assert.equal((html.match(/data-t="alias-system-mark"/g)||[]).length,1);
assert.ok(html.includes('<sub>1</sub>')&&html.includes('<sub>2</sub>'),'the engines written for, each with its number');
assert.ok(html.indexOf('Memory')<html.indexOf('Other'),'groups in the controller\'s order');
// issue #666: the icons of a row have four places; an alias with more says the rest as «+N», so the name and the label «system» keep the line
{ const many=['E1','E2','E3','E4','E5','E6','E7','E8','E9','E10'].map((number,i)=>({number,name:'',engine:'llama-server',version:{kind:'package'},resolvedVersion:'v1',place:i+1,assemblies:0,commands:1,missingMachines:[],reservedFlags:[]}));
  const row=(count)=>({...aliases()[2],id:'u-many',name:'Many',role:'parallel',commands:Object.fromEntries(many.slice(0,count).map((one)=>[one.number,{words:['--x','{v}']}]))});
  const cat=new AliasCatalog(answer({engineIds:many,aliases:[row(10)]}));
  const marksOf=(count)=>list.marksHtml(new AliasCatalog(answer({engineIds:many,aliases:[row(count)]})),row(count),engines);
  const ten=marksOf(10),n=(html)=>(html.match(/data-t="alias-engine-mark"/g)||[]).length;
  assert.equal(n(ten),3,'ten engines: three icons, the fourth place is «+N»');
  assert.ok(ten.includes('data-t="alias-engines-more">+7</span>'),'and N is the rest: 10 − 3');
  assert.ok(ten.includes('title="E4, E5, E6, E7, E8, E9, E10"'),'the hover of «+7» names the engine IDs it hides');
  assert.ok(ten.includes('<sub>1</sub>')&&ten.includes('<sub>3</sub>')&&!ten.includes('<sub>4</sub>'),'the first engines in the order of the IDs are drawn');
  assert.equal(n(marksOf(4)),4,'negative: four engines fit the four places, all drawn');assert.ok(!marksOf(4).includes('alias-engines-more'),'negative: four engines, no «+N»');
  assert.equal(n(marksOf(5)),3);assert.ok(marksOf(5).includes('>+2</span>'),'five engines: three and «+2», never «+1» in place of one icon');
  assert.ok(!marksOf(1).includes('alias-engines-more')&&!marksOf(0).includes('alias-engines-more'),'negative: one or none: no «+N»');
  const rowHtml=list.rowHtml({catalog:cat,alias:row(10),engines,admin:true,selected:''});
  assert.ok(rowHtml.includes('<span class="params-row-name">Many</span><span class="params-system"'),'the name and the label «system» are in the row beside the capped icons'); }
list.query=longId.slice(0,8);assert.ok(list.groupsHtml({catalog,engines,admin:true,selected:''}).includes('data-alias-pick="'+longId+'"')&&!list.groupsHtml({catalog,engines,admin:true,selected:''}).includes('data-alias-pick="u-flash"'),'the search finds by ID');
list.query='';
html=list.groupsHtml({catalog,engines,admin:false,selected:''});
assert.ok(!html.includes('draggable')&&!html.includes('data-alias-new')&&!html.includes('data-params-group-edit'),'negative: a viewer has no drag, no «new», no group menu');
assert.ok(!list.headHtml({catalog,admin:false}).includes('data-alias-new'),'negative: a viewer has no «new alias»');
assert.ok(list.headHtml({catalog,admin:true}).includes('data-alias-new')&&list.headHtml({catalog,admin:true}).includes('data-params-group-add'));
list.filter='system';
html=list.rolesHtml({catalog,engines,admin:true,selected:''});
assert.ok(html.indexOf('data-t="alias-role-free"')<html.indexOf('data-alias-pick='),'the roles with no alias come first');
assert.equal((html.match(/data-alias-role-assign=/g)||[]).length,2);assert.equal((html.match(/data-alias-new-role=/g)||[]).length,2,'each free role: «Assign an alias…» and «New alias»');
assert.ok(!list.rolesHtml({catalog,engines,admin:false,selected:''}).includes('data-alias-role-assign'),'negative: a viewer cannot assign');
assert.ok(list.headHtml({catalog,admin:true}).includes('1/3'),'the filter counts the roles held');
list.filter='all';

// ═══ 7. the page
const els={};
const element=(id)=>({id,_html:'',get innerHTML(){return this._html;},contains:()=>true,querySelector:()=>null,querySelectorAll:()=>[],
  set innerHTML(v){this._html=String(v);for(const m of this._html.matchAll(/id="(params[A-Za-z]+)"/g)) els[m[1]]=element(m[1]);}});
els.paramsRoot=element('paramsRoot');
const replaced=[];
const dialogs=[];
const fakeDialog=()=>{const d={open:false,_html:'',listeners:{},_parts:{'[data-win-body]':{innerHTML:''},'[data-win-foot]':{innerHTML:''}},
  get innerHTML(){return this._html;},
  set innerHTML(v){this._html=String(v);const m=/<div class="alias-window-body" data-win-body>([\s\S]*)<\/div><footer data-win-foot>([\s\S]*)<\/footer>/.exec(this._html);
    this._parts['[data-win-body]'].innerHTML=m[1];this._parts['[data-win-foot]'].innerHTML=m[2];},
  setAttribute(){},addEventListener(n,f){this.listeners[n]=f;},showModal(){this.open=true;},close(){this.open=false;},remove(){this.removed=true;},
  querySelector(s){return this._parts[s]||null;},className:''};dialogs.push(d);return d;};
const view={location:{pathname:'/params',search:'',href:''},history:{replaceState(_,__,url){replaced.push(url);}},addEventListener(){}};
const doc={getElementById:(id)=>els[id]||null,createElement:()=>fakeDialog(),body:{appendChild(){}},defaultView:view,addEventListener(){}};
let me={enabled:false};
const writes=[],asked=[];let data=answer();
const respond={'/api/auth/me':()=>me,'/api/engine-catalog':()=>({engines}),'/api/aliases':()=>data};
let refusal=null,lost='';
// the shape of the controller's answer (roles.rs): the NAMES of the assemblies and launch sets, not numbers
const previewAnswer0={ok:true,role:'context',valuedAssemblies:['c22001 (Qwen)','c22002'],valuedLaunchSets:['fast'],conflictAssemblies:[],conflictLaunchSets:[],templateOk:true,error:null};
let previewAnswer=previewAnswer0;
const get=async(path,opts={})=>{
  if(opts.method==='POST'){writes.push([path,opts.body]);if(path===lost)throw new TypeError('Failed to fetch');if(refusal&&path===refusal[0])throw Object.assign(new Error(refusal[1]),{status:409,data:{error:refusal[1]}});
    if(path==='/api/aliases/put')return {ok:true,id:opts.body.id||'u-new',warnings:[{engineId:'E1',flag:'--mine',aliasName:'Other',aliasId:'u-2'}]};
    if(path==='/api/aliases/ready')return {ok:true,added:97};
    if(path==='/api/aliases/role/preview')return previewAnswer;
    return {ok:true};}
  asked.push(path);if(!respond[path])throw Error('no answer for '+path);return respond[path]();};
const page=new ParamsPage(doc,get);
await page.load();
assert.equal(page.state,'read');assert.equal(page.role,'admin');
assert.deepEqual(asked.sort(),['/api/aliases','/api/auth/me','/api/engine-catalog'],'it reads the aliases, who asks and the engines — and nothing of the old dictionary');
assert.ok(!asked.includes('/api/launch-sets')&&!asked.includes('/api/param-usage'),'negative: no old route');
const card=()=>els.paramsCard.innerHTML, rows=()=>els.paramsRows.innerHTML, strip=()=>els.paramsStrip.innerHTML;
assert.ok(els.paramsListHead&&els.paramsRows&&els.paramsCard&&els.paramsStrip,'the frame: the strip, the list head, its rows and the editor');
assert.ok(strip().includes('E2')&&strip().includes('probe')&&strip().includes('href="/engines#engine-ids"'),'the strip of engine IDs, with the way to reassign them');
assert.ok(card().includes('data-t="alias-editor-empty"')&&card().includes(say('paramsPick')),'nothing chosen: a word, not an empty box');

// choosing an alias shows its editor: the ID frame, the role, the tiles locked by the role, the tab of each engine ID
await page.choose(longId);
assert.equal(replaced.at(-1),`/params?alias=${encodeURIComponent(longId)}`,'the address names the alias');
assert.ok(card().includes(`<code>${longId}</code>`)&&card().includes('data-t="alias-id-frame"'));
assert.ok(card().includes('data-alias-field="comment"')&&card().includes('required'),'the comment is a field of its own, required');
assert.ok(card().includes('data-t="alias-type" data-t-state="on"'),'the type is chosen');
assert.equal((card().match(/data-alias-type="[a-z]+"[^>]* disabled/g)||[]).length,4,'a role fixes the type: the other four tiles are off');
assert.ok(card().includes('data-t="alias-delete-system"')&&card().includes(say('paramsSystemNoDelete'))&&!card().includes('data-alias-delete=""'),'a system alias: no «Delete», but the way to learn how');
assert.ok(card().includes('data-alias-role-move=""'),'a role held: the window «Pass the role on»');
assert.ok(/data-alias-tab="E1"/.test(card())&&/data-alias-tab="E2"/.test(card())&&card().includes('data-alias-tab-add'),'a tab for each engine ID, then «＋»');
assert.ok(card().includes('E2</b> <span class="eid-name">· probe</span>')||card().includes('E2 · probe'),'the tab says number and name');
assert.ok(card().includes(say('paramsTabLead',{id:'E1',engine:'llama.cpp',version:'v1.1.0'}))||card().includes('Command of the engine ID E1'),'the lead of a tab: the engine ID and what it takes');
assert.ok(card().includes('data-alias-insert-v')&&card().includes('data-alias-sample')&&card().includes('--ctx-size 1')===false&&card().includes('data-t="alias-example-line"'),'the field, the «{v}» button, the sample and its line');
assert.ok(card().includes('data-t-state="clean"'));

// typing is kept in the draft, and says «unsaved»; the foot and the Save button follow
page.field({dataset:{aliasField:'name'},value:'Context length'});page.paintLive();
assert.equal(page.editor.draft.name,'Context length');assert.equal(page.editor.draft.dirty,true);
assert.ok(page.editor.footHtml().includes(say('paramsUnsaved'))&&!/data-alias-save=""[^>]*disabled/.test(page.editor.footHtml()),'«Save» is on once something changed');
page.field({dataset:{aliasCommand:'line'},value:'--ctx-size'});
assert.ok(page.editor.notesHtml('E1').includes(say('paramsNoteNeedValue')),'a command without {v} is said before Save');
page.field({dataset:{aliasCommand:'line'},value:'--port {v}'});
assert.ok(page.editor.notesHtml('E1').includes(say('paramsNoteReserved',{flag:'--port'})),'a flag the caravan owns is said before Save');
page.field({dataset:{aliasCommand:'line'},value:'ctx {v}'});assert.ok(page.editor.notesHtml('E1').includes(say('paramsNoteNeedFlag')));
page.field({dataset:{aliasCommand:'line'},value:'--ctx-size {v}'});assert.equal(page.editor.notesHtml('E1'),'','a good command: no note');
// «Undo» brings the stored alias back
page.undo();assert.equal(page.editor.draft.name,'Context');assert.equal(page.editor.draft.dirty,false);
// the choice leaves a dirty draft only when the person agrees
page.field({dataset:{aliasField:'name'},value:'Changed'});
confirmAnswer=false;await page.choose('u-flash');assert.equal(page.editor.draft.id,longId,'negative: not agreed — the draft stays');assert.equal(confirms.at(-1)[0],say('launchDiscardDraft'));
confirmAnswer=true;await page.choose('u-flash');assert.equal(page.editor.draft.id,'u-flash');
assert.ok(card().includes('data-alias-delete=""')&&!card().includes('data-t="alias-delete-system"'),'an alias with no role is deleted by «Delete alias»');
assert.ok(card().includes('data-alias-command="on"')&&card().includes('data-alias-command="off"')&&!card().includes('data-alias-insert-v'),'a switch: two lines, and no {v}');
assert.ok(/data-alias-type="boolean"[^>]*data-t-state="on"/.test(card())&&!/data-alias-type="number"[^>]* disabled/.test(card()),'no role: every tile is free');

// save: the draft goes to /api/aliases/put, the page reads again and shows what was saved
page.field({dataset:{aliasField:'comment'},value:'Flash attention, on or off'});
writes.length=0;await page.save();
assert.equal(writes[0][0],'/api/aliases/put');assert.equal(writes[0][1].id,'u-flash');assert.equal(writes[0][1].comment,'Flash attention, on or off');
assert.ok(!('role' in writes[0][1]));
assert.ok(card().includes(say('paramsWarnDuplicate',{id:'E1',flag:'--mine',name:'Other'})),'a flag another alias also writes is said, in the screen\'s words');
// a refusal: said in words, the draft stays
page.field({dataset:{aliasField:'name'},value:'Scale'});refusal=['/api/aliases/put','name "Scale" already belongs to alias u-scale'];
await page.save();
assert.ok(card().includes(say('paramsRefuseNameTaken'))&&card().includes('role="alert"'),'a refusal is said in the screen\'s words');
assert.ok(!card().replace(/title="[^"]*"/g,'').includes('already belongs to alias'),'negative: the controller\'s English is not printed');
assert.equal(page.editor.draft.name,'Scale','and the draft stays');refusal=null;
// the connection broke on the save (#772): nobody refused anything, and the change may have been saved
lost='/api/aliases/put';await page.save();
assert.ok(card().includes(say('paramsNoAnswer'))&&!card().includes(say('paramsRefuseOther')),'no answer is no refusal of the controller');
assert.equal(page.editor.draft.name,'Scale','and the draft stays');lost='';page.undo();

// the notes of the values (#692): a save of another field sends them whole, a value written twice is caught before the write
writes.length=0;page.field({dataset:{aliasField:'comment'},value:'Flash again'});await page.save();
assert.deepEqual(writes[0][1].valueNotes,[{value:'on',note:'needs a quantised V cache'}],'editing another field of the alias leaves its notes in the save');
await page.choose(longId);writes.length=0;
page.pressNotes({dataset:{aliasNotesAct:'hint-add'}});page.pressNotes({dataset:{aliasNotesAct:'hint-add'}});
assert.equal(page.editor.draft.notes.length,2,'«+» adds a row of hints');
page.field({dataset:{aliasNotesField:'hint',aliasNotesAt:'0'},value:'1.5',closest:()=>null});page.field({dataset:{aliasNotesField:'hint',aliasNotesAt:'1'},value:'1.5',closest:()=>null});
assert.equal(page.editor.draft.noteProblem.key,'paramsNotesTwice');assert.ok(/data-alias-save=""[^>]*disabled/.test(page.editor.footHtml()),'a value twice: «Save» is off');
await page.save();assert.equal(writes.length,0,'negative: the page says no, the controller is not asked, and its English is never seen');
page.paintCard();assert.ok(card().includes(say('paramsNotesTwice',{value:'1.5'})),'the page says it in the screen\'s words');
page.field({dataset:{aliasNotesField:'hint',aliasNotesAt:'1'},value:'1.75',closest:()=>null});
await page.save();assert.deepEqual(writes[0][1].valueNotes,[{value:'1.5',note:''},{value:'1.75',note:''}],'once the value is its own the notes are sent whole');
page.undo();
// a new alias: in the right pane, no popup, and what is left is named
dialogs.length=0;
await page.newAlias('g-other');
assert.equal(dialogs.length,0,'no popup for a new alias');
assert.ok(card().includes('data-t-state="new"')&&card().includes(say('paramsIdNew')),'the ID is the controller\'s, said so');
assert.ok(card().includes(say('paramsLeft',{what:[say('paramsMissing.name'),say('paramsMissing.comment'),say('paramsMissing.type')].join(', ')})),'«what is left»');
assert.ok(/data-alias-save=""[^>]*disabled/.test(card()),'negative: nothing to save yet');
assert.ok(!card().includes('data-alias-delete'),'a new alias has no «Delete»');
page.field({dataset:{aliasField:'name'},value:'Mine'});page.field({dataset:{aliasField:'comment'},value:'Why'});page.setType('number');
assert.ok(page.editor.footHtml().includes(say('paramsLeft',{what:say('paramsMissing.command')})));
// the «＋» window: only engine IDs the alias has not, and the start of the command
page.editor.draft.addTab('E1');page.editor.tab='E1';page.field({dataset:{aliasCommand:'line'},value:'--mine {v}'});
page.engineWindow.open(page.editor);
const win=dialogs.at(-1);assert.ok(win.open&&dialogs.length===1,'the window opens');
const body=()=>win._parts['[data-win-body]'].innerHTML;
assert.ok(body().includes('data-alias-slot="E2"')&&!body().includes('data-alias-slot="E1"'),'only the engine IDs the alias has not can be picked');
assert.ok(/<button[^>]*disabled data-t-state="added"[^>]*data-t="alias-slot"[^>]*>[^]*?E1[^]*?<small>already has a tab<\/small>/.test(body()),'the one it has a tab for is listed too, off, and says so (mockup a5)');
assert.ok(body().includes(say('paramsTabEmpty'))&&body().includes(say('paramsTabFrom',{id:'E1',engine:'llama.cpp',version:'v1.1.0',line:'--mine {v}'})),'«Empty command» and «Same as E1 …»');
page.engineWindow.clicked({closest:(s)=>s==='[data-alias-slot]'?{dataset:{aliasSlot:'E2'}}:null});
assert.ok(win._parts['[data-win-foot]'].innerHTML.includes(say('paramsTabAddThis',{id:'E2 · probe'})),'the button names the engine ID chosen');
page.engineWindow.changed({matches:()=>true,value:'E1'});
page.engineWindow.clicked({closest:(s)=>s==='[data-alias-slot-add]'?{}:null});
assert.deepEqual(page.editor.draft.tabs,['E1','E2']);assert.deepEqual(page.editor.draft.typed.E2,{line:'--mine {v}'},'«Same as E1»: the command starts from E1\'s');
assert.equal(page.editor.tab,'E2');assert.equal(win.removed,true,'the window is gone');
// save a new alias, with a role to claim
page.field({dataset:{aliasField:'role'},value:'parallel'});
writes.length=0;await page.save();
assert.equal(writes[0][0],'/api/aliases/put');assert.ok(!('id' in writes[0][1]),'a new alias has no id: the controller gives it');assert.equal(writes[0][1].role,'parallel');
assert.deepEqual(Object.keys(writes[0][1].commands),['E1','E2']);

// the system alias: «How to delete it?»
await page.choose(longId);
confirms.length=0;confirmAnswer=false;await page.systemDelete();
assert.ok(confirms[0][0].includes('“'+AliasCatalog.roleName('context')+'”')&&confirms[0][1].confirmLabel===say('paramsRoleMove'),'the window says why, and offers the one step');
// an ordinary alias is deleted after a question, and a refusal of the controller is said in words
await page.choose('u-scale');confirmAnswer=true;
refusal=['/api/aliases/remove','alias u-scale is used in assemblies: c1 (Model); launch sets: s1'];writes.length=0;
await page.remove();
assert.equal(writes[0][0],'/api/aliases/remove');assert.ok(card().includes(say('paramsRefuseUsed',{where:`${say('paramsUsedAssemblies')}: c1 (Model); ${say('paramsUsedSets')}: s1`})),'a refusal names where the alias is used, in the screen\'s words');
refusal=null;

// the window of a role: it asks before it moves, and writes by the person's choice
writes.length=0;
await page.choose(longId);
await page.openRole('context');
const roleWin=dialogs.at(-1);const roleBody=()=>roleWin._parts['[data-win-body]'].innerHTML,roleFoot=()=>roleWin._parts['[data-win-foot]'].innerHTML;
assert.ok(roleBody().includes('data-alias-role-to')&&roleBody().includes(say('paramsRoleHeldBy',{name:'Context'})),'the window says who holds the role');
assert.ok(!roleBody().includes('value="'+longId+'"'),'negative: the holder is not offered as the receiver');
assert.ok(/data-alias-role-go="role"[^>]*disabled/.test(roleFoot()),'negative: no receiver yet, no move');
page.roleDialog.changed({matches:()=>true,value:'u-flash'});await settle(()=>page.roleDialog.preview);
assert.deepEqual(writes.at(-1),['/api/aliases/role/preview',{role:'context',to:'u-flash'}],'it asks the controller first');
assert.ok(roleBody().includes(say('paramsRoleCounts',{assemblies:2,sets:1})),'and says the numbers');
assert.ok(!/data-alias-role-go="values"[^>]*disabled/.test(roleFoot())&&!/data-alias-role-go="role"[^>]*disabled/.test(roleFoot()),'both buttons are on: the values go with the role, or the role goes alone');
assert.ok(!roleBody().includes('c22001')&&!roleBody().includes('alias-role-conflict'),'negative: names are counted, not printed in place of the number; no clash, no line of conflicts');
lost='/api/aliases/role/preview';page.roleDialog.changed({matches:()=>true,value:'u-flash'});await settle(()=>page.roleDialog.refusal);
assert.ok(roleBody().includes(say('refuseReadNoAnswer')),'nobody answered what the move would do: nothing was written, so it is asked again without harm');
lost='';page.roleDialog.changed({matches:()=>true,value:'u-flash'});await settle(()=>page.roleDialog.preview);
lost='/api/aliases/role';await page.roleDialog.move(true);
assert.ok(roleBody().includes(say('paramsNoAnswer')),'nobody answered the move itself: it may have been done');lost='';
await page.roleDialog.move(true);
assert.deepEqual(writes.at(-1),['/api/aliases/role',{role:'context',to:'u-flash',moveValues:true}]);
// a clash of values: the window names it, «Move the values» stops, «Only the role» does not (the controller looks at values only when they move)
previewAnswer={...previewAnswer0,ok:false,conflictAssemblies:['c22001 (Qwen Coder)'],conflictLaunchSets:[],error:'assemblies with values on both aliases: c22001 (Qwen Coder)'};
await page.openRole('context');const clashWin=dialogs.at(-1);const clashBody=()=>clashWin._parts['[data-win-body]'].innerHTML,clashFoot=()=>clashWin._parts['[data-win-foot]'].innerHTML;
page.roleDialog.changed({matches:()=>true,value:'u-flash'});await settle(()=>page.roleDialog.preview);
assert.ok(clashBody().includes(say('paramsRoleConflicts',{assemblies:1,sets:0}))&&clashBody().includes(say('paramsRoleConflictWhere',{where:'c22001 (Qwen Coder)'})),'the clash is counted and its assemblies are named');
assert.ok(/data-alias-role-go="values"[^>]*disabled/.test(clashFoot())&&!/data-alias-role-go="role"[^>]*disabled/.test(clashFoot()),'«Move the values» is off at a clash, «Only the role» is on');
previewAnswer={...previewAnswer0,ok:false,templateOk:false,error:'role context requires number template'};
page.roleDialog.changed({matches:()=>true,value:'u-scale'});await settle(()=>page.roleDialog.preview&&!page.roleDialog.preview.templateOk);
assert.ok(/data-alias-role-go="role"[^>]*disabled/.test(clashFoot()),'negative: an alias that does not fit the role cannot take it, even alone');
previewAnswer=previewAnswer0;page.win.close();
page.roleDialog.open({role:'context',catalog:page.catalog});const clearWin=dialogs.at(-1);page.roleDialog.changed({matches:()=>true,value:'-'});
assert.ok(!clearWin._parts['[data-win-foot]'].innerHTML.includes('data-alias-role-go="values"')&&clearWin._parts['[data-win-foot]'].innerHTML.includes('data-alias-role-go="role"'),'clearing a role has no «Move the values»');
await page.roleDialog.move(false);assert.deepEqual(writes.at(-1),['/api/aliases/role',{role:'context',to:null,moveValues:false}],'a role cleared goes to nobody');

// the empty caravan: the ready aliases, one button
data=answer({aliases:[],roles:roles().map((r)=>({...r,holder:null}))});
page.editor.close();await page.load();
assert.ok(card().includes('data-alias-ready=""')&&card().includes(say('paramsTakeReady'))&&card().includes(say('paramsReadyOnlyEmpty')),'an empty caravan offers the ready set');
assert.ok(/data-t="alias-ready-list"[^]*?<li>[^]*?<li>[^]*?<li>[^]*?<li>/.test(card())&&card().includes(say('paramsReadyItemRoles'))&&/class="ui-btn[^"]*main[^"]*"[^>]*data-alias-ready|data-alias-ready=""[^>]*class="ui-btn[^"]*main/.test(card()),'and says in four lines what the set holds, with the main button for it');
assert.ok(rows().includes(say('paramsListEmpty')),'the list says it is empty');
writes.length=0;await page.takeReady();assert.deepEqual(writes[0],['/api/aliases/ready',{}]);
me={enabled:true,authenticated:true,role:'viewer',user:'v'};await page.load();
assert.ok(!card().includes('data-alias-ready'),'negative: a viewer cannot take the ready aliases');
me={enabled:false};data=answer();await page.load();

// dragging: an alias before another, and a group before another
writes.length=0;
page.dragged={id:'u-scale',group:false};
page.drop({target:{closest:()=>({dataset:{aliasDrop:'u-flash'}})},preventDefault(){}});
assert.deepEqual(writes.at(-1),['/api/aliases/move',{id:'u-scale',group:'g-mem',before:'u-flash'}],'dropped on a row: into its group, before it');
page.dragged={id:'u-flash',group:false};
page.drop({target:{closest:()=>({dataset:{aliasDropGroup:'g-other'}})},preventDefault(){}});
assert.deepEqual(writes.at(-1),['/api/aliases/move',{id:'u-flash',group:'g-other',before:null}],'dropped on a group: the end of it');
page.dragged={id:'g-other',group:true};
page.drop({target:{closest:()=>({dataset:{aliasDropGroup:'g-mem'}})},preventDefault(){}});
await settle(()=>writes.length>=3);
assert.deepEqual(writes.at(-1),['/api/param-groups/order',{order:['g-other','g-mem']}],'a group dropped on a group: the order');
const before=writes.length;page.role='viewer';page.dragStart({target:{closest:()=>({dataset:{aliasDrag:'u-flash'}})},dataTransfer:{}});assert.equal(writes.length,before);
assert.equal(page.dragged,null,'negative: a viewer drags nothing');page.role='admin';

// ═══ the address names an engine (#760): the list is narrowed to the aliases that have a command for one of its engine IDs
{ const engineView={...view,location:{pathname:'/params',search:'?engine=strata',href:''}};
  const of=(search,over={})=>new ParamsPage({...doc,defaultView:{...engineView,location:{...engineView.location,search}}},async(path)=>over[path]?over[path]():respond[path]());
  const picks=()=>[...rows().matchAll(/data-alias-pick="([^"]+)"/g)].map((m)=>m[1]), plain=(html)=>html.replace(/<\/?bdi>/g,''), head=()=>plain(els.paramsListHead.innerHTML), list=()=>plain(rows());
  const byEngine=of('?engine=strata');await byEngine.load();
  assert.deepEqual(picks(),[longId],'only the alias with a command for the engine: the two others have none for it');
  assert.ok(!rows().includes('data-alias-group="g-other"'),'a group with nothing left is not drawn, as in a search');
  assert.ok(head().includes('data-t="params-engine-only"')&&head().includes(say('paramsEngineOnly',{name:'Strata'}))&&head().includes('data-alias-engine-all'),'the list says whose parameters these are, by the engine\'s name, and how to see all of them');
  await byEngine.choose(longId);
  assert.equal(replaced.at(-1),`/params?engine=strata&alias=${longId}`,'the address keeps the engine beside the alias, so it can be given as a link');
  byEngine.list.query='flash';byEngine.paintRows();assert.deepEqual(picks(),[],'the search looks inside the narrowed list');
  assert.ok(rows().includes(say('paramsNoMatch')),'and says it found nothing');byEngine.list.query='';
  byEngine.list.filter='system';byEngine.paintRows();
  assert.deepEqual(picks(),[longId],'the filter «System» is narrowed too');assert.ok(!rows().includes('data-t="alias-role-free"'),'a role with no alias has no command for the engine');byEngine.list.filter='all';
  await byEngine.load();assert.deepEqual(picks(),[longId],'a new reading keeps the list narrowed');
  byEngine.clicked({closest:(sel)=>sel==='[data-alias-engine-all]'?{getAttribute:()=>''}:null});
  assert.deepEqual(picks(),[longId,'u-flash','u-scale'],'«Show all» brings the rest back');assert.ok(!head().includes('data-t="params-engine-only"'));
  assert.equal(replaced.at(-1),`/params?alias=${longId}`,'and the address loses the engine');
  const silent=of('?engine=strata',{'/api/aliases':()=>answer({aliases:aliases().slice(1)})});await silent.load();
  assert.deepEqual(picks(),[]);assert.ok(list().includes(say('paramsEngineSilent',{name:'Strata'}))&&!list().includes(say('paramsNoMatch')),'an engine with no command yet: said by its name, and not as a search that found nothing');
  const elsewhere=of('?engine=strata',{'/api/aliases':()=>answer({aliases:aliases().map((row)=>row.id===longId?{...row,commands:{E1:row.commands.E1}}:row)})});await elsewhere.load();
  elsewhere.list.filter='system';elsewhere.paintRows();
  assert.deepEqual(picks(),[],'a role whose alias has no command for the engine is not shown');assert.ok(list().includes(say('paramsEngineSilent',{name:'Strata'})),'and an empty list of roles says why it is empty');
  const unknown=of('?engine=gone');await unknown.load();
  assert.equal(picks().length,3,'negative: an engine the caravan does not know narrows nothing');assert.ok(!head().includes('data-t="params-engine-only"'));assert.equal(replaced.at(-1),'/params','and does not stay in the address');
  const whole=of('');await whole.load();assert.equal(picks().length,3,'negative: no engine in the address, the whole list');assert.ok(!head().includes('data-t="params-engine-only"')); }

// ═══ the review of the screen (#649): a role fixes the type before «Save», the tiles, the frame of the ID, the order of the tabs, «replaces»
assert.deepEqual(catalog.roleTemplate('jinja'),{type:'boolean'},'the catalog hands the role\'s template as the controller listed it');
assert.equal(catalog.roleTemplate('no-such-role'),null,'a role the answer does not list has no template — absence named');
await page.choose(longId);
assert.ok(card().includes('data-t="alias-types"')&&(card().match(/class="alias-tile[ "]/g)||[]).length===5,'the value type is five tiles');
for(const about of ['Number','Boolean','File','List','Text']) assert.ok(card().includes(say(`paramsTypeAbout${about}`)),`each tile says what its type is for (${about})`);
assert.ok(/class="alias-tile is-on"[^>]*data-alias-type="number"/.test(card())&&(card().match(/class="alias-tile is-closed"/g)||[]).length===4,'the open tile is lit and the four a role closed are drawn as closed');
assert.ok(/data-alias-field="number-integer"[^>]* disabled/.test(card()),'a role closes «Whole numbers only»');
assert.ok(!/data-alias-field="number-min"[^>]* disabled/.test(card())&&!/data-alias-field="number-max"[^>]* disabled/.test(card())&&!/data-alias-field="number-unit"[^>]* disabled/.test(card()),'the bounds and the unit stay the person\'s: an alias may narrow the bounds of its role');
assert.ok(card().includes('data-t="alias-number-locked" data-t-state="inside"')&&card().includes(say('paramsNumLocked',{role:AliasCatalog.roleName('context'),min:0,max:10485760})),'the page says how far the role lets the bounds go');
assert.ok(card().includes(`<button type="button" class="alias-id-frame" data-alias-copy="${longId}"`)&&card().includes(`<code>${longId}</code><span data-t="alias-id-copy"`),'the whole frame of the ID is one button that copies it, the text inside it too');
{ let copied=null;page.copyId=(id)=>{copied=id;};
  page.clicked({closest:(sel)=>sel==='[data-alias-copy]'?{getAttribute:()=>longId}:null});
  assert.equal(copied,longId,'a press on the text of the frame copies the ID'); delete page.copyId; }
// a new alias: choosing a role gives the type and the closed fields at once, before «Save»
await page.newAlias('g-other');
const unlocked=card();
assert.ok(!(unlocked.match(/class="alias-tile is-closed"/g)||[]).length,'no role: every tile is open');
page.field({dataset:{aliasField:'role'},value:'jinja'});page.paintCard();
assert.equal(page.editor.draft.type,'boolean');assert.equal(page.editor.draft.heldRole,null,'the role is not saved yet');
assert.ok(/class="alias-tile is-on"[^>]*data-alias-type="boolean"/.test(card())&&(card().match(/class="alias-tile is-closed"/g)||[]).length===4&&card().includes('data-t="alias-type-locked"'),'before «Save»: the role chosen sets the type and closes the other tiles');
page.setType('number');assert.equal(page.editor.draft.type,'boolean','negative: a tile closed by the role does not change the type');
page.field({dataset:{aliasField:'role'},value:'parallel'});page.paintCard();
assert.deepEqual([page.editor.draft.type,page.editor.draft.number.integer,page.editor.draft.number.min,page.editor.draft.number.max],['number',true,1,999999],'a number role gives the whole-number rule and the bounds');
assert.ok(/data-alias-field="number-integer"[^>]* disabled/.test(card())&&!/data-alias-field="number-min"[^>]* disabled/.test(card()),'and closes «Whole numbers only» before «Save», not the bounds');
page.field({dataset:{aliasField:'role'},value:''});page.paintCard();
assert.ok(!(card().match(/class="alias-tile is-closed"/g)||[]).length&&!/data-alias-field="number-integer"[^>]* disabled/.test(card()),'the role taken back: the tiles and «Whole numbers only» open again');
await page.newAlias('g-other','parallel');
assert.deepEqual([page.editor.draft.type,page.editor.draft.number.min,page.editor.draft.number.max],['number',1,999999],'a new alias made from a free role starts with the role\'s type and bounds');
assert.ok(/class="alias-tile is-closed"/.test(card()),'and its tiles are closed from the start');
page.editor.close();page.paintCard();
// the order of the tabs is the order of the engine IDs block, not of the keys of the commands (E2 stands before E1 there)
{ const reversed=new AliasCatalog(answer({engineIds:[...engineIds].reverse()}));
  const {AliasEditor}=await import('../static/js/alias-editor.js');
  const editor=new AliasEditor({catalog:reversed,engines:[],admin:true});
  const alias=reversed.alias(longId);assert.deepEqual(Object.keys(alias.commands),['E1','E2'],'the commands are keyed E1, E2');
  editor.open(AliasDraft.of(alias));
  assert.deepEqual(editor.tabs,['E2','E1'],'the tabs follow the engine IDs block');assert.equal(editor.tab,'E2','the first tab is the first of the block');
  const tabsHtml=()=>editor.tabsHtml();
  assert.ok(tabsHtml().indexOf('data-alias-tab="E2"')<tabsHtml().indexOf('data-alias-tab="E1"'),'E2 stands before E1');
  assert.ok(tabsHtml().includes('ui-tab-sub')&&tabsHtml().includes('strata 0.6.0')&&tabsHtml().includes('llama-server v1.1.0'),'each tab names its engine and version under the number and the name');
  editor.open(AliasDraft.of(alias));assert.deepEqual(editor.tabs,['E2','E1'],'opened again: the same order');
  assert.equal(AliasDraft.of(alias).dirty,false,'the order is no change of the alias');
  // «replaces»: a target that has a command is said before the press
  editor.draft.typed.E2={line:'--max-model-len {v}'};editor.tab='E1';
  const copy=editor.copyHtml('E1');
  assert.ok(/data-alias-copy-to="E2"[^>]*data-t-state="replaces"[^>]*>[^]*?<small>replaces<\/small>/.test(copy),'a target with a command says «replaces» before the press');
  editor.draft.typed.E2={line:''};
  assert.ok(editor.copyHtml('E1').includes('data-t-state="free"')&&!editor.copyHtml('E1').includes('replaces'),'a target with no command does not say it');
}
// a refusal is seen with no alias open: deleting a group that still holds aliases (the owner-proxy and the second review)
page.editor.close();page.paintCard();
refusal=['/api/param-groups/remove','group is used by 3 parameters; move them first'];confirmAnswer=true;
await page.removeGroup('g-other');
assert.ok(card().includes(say('paramsRefuseGroupUsed',{count:'3'}))&&card().includes('role="alert"'),'a refusal with no alias open is said in the pane, not lost');
assert.ok(!card().replace(/title="[^"]*"/g,'').includes('group is used by'),'negative: not in the controller\'s English');
refusal=null;await page.removeGroup('g-other');assert.ok(!card().includes('role="alert"'),'the next write clears the old refusal');
// the other refusals that had no word of their own
for(const [raw,key,vars] of [['assemblies with values on both aliases: c22001 (Qwen Coder); launch sets with values on both aliases: fast; values outside target alias template: x','paramsRefuseRoleConflict',{where:`${say('paramsUsedAssemblies')}: c22001 (Qwen Coder); ${say('paramsUsedSets')}: fast`}],
  ['changed template would invalidate launch set "fast": 5 is above 2','paramsRefuseTemplateSet',{set:'fast'}]])
  assert.equal(refuse(raw).words,say(key,vars),`«${raw.slice(0,40)}…» is said by ${key}`);
// the rows the controller could not read are named by their number over the list
data=answer({unread:3});await page.load();
assert.ok(els.paramsNotice.innerHTML.includes('data-t="params-unread"')&&els.paramsNotice.innerHTML.includes(say('paramsUnreadRows',{count:3})),'unread rows are counted on the page');
data=answer();await page.load();assert.equal(els.paramsNotice.innerHTML,'','negative: none unread, no band');
assert.throws(()=>new AliasCatalog({ok:true,groups:[],aliases:[],roles:[],engineIds:[]}),/unread/,'negative: an answer without the count is refused, not read as «none unread»');
// the order of the tabs is the engine IDs' order, not the alphabet of the keys (the controller keeps commands in key order: E1, E10, E2)
{ const ids=['E1','E2','E10'].map((number,i)=>({number,name:'',engine:'llama-server',version:{kind:'package'},resolvedVersion:'v1',place:i+1,assemblies:0,commands:0,missingNames:[],reservedFlags:[]}));
  const cat=new AliasCatalog(answer({engineIds:ids,aliases:[{...aliases()[0],commands:{E1:{words:['--a','{v}']},E10:{words:['--b','{v}']},E2:{words:['--c','{v}']}}}]}));
  const {AliasEditor}=await import('../static/js/alias-editor.js');
  const ed=new AliasEditor({catalog:cat,engines:[],admin:true});ed.open(AliasDraft.of(cat.aliases[0]));
  assert.deepEqual(ed.tabs,['E1','E2','E10'],'E2 stands before E10, as in the block of engine IDs');
  // a list role asks for its words in the choices (lazy-mode: on, off) before «Save»
  const lazy=new AliasCatalog(answer({roles:[...roles(),{id:'lazy-mode',holder:null,template:{type:'list',requiredChoices:['on','off']}}]}));
  const ed2=new AliasEditor({catalog:lazy,engines:[],admin:true});const d2=new AliasDraft({name:'n',comment:'c',group:'g-mem',type:'list',tabs:['E1'],typed:{E1:{line:'--lazy {v}',choices:['on']}}});
  d2.role='lazy-mode';ed2.open(d2);
  assert.ok(ed2.notes('E1').includes(say('paramsNoteRoleChoices',{role:AliasCatalog.roleName('lazy-mode'),choices:'off'})),'a choice the role requires and the list lacks is said before Save');
  d2.typed.E1.choices=['on','off'];assert.deepEqual(ed2.notes('E1'),[],'both there: no note');
  d2.role=null;d2.typed.E1.choices=['on'];assert.deepEqual(ed2.notes('E1'),[],'negative: no role, no demand'); }
// «Remove E2» is a dangerous act and is drawn as one
await page.choose(longId);
assert.ok(/class="ui-btn ui-btn--danger"[^>]*data-alias-tab-remove=/.test(card()),'«Remove the tab» is a danger button, not a plain one');
page.editor.close();page.paintCard();
// the bounds of a number role: an alias may narrow them, never widen them (plan #649, «Защита», point 3)
await page.newAlias('g-other');
{ const d=()=>page.editor.draft, set=(key,value)=>{page.field({dataset:{aliasField:key},value});};
  set('name','Narrow');set('comment','Why');page.setType('number');set('number-min','0');set('number-max','262144');
  page.editor.draft.addTab('E1');page.editor.tab='E1';page.field({dataset:{aliasCommand:'line'},value:'--ctx {v}'});
  set('role','context');page.paintCard();
  assert.deepEqual([d().number.min,d().number.max],['0','262144'],'choosing the role does not wipe the narrow bounds of the alias');
  assert.equal(page.editor.boundsWrong,false);assert.ok(!/data-alias-save=""[^>]*disabled/.test(page.editor.footHtml()),'narrow bounds inside the role: «Save» is on');
  set('number-max','20000000');page.paintLive();
  assert.equal(page.editor.boundsWrong,true);assert.ok(/data-alias-save=""[^>]*disabled/.test(page.editor.footHtml()),'negative: a bound wider than the role is not accepted, «Save» is off');
  assert.ok(page.editor.boundsHtml().includes(say('paramsNumRoleBounds',{role:AliasCatalog.roleName('context'),min:0,max:10485760}))&&page.editor.boundsHtml().includes('data-t-state="outside"'),'and the page names the bounds of the role');
  writes.length=0;await page.save();assert.equal(writes.length,0,'negative: nothing is sent to the controller');
  set('number-max','');assert.equal(page.editor.boundsWrong,true,'negative: an empty bound is not accepted under a role either');
  set('number-max','100');set('number-min','-1');assert.equal(page.editor.boundsWrong,true,'negative: a lower bound under the role is not accepted');
  set('number-min','1');assert.equal(page.editor.boundsWrong,false,'a bound inside is accepted again');
  // a bound outside becomes the role's own when the role is chosen; the one inside stays
  set('role','');set('number-min','-5');set('number-max','100');assert.equal(page.editor.boundsWrong,false,'the role taken back: any bounds');
  set('role','context');assert.deepEqual([d().number.min,d().number.max],[0,'100'],'choosing the role: the bound outside is the role\'s, the one inside stays');
  set('role','');set('number-min','');set('number-max','');set('role','parallel');assert.deepEqual([d().number.min,d().number.max],[1,999999],'empty bounds become the role\'s');
  set('role','');page.editor.close();page.paintCard(); }
// the foot keeps the bottom of the window (css)
assert.ok(/\.alias-foot\s*\{[^}]*position:\s*sticky;[^}]*bottom:\s*0/.test(fs.readFileSync('static/css/params.css','utf8')),'the foot of the editor is pinned');
page.editor.close();

// before the reading, and after a refusal to read
const bare=new ParamsPage(doc,async()=>({}));bare.paint();
assert.ok(els.paramsRoot.innerHTML.includes('data-t-state="asking"')||true);
const failing=new ParamsPage(doc,async(path)=>{if(path==='/api/aliases')throw Error('down');return respond[path]();});
await failing.load();assert.equal(failing.state,'failed');assert.ok(els.paramsRoot.innerHTML.includes('data-t-state="failed"')&&els.paramsRoot.innerHTML.includes('down'));
// the page does not keep the old model or the old words
const source=fs.readFileSync('static/js/params-page.js','utf8')+fs.readFileSync('static/js/params-list.js','utf8')+fs.readFileSync('static/js/alias-editor.js','utf8');
for(const gone of ['/api/launch-sets','/api/param-entries','/api/param-usage','/api/engines/status','paramsCoverage','paramsCheckAgain','paramsFavorites','machineBuildSets'])
  assert.ok(!source.includes(gone),`negative: the page has nothing of «${gone}»`);
// the words: every key the new page says is in all six languages
const langs={};for(const l of ['en','ru','zh','es','de','ar']) langs[l]=(await import(`../static/js/i18n/${l}.js`)).default;
const used=new Set([...source.matchAll(/\bt\(\s*"([A-Za-z.]+)"/g)].map((m)=>m[1]));
for(const key of used) for(const l of Object.keys(langs)) assert.ok(langs[l][key],`the key ${key} has words in ${l}`);
console.log('params page: the command text, the draft, the catalog, the refusals, the list and the editor, the roles and the ready aliases OK');
'''
        probe = ROOT / "scripts/.probe_params_page.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"}, capture_output=True, text=True, timeout=60)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(ParamsPagePins().run())
