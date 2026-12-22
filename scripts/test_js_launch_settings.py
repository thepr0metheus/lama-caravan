#!/usr/bin/env python3
"""State pins for variant A: precedence, engine switches, reset, provenance, roles and focused input."""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class LaunchSettingsPins:
    """Exercise the actual builder and panel without making a cell or reading a real machine."""

    def run(self):
        source = r'''
import './_js_globals.mjs';
import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
const en = (await import('../static/js/i18n/en.js')).default;
globalThis.__stubReturns = { 'i18n.fieldHelp': (field) => en.fieldHelp[field], 'i18n.t': (key, vars={}) => String(en[key] || key).replace(/\{(\w+)\}/g, (_, name) => vars[name] ?? `{${name}}`) };
const { MachineBuild } = await import('../static/js/machine-build.js');
const { LaunchParameterShelf } = await import('../static/js/launch-parameter-shelf.js');
const { LaunchCards, DefaultCard } = await import('../static/js/launch-cards.js');
// The aliases the page has read (GET /api/aliases, #651 step 5.4c): the contract's catalog, each role held by the alias of its name, and
// llama.cpp's first engine ID starting from its values. A set, the window and the caravan's defaults are read by them, no dictionary: a
// value's help in this step is its alias's comment (/params), where #197 had the dictionary's words.
const bvm = await import('../static/js/build-values.js');
const BV = JSON.parse(readFileSync(new URL('../contract/build_values.json', import.meta.url), 'utf8'));
const ALIASES = { groups: BV.groups, aliases: BV.aliases, unread: 0,
  roles: BV.aliases.filter((alias) => alias.role).map((alias) => ({ id: alias.role, holder: alias.id })),
  engineIds: BV.engineIds.map((row) => ({ ...row, fromCommands: row.number === 'E1' })) };
bvm.AliasCatalogReader.PAGE.data = ALIASES;
const UNDER = { parallel:'1', 'kv-cache':'q8_0', 'flash-attention':true, jinja:true, batch:'1024', ubatch:'1024', 'kv-offload':true };
const b = new MachineBuild(); b.read='read'; b.warnings={};
b.sets=[{id:'s-test',name:'Portable',source:'owner',values:{context:8192,temperature:.6}}];
b.notes=()=>({texts:{Model:'Manufacturer text'},unread:false});
b.makerNow={Model:{temperature:1}};
// llama.cpp's row says the fields of its roles as the registry does: the caravan's defaults are said by role (#651 R2).
const LLAMA_ROLES=JSON.parse(readFileSync(new URL('../contract/controller.json',import.meta.url),'utf8')).runners.find(row=>row.id==='llama-server').roleFields;
const rows=[{id:'llama-server',llamaConfig:true,roleFields:LLAMA_ROLES},{id:'vllm'},{id:'strata'}];
// A model's line as the list hands it: its builds read by the list's rule (MachineModels.build), which the quant cards read, and its files.
const { MachineModels } = await import('../static/js/machine-models.js');
const built=[MachineModels.build({path:'Model/a/Q4/model.gguf',sizeGb:8})];
const line={name:'Model',builds:built,files:built.map(b=>b.file),sizes:built.map(b=>b.gb),launches:[],window:{hi:131072}};
b.html(line,'box',{runners:{rows,gate:()=>({ok:true})}});
b.pick('engine','E1'); b.pick('quant',line.files[0]); b.pick('params','set:s-test');
// #651 step 5.4c: a set's values go on as values by alias ID, and no field of an alias is written out of them — the launch's fields are
// the caravan's table of llama.cpp's config alone, and its start keeps the service part of it (launch-config.js `serviceOnly`).
assert.equal(b.launch().fields.CTX_SIZE,'','#651 step 5.4c: the set\'s window is no field of the launch');
// #651 step 5.4c: the launch says its values by alias ID beside its fields: what its card and the edits say (`values`), and the caravan's
// defaults said as values by role (`under`, the remainder's R2), which stand under them for a launch of llama.cpp's config that is no
// saved assembly's own. No alias without a role is said: the prompt cache, the op offload, the repack, the warmup and the thinking are
// the engine's own defaults now.
assert.deepEqual(b.launch().values,{context:8192,temperature:.6});
assert.deepEqual(b.launch().under,UNDER,'#651 R2: the caravan\'s defaults by role, in the aliases that hold the roles on E1');
// Issue #205: the launch carries the mark of the set it was taken from — its id and the name the controller keeps now.
assert.deepEqual(b.launch().set,{id:'s-test',name:'Portable'});
assert.ok(LaunchCards.rows({values:{context:0}},b)[0].value.startsWith('Trained window:'));
b.edit('context',32768);
assert.deepEqual(b.launch().values,{context:32768,temperature:.6},'#651 step 5.4c: an edit is a value of the launch');
// Issue #205: an edit makes the set a draft — the operator's own now, no saved set standing: the mark goes with the set.
assert.equal(b.launch().set,null);
assert.deepEqual(b.panel.source('context'),{cls:'is-edit',text:'Edited'});
assert.equal(b.panel.source('temperature').cls,'is-edit');
b.resetEdit('context'); assert.equal(b.launch().values.context,8192);
b.edit('context',65536); b.edit('temperature',.2); b.pick('engine','E4');
// #651 step 5.4c, R1: an engine ID still on its fields takes no value of a set or of an edit: each is named, and none is written into a
// field of the engine — the draft's window is no STRATA_CONTEXT.
assert.equal(b.launch().fields.STRATA_CONTEXT ?? '','');
assert.equal(b.launch().fields.TEMPERATURE,undefined);
assert.deepEqual(b.application().skipped.map(row=>[row.id,row.why]),[['context','launchSetOnFields'],['temperature','launchSetOnFields']],
  '#651 R1: on an ID on fields every value is named, in the words of an ID on fields');
// #651 step 5.4c: the values go to the launch as they are said — the engine ID of the build to be takes them or names why not (launch-config.js);
// no defaults of llama.cpp's config stand under a launch of another engine.
assert.deepEqual([b.launch().values,b.launch().under],[{context:65536,temperature:.2},{}]);
assert.equal(b.edits.temperature,.2);
assert.ok(b.application().skipped.some(row=>row.id==='temperature'));
b.pick('engine','E1');
assert.deepEqual([b.launch().values.temperature,b.application().skipped],[.2,[]],'back on llama.cpp\'s ID on values, the kept edit goes on as a value');
// Issue #127: threads left unset are not the engine's to decide — the place gives them — and the settings say so; any other unset setting is
// the engine's. An alias is read by the role it holds (R0), never by its ID.
const holding = (role) => ({ id: `u-${role}`, role });
assert.deepEqual([b.defaultWord(holding('threads')), b.defaultWord(holding('batch-threads'))], [en.launchPlaceThreads, en.launchPlaceThreads]);
assert.equal(b.defaultWord({ id: 'top-k' }), 'llama-server decides', 'negative: another setting left unset is the engine\'s');
assert.equal(b.defaultWord({ id: 'threads' }), 'llama-server decides', 'negative: an alias with no role is no holder of the threads, whatever its ID');
// Issue #135: the trained window goes to its string as the number itself, and the string counts it in the page's language — the page's own
// translate() answers here, not the English stand-in, which cannot count. «Обученное окно: 131,072 токенов» was a figure formatted by the
// browser's locale before the string saw it, and the word in one form.
{
  const D = await import('../static/js/i18n-data.js');
  await D.loadLanguage('ru'); await D.loadLanguage('ar');
  const stand = globalThis.__stubReturns['i18n.t'];
  const said = (code) => { globalThis.__stubReturns['i18n.t'] = (key, vars = {}) => D.translate(code, key, vars); try { return b.defaultWord(holding('context')); } finally { globalThis.__stubReturns['i18n.t'] = stand; } };
  assert.deepEqual([said('ru'), said('ar'), said('en')], ['Обученное окно: 131 072 токена', 'نافذة التدريب: 131,072 رمزاً', 'Trained window: 131,072 tokens'],
    'issue #135: the trained window in the page\'s figures, its word in the number\'s form; negative: a figure formatted before the string counts it leaves the count unwritten');
}
assert.deepEqual(b.params().slice(0,3).map(card=>card.key),['maker','draft','defaults']);
assert.equal(b.makerSet(line,'llama-server').state,'numbers');
b.makerNow={}; assert.equal(b.makerSet(line,'llama-server').state,'text');
b.notes=()=>({texts:{},unread:false}); assert.equal(b.makerSet(line,'llama-server').state,'none');
b.notes=()=>({texts:null,unread:true}); assert.equal(b.makerSet(line,'llama-server').state,'unread');
// #651 step 5.4c: the maker's flags that no alias of the engine ID its values are placed on takes (`makerSkipped`, `makerEngineId` of the
// answer) are named on its card, in the words the form names an advice by (build-values.js ModelAdvicePlaces.said). A folder whose flags
// all have an alias names none, and the folder of another model says nothing on this one.
{
  b.notes=()=>({texts:{Model:'Manufacturer text'},unread:false});
  b.makerNow={Model:{temperature:1}}; b.makerEngineId='E1';
  b.makerSkipped={Model:[{words:['--temp','0.6'],why:'none',flag:'--temp'},{words:['--top-k','20'],why:'many',aliases:['top-k','top-k-2']}]};
  b.panel.card='maker';
  const said=b.panel.cardHtml();
  assert.ok(said.includes('--temp 0.6 — no alias on E1 has the flag --temp.'), `the flag no alias takes is named with its ID: ${said}`);
  assert.ok(said.includes('--top-k 20 — several aliases write it: top-k, top-k-2.'), `a flag two aliases write is named with them: ${said}`);
  b.makerSkipped={Other:[{words:['--temp','0.6'],why:'none',flag:'--temp'}]};
  assert.ok(!b.panel.cardHtml().includes('no alias on'), 'negative: the folder of another model names nothing on this one');
  b.makerSkipped={}; b.makerEngineId=''; b.panel.card=''; b.makerNow={};
  b.notes=()=>({texts:null,unread:true});
}
const unportable=MachineBuild.fieldsOfCell({PORT:'123',VLLM_MODEL:'other/model',STRATA_META_FILE:'x',SPEC_DRAFT_MODEL_FILE:'draft',CTX_SIZE:'4096'});
assert.deepEqual(unportable,{CTX_SIZE:'4096'});
b.panel.deps.admin=()=>false; assert.ok(!b.panel.html().includes('data-launch-save'));
b.panel.deps.admin=()=>true; assert.ok(b.panel.html().includes('data-launch-save'));
assert.ok(b.panel.html().includes('data-t="machine-build-command"'));
assert.ok(!b.panel.html().includes('data-launch-command'));
b.panel.card='set:s-test';assert.ok(b.panel.cardHtml().includes('data-t="machine-build-command"'));b.panel.card='';
let passed=null;
// Issue #207: the settings step asks the memory ceiling through ram-plan.js. The debounced question is stilled for the command pins below
// (it must not reach the network here); the ceiling block after the shelf pins drives the asking by hand.
b.panel.ramAsk.timers = { setTimeout: () => 0, clearTimeout: () => {} };
// The launch on llama.cpp's ID on values is previewed with its values (#651 step 5.4c): the window the draft says is a value, not a field.
b.panel.deps.config=async launch=>({config:{...launch.fields,RUNNER:launch.runner,MODEL_FILE:launch.file},values:{...launch.under,...launch.values}});
b.panel.deps.preview=async (config,values)=>{passed={config,values};return {ok:true,tokens:['--ctx-size',String(values?.context)],owners:['CTX_SIZE','CTX_SIZE']}};
await b.panel.readCommand(); assert.equal(passed.values.context,65536);
assert.deepEqual(b.panel.commandState.tokens,['--ctx-size','65536']);
// Issue #205: the command knows nothing of the set's mark: it rides beside the config and the values, never in them — and no token
// names the set.
assert.ok(!('setProvenance' in passed.config) && !('setProvenance' in passed.values) && !('setProvenance' in b.settings().fields),
  'issue #205: the mark is no field of the config the command is built of, nor a value');
assert.ok(!b.panel.commandState.tokens.some(tok=>/Portable|s-test/.test(String(tok))),
  'negative: no token of the command names the set — the engine runs the config, not the memory of a set');
// #651 step 5.4c: a launch whose engine ID starts from its values is previewed with them — the line of the ID's commands, as its start
// sends them —, and what the start does not send is named under the line; negative: a launch on fields is previewed by its fields alone.
{
  const asked=[], skipped='Not sent to E1: Ghost = 1 — no command on this engine ID';
  const fill=(values,named)=>async launch=>({config:{...launch.fields,RUNNER:launch.runner,MODEL_FILE:launch.file},values,skipped:named});
  b.panel.deps.config=fill({context:'65536'},[skipped]);
  b.panel.deps.preview=async(config,values)=>{asked.push(values??null);return {ok:true,tokens:['--ctx-size','65536'],owners:['CTX_SIZE','CTX_SIZE']}};
  b.panel.commandKey=''; await b.panel.readCommand();
  const named=b.panel.commandHtml();
  assert.deepEqual(asked,[{context:'65536'}],'#651 step 5.4c: the line of a launch on values is asked of its values');
  assert.ok(named.includes('data-t="machine-build-not-sent"') && named.includes(skipped) && named.includes('launch-warning'),
    '#651 step 5.4c: a value the start does not send is named under the line');
  b.panel.deps.preview=async()=>({ok:false,error:'no line'});
  b.panel.commandKey=''; await b.panel.readCommand();
  assert.ok(b.panel.commandHtml().includes(skipped), 'a line that could not be read leaves what is not sent named all the same');
  // The review's finding on !1149: a refusal of the line is kept whole, and said by the one rule of the line's blocks at each drawing
  // (build-values.js BuildLineSources.refusalWords: the page's words for its key in the reader's language, i18n.js errorWords).
  globalThis.__stubReturns['i18n.errorWords']=(refused)=>`${refused.key} in English`;
  b.panel.deps.preview=async()=>({ok:false,error:'no alias holds the role context',key:'aliasRoleNoHolder',params:{role:'context'},tokens:[]});
  b.panel.commandKey=''; await b.panel.readCommand();
  const keyedEn=b.panel.commandHtml();
  globalThis.__stubReturns['i18n.errorWords']=(refused)=>`${refused.key} in Russian`;
  const keyedRu=b.panel.commandHtml();
  delete globalThis.__stubReturns['i18n.errorWords'];
  assert.ok(keyedEn.includes('aliasRoleNoHolder in English') && keyedRu.includes('aliasRoleNoHolder in Russian')
    && !keyedEn.includes('no alias holds the role context') && keyedEn.includes(skipped),
    `a refusal by its key is said in the reader's language, again after a change of it; negative: not the English sentence: ${keyedEn} / ${keyedRu}`);
  b.panel.deps.config=fill(null,[]);
  b.panel.deps.preview=async(config,values)=>{asked.push(values??null);return {ok:true,tokens:['--ctx-size','65536'],owners:['CTX_SIZE','CTX_SIZE']}};
  b.panel.commandKey=''; await b.panel.readCommand();
  assert.deepEqual(asked,[{context:'65536'},null],'negative: a launch on fields is previewed by its fields alone');
  assert.ok(!b.panel.commandHtml().includes('machine-build-not-sent'),'negative: nothing is named where nothing is left out');
  b.panel.deps.config=async launch=>({config:{...launch.fields,RUNNER:launch.runner,MODEL_FILE:launch.file}});
  b.panel.deps.preview=async config=>{passed=config;return {ok:true,tokens:['--ctx-size',config.CTX_SIZE],owners:['CTX_SIZE','CTX_SIZE']}};
  b.panel.commandKey=''; await b.panel.readCommand();
}
// #651 step 5.4d: the card «По умолчанию» (mock-up variant 3, the coordinator's mail) says what the caravan sets at a
// new start of the launch — the start's own computation (launch-config.js LaunchConfig.caravan, stubbed here: its pins are in
// test_js_launch_config.py) —, each value of an alias with a command on the engine ID. A star changes the order alone: the starred
// first, then the window, the slots and the KV cache by their roles, the rest in the order of /params. Up to three on the card and «+N»,
// the open card says all; a launch the caravan sets no alias value for says so, and aliases unread are said, never «nothing».
{
  const bvm=await import('../static/js/build-values.js');
  const { AliasFavorites }=await import('../static/js/alias-favorites.js');
  const BV=JSON.parse(readFileSync(new URL('../contract/build_values.json',import.meta.url),'utf8'));
  const kept=bvm.AliasCatalogReader.PAGE.data;
  const data={groups:BV.groups,aliases:BV.aliases,unread:0,engineIds:BV.engineIds,
    roles:BV.aliases.filter(alias=>alias.role).map(alias=>({id:alias.role,holder:alias.id}))};
  bvm.AliasCatalogReader.PAGE.data=data;
  const set={temperature:'0.6',batch:'1024','flash-attention':true,'kv-cache':'q8_0',parallel:'1',context:'16384'};
  let said={state:'values',id:'E1',values:set};
  const asked=[];
  b.caravan=(launch)=>{asked.push(launch);return said;};
  const stars=new AliasFavorites(async()=>({}));
  b.favorites=()=>stars;
  const card=()=>b.cards('params').find(one=>one.key==='defaults');
  const ids=()=>LaunchCards.rows(card(),b).map(row=>row.id);
  const before={launch:JSON.stringify(b.launch()),values:JSON.stringify(card().values)};
  assert.deepEqual(ids(),['context','parallel','kv-cache','flash-attention','batch','temperature'],
    '#651 step 5.4d: no stars — the window, the slots and the KV cache by their roles, then the rest in the order of /params');
  assert.deepEqual(LaunchCards.rows(card(),b).slice(0,4).map(row=>[row.label,row.value]),
    [['Context window','16384'],['Parallel requests','1'],['KV cache type','q8_0'],['Flash attention','On']],
    'each value is named by its alias, a switch by its word');
  assert.deepEqual(asked.at(-1).values,{},'the card is asked of the launch with no values of its own: what the caravan sets');
  assert.equal(asked.at(-1).exact,false,'and as a launch that is no assembly\'s own');
  assert.deepEqual(asked.at(-1).under,b.launch().under,'with the caravan\'s defaults under it');
  const summary=LaunchCards.summary(card(),b);
  assert.ok(summary.includes('Context window 16384') && summary.includes('KV cache type q8_0') && summary.includes('+3') && !summary.includes('Flash attention'),
    'three on the card, «+N» for the rest');
  assert.ok(b.cardHtml(card()).includes(`<small>${summary}</small>`),
    'the card in the grid says them under its name: the coordinator\'s point 3, «на карточке до 3 значений и «+N»»');
  b.panel.card='defaults';
  const open=b.panel.cardHtml();
  assert.ok(['Context window','Parallel requests','KV cache type','Flash attention','Batch size','Temperature'].every(name=>open.includes(`<dt>${name}</dt>`)),
    'the open card says every value');
  assert.ok(card().detail==='' && !open.includes('For this launch the caravan sets no alias values.'),
    'negative: a card that shows values says no words of an empty one, nor does the open card');
  stars.ids=['temperature'];
  assert.deepEqual(ids().slice(0,3),['temperature','context','parallel'],'a star on a value the caravan sets puts it first');
  stars.ids=['temperature','top-p'];
  assert.deepEqual(ids(),['temperature','context','parallel','kv-cache','flash-attention','batch'],
    'negative: a star on an alias the caravan sets no value of adds no row');
  assert.deepEqual({launch:JSON.stringify(b.launch()),values:JSON.stringify(card().values)},before,
    'a star changes the order alone: the launch and the values of the card stay the same');
  stars.ids=[];
  assert.deepEqual(ids(),['context','parallel','kv-cache','flash-attention','batch','temperature'],'the last star taken away, the order of the roles is back');
  said={state:'values',id:'E1',values:{ghost:'7',...set}};
  assert.deepEqual(LaunchCards.rows(card(),b).at(-1),{id:'ghost',label:'ghost',value:'7',why:''},
    'a value of an alias the catalog does not name stays last, under its ID: none is dropped');
  said={state:'values',id:'E1',values:{context:'16384',parallel:'1','kv-cache':'q8_0'}};
  assert.ok(!LaunchCards.summary(card(),b).includes('+'),'negative: three values are all on the card, with no «+N»');
  said={state:'values',id:'E1',values:set};
  // A reading whose aliases cannot be read (no list of them): the engine IDs of the launch still stand (issue #720: the launch is put on
  // one of them), the values have no alias to be named by.
  bvm.AliasCatalogReader.PAGE.data={...data,aliases:null};
  assert.deepEqual(LaunchCards.rows(card(),b),[],'values with no aliases to name them by make no row');
  assert.equal(card().detail,en.bvCatalogUnread,'negative: such a card says the aliases are not read, never shows an empty card');
  bvm.AliasCatalogReader.PAGE.data=data;
  // What the card says is shown, never applied: the card picked gives the launch what it gave before 5.4d, whatever the start computation
  // says — a set computed for one model, held with the card, would ride into a launch of another model.
  const was={picked:b.picked.params,held:b.held.params,edits:{...b.edits}};
  assert.ok(b.pick('params','defaults'));
  const picked={launch:JSON.stringify(b.launch()),values:JSON.stringify(b.application().values)};
  b.caravan=()=>null;
  assert.ok(b.pick('params','defaults'));
  assert.deepEqual({launch:JSON.stringify(b.launch()),values:JSON.stringify(b.application().values)},picked,
    '#651 step 5.4d: the card «По умолчанию» picked gives the same launch whether or not the start computation is read: what it shows is never its own values');
  b.picked.params=was.picked; b.held.params=was.held; b.edits=was.edits;
  b.caravan=(launch)=>{asked.push(launch);return said;};
  said={state:'values',id:'E2',values:{}};
  assert.deepEqual(LaunchCards.rows(card(),b),[]);
  assert.equal(card().detail,'For this launch the caravan sets no alias values.','a launch the caravan sets no alias value for says so');
  assert.ok(LaunchCards.summary(card(),b).includes('For this launch the caravan sets no alias values.') && b.panel.cardHtml().includes('For this launch the caravan sets no alias values.'),
    'on the card and in the open card');
  assert.ok(b.cardHtml(card()).includes('<small>For this launch the caravan sets no alias values.</small>'),'the card in the grid says so under its name');
  said={state:'fields',id:'E9',values:{}};
  assert.equal(card().detail,'For this launch the caravan sets no alias values.','an engine ID on its fields: no alias value is set');
  said=null;
  assert.equal(card().detail,en.bvCatalogUnread,'negative: aliases unread are said, never «sets nothing»');
  assert.ok(b.cardHtml(card()).includes(`<small>${en.bvCatalogUnread}</small>`),'and the card in the grid says it under its name');
  const other=b.cards('params').find(one=>one.key!=='defaults'&&one.source!=='cell');
  assert.ok(other && !b.cardHtml(other).includes('<small>'),'negative: a card of another set draws no values under its name, as before');
  b.panel.card=''; b.caravan=()=>null; b.favorites=()=>null; bvm.AliasCatalogReader.PAGE.data=kept;
}
let replacements=0;
const focused={matches:()=>true,value:'65536',selectionStart:3,selectionEnd:3};
b.panel.root={contains:el=>el===focused,hidden:false,style:{},set innerHTML(value){replacements++}};
b.panel.doc={activeElement:focused,querySelector:()=>null};b.panel.shown=true;
b.panel.paint();b.panel.paint();assert.equal(replacements,0);assert.equal(focused.selectionStart,3);
b.panel.doc.querySelector=()=>({getBoundingClientRect:()=>({left:14,right:376,width:362,bottom:1100})});
b.panel.doc.defaultView={innerHeight:844,innerWidth:390};b.panel.paint();
assert.equal(b.panel.root.style.maxHeight,'600px');assert.equal(b.panel.root.style.top,'232px');
// The actual owner links light both a flag and its value; cache K/V is one parameter with two owners.
// The reveal moves the command box's own scroll alone, never the page (issue #13): scrollIntoView is never called.
const commandBox={scrollTop:0,scrollLeft:0,getBoundingClientRect:()=>({top:100,bottom:200,left:0,right:300})};
class LinkedNode {
  constructor(dataset) { this.dataset=dataset; this.lit=false; this.revealed=0; this.rect={top:120,bottom:132,left:10,right:80}; this.classList={toggle:(name,on)=>{this.lit=on}}; }
  closest(selector) {
    if (selector==='.launch-command') return this.dataset.launchOwner!==undefined ? commandBox : null;
    return this.dataset.launchField!==undefined && selector==='[data-launch-field]' || this.dataset.launchOwner!==undefined && selector==='[data-launch-owner]' ? this : null;
  }
  getBoundingClientRect() { return this.rect; }
  scrollIntoView() { this.revealed++; }
}
const context=new LinkedNode({launchField:'CTX_SIZE'}), kv=new LinkedNode({launchField:'CACHE_TYPE_K CACHE_TYPE_V'});
const tokens=['CTX_SIZE','CTX_SIZE','PARALLEL','CACHE_TYPE_K','CACHE_TYPE_K','CACHE_TYPE_V','CACHE_TYPE_V',''].map(owner=>new LinkedNode({launchOwner:owner}));
tokens[3].rect={top:240,bottom:252,left:10,right:80}; // below the command box: the reveal scrolls the box, not the page
b.panel.root={contains:node=>[context,kv,...tokens].includes(node),querySelector:()=>null,querySelectorAll:selector=>selector==='[data-launch-field]'?[context,kv]:selector==='[data-launch-owner]'?tokens:[]};
const shelf=b.panel.shelf;
shelf.hover(context);assert.deepEqual(tokens.map(token=>token.lit),[true,true,false,false,false,false,false,false]);
shelf.hover(kv);assert.deepEqual(tokens.map(token=>token.lit),[false,false,false,true,true,true,true,false]);
assert.equal(commandBox.scrollTop,52);assert.equal(tokens[3].revealed,0);shelf.hover(null);assert.ok(tokens.every(token=>!token.lit));
shelf.hover(tokens[0]);assert.ok(context.lit);assert.ok(!kv.lit);
shelf.focus(context);shelf.hover(kv);shelf.focus(null);assert.ok(tokens[3].lit && tokens[5].lit);
// #651 step 5.4c: a word of the line belongs to the alias the controller says wrote it (the preview's `aliases`, the row's
// data-launch-field), else to the field that owns it; a word neither names belongs to nothing — no flag table of the page's own guesses.
assert.deepEqual(LaunchParameterShelf.tokenOwners(['--ctx-size','4096','--other','x','--metrics'],['MODEL_FILE','MODEL_FILE','OTHER','OTHER',''],['context','context','','','']),
  ['context','context','OTHER','OTHER','']);
// The parameters stand in a grid the stage scrolls down (issue #104): the shelf keeps no sideways scroll and has no arrows to answer for.
shelf.hover(context);shelf.restore();assert.ok(tokens[0].lit && tokens[1].lit,'a drawing again lights the field the pointer is on');
assert.equal(typeof shelf.slide,'undefined');assert.equal(typeof shelf.buttons,'undefined');assert.equal('scroll' in shelf,false);
shelf.hover(null);
// Issue #207: the node «3 · Settings» says the memory ceiling of the very launch it builds — the same figure and the same words the cell
// form's RAM scale says (RamPlan.ceilingWords), asked by the same asking (/api/cell-ram-plan), of the same config a start keeps.
{
  const { escapeHtml } = await import('../static/js/utils.js');
  const { RamPlan } = await import('../static/js/ram-plan.js');
  const answer = { ok: true, runner: 'llama-server', ram: { reserveMiB: 47104, who: 'llama.cpp' }, headroomMiB: 2048,
    ceiling: { highMiB: 60096, maxMiB: 61120, totalMiB: 65536, raised: true, measured: true, needMiB: 59072 } };
  const plan = RamPlan.from(answer);
  const fed = (said, held) => { b.panel.ceiling = { key: JSON.stringify(b.launch()), state: 'fed' }; b.panel.ramAsk.said = said; b.panel.ramAsk.plan = held; return b.panel.ceilingHtml(); };
  assert.ok(b.panel.html().includes('data-t="machine-build-ceiling"'),
    'issue #207: the ceiling line stands in the node «3 · Settings» itself — the owner asked for it in this very form, not only in the full one');
  const whole = fed('plan', plan);
  assert.ok(whole.includes('data-t-state="ceiling"') && whole.includes(escapeHtml(plan.ceilingWords().text)) && whole.includes(escapeHtml(plan.ceilingWords().title)),
    'issue #207: the node says the ceiling in the very words the cell form says it — one rule (ceilingWords), not a second copy of the sentence');
  const empty = fed('none', null);
  assert.ok(empty.includes('data-t-state="none"') && empty.includes(escapeHtml(en.launchCeilingNoNeed)) && !/GB/.test(empty),
    'issue #207: an engine that weighs nothing of itself in the machine\'s memory is named in words — never a ceiling of nought and never silence');
  const broke = fed('failed', null);
  assert.ok(broke.includes('data-t-state="failed"') && broke.includes(escapeHtml(en.launchCeilingFailed)),
    'issue #207: a question that did not come through is said in words — the node does not go quiet as if there were nothing to say');
  const noMemory = fed('plan', RamPlan.from({ ...answer, ceiling: null }));
  assert.ok(noMemory.includes('data-t-state="memory"') && noMemory.includes(escapeHtml(en.launchCeilingMemoryUnsaid)),
    'issue #207: a promise the machine never paired with its memory is named as that absence — no share is drawn of a machine that never spoke');
  // The states before any answer: no whole launch to ask of, and a question still on its way.
  const bare = new MachineBuild(); bare.read = 'read'; bare.warnings = {};
  bare.html(line, 'box', { runners: { rows, gate: () => ({ ok: true }) } });
  const first = bare.panel.ceilingHtml();
  assert.ok(!bare.launch() && first.includes('data-t-state="incomplete"') && first.includes(escapeHtml(en.launchCeilingIncomplete)),
    'negative: no whole launch to ask of is said as the absence it is — the node invents no ceiling for an unfinished choice');
  bare.pick('engine', 'E1'); bare.pick('quant', line.files[0]);
  const going = bare.panel.ceilingHtml();
  assert.ok(going.includes('data-t-state="asking"') && going.includes(escapeHtml(en.launchCeilingAsking)),
    'issue #207: between the launch and its answer the node says the question is on its way, and promises nothing else meanwhile');
  // A changed window is asked again with the new figure: the node asks of the very config a start keeps.
  const waits = [], asked = [];
  b.panel.ramAsk.key = ''; b.panel.ramAsk.plan = null; b.panel.ramAsk.said = '';
  b.panel.ramAsk.timers = { setTimeout(fn) { waits.push(fn); return waits.length; }, clearTimeout() {} };
  // A launch on values says its window as a value: the ceiling is asked of the config with the role words of its values laid on it (`view`,
  // main.js launchConfig, AliasRoles.KEY) — the controller reads the window of such a build there, as of a saved build on values.
  const { AliasRoles } = await import('../static/js/alias-roles.js');
  const heldConfig = b.panel.deps.config;
  b.panel.deps.config = async (launch) => { const config = { ...launch.fields, RUNNER: launch.runner, MODEL_FILE: launch.file };
    return { config, values: launch.values, view: { ...config, [AliasRoles.KEY]: { context: String(launch.values.context ?? '') } } }; };
  // What the question says beside its config (issue #724): the engine ID, the values and the cell it plans.
  b.panel.ramAsk.call = async (path, opts) => { const body = JSON.parse(opts.body), sent = body.config;
    asked.push([sent[AliasRoles.KEY]?.context ?? null, sent.CTX_SIZE ?? null, body.engineId ?? null, body.values?.context ?? null, body.cellId ?? null]);
    return { ok: true, runner: 'llama-server', ram: null }; };
  b.panel.root = { hidden: false, style: {}, contains: () => false, querySelector: () => null, set innerHTML(value) { this.html = value; } };
  b.edit('context', 131072);
  b.panel.commandKey = ''; // in the page a changed launch redraws the node and the command is read again
  await b.panel.readCommand();
  await new Promise((done) => setImmediate(done));   // the config read comes through: the ceiling question is on its way
  assert.ok(b.panel.ceilingHtml().includes('data-t-state="asking"'), 'the new question is on its way the moment the launch changed');
  assert.equal(waits.length, 1, 'one question per changed launch — the node does not ask twice for one change');
  waits.shift()();
  await new Promise((done) => setImmediate(done)); await new Promise((done) => setImmediate(done));
  assert.deepEqual(asked, [['131072', '', 'E1', b.launch().values.context, '']],
    'issue #207: the ceiling is asked of the launch as it is now — the window the operator just typed, in the role words of the config a '
    + 'start keeps (#651 step 5.4c: a value, not the field CTX_SIZE); issue #724: with the engine ID the build window put it on and the '
    + 'values its save sends, as the cell window asks (#712), so the controller sets aside only a running copy on that engine ID — and '
    + 'no cell: the build is not made yet');
  assert.ok(b.launch().values.context === 131072, 'the values sent are the launch\'s own, the window just typed');
  b.panel.deps.config = heldConfig;
  assert.ok(b.panel.ramAsk.said === 'none' && b.panel.ceilingHtml().includes('data-t-state="none"'),
    'issue #207: when the answer comes the node redraws by itself and says the state it answered with');
  // One fact, one place: the node reads the figure through the shared rule and never counts gigabytes itself.
  const panelSource = readFileSync(new URL('../static/js/launch-settings.js', import.meta.url), 'utf8');
  const planSource = readFileSync(new URL('../static/js/ram-plan.js', import.meta.url), 'utf8');
  assert.ok(panelSource.includes('.ceilingLine()') && planSource.includes('this.plan.ceilingWords()') && !panelSource.includes('formatSizeGb'),
    'issue #207: the node\'s line is the asking\'s ceilingLine() (ceilingWords() inside it); no second arithmetic of the ceiling lives in the page (it would be a second copy of the fact)');
}
// A stored block is per model, shared with another machine, and cannot be bypassed by a direct pick or carry's put. The engine IDs are
// the grid's (issue #720), an engine a tile (issue #748): the contract's four and one each for an engine of its own weights, one with no editor tab
// and one that once took no file — none of them refused for that: only the owner's block and what the controller refuses too refuse an ID. The
// block is a press of the tile's «⋯»; while nobody read which engines are blocked no ID can be picked, and that is said once, over the tiles.
const WIDER={...ALIASES,engineIds:[...ALIASES.engineIds,{number:'E5',engine:'self'},{number:'E6',engine:'own'},{number:'E7',engine:'incompatible'}]};
bvm.AliasCatalogReader.PAGE.data=WIDER;
const blocked=new MachineBuild();blocked.read='read';
blocked.show('engine');
const drawn=()=>blocked.html(line,'other-box',{runners:{rows:[...rows,{id:'self',sharedPicker:'ignored'},{id:'own',editorTab:false},{id:'incompatible'}],gate:()=>({ok:true})}});
// The tile of an engine as the page draws it, and the item of its «⋯» that blocks it: whether it is there, what it says, whether it is shut.
const tileOf=(engine)=>drawn().split('data-t="engine-tile" ').find(one=>one.startsWith(`data-t-id="${engine}"`))||'';
const blockOf=(engine)=>{const item=(tileOf(engine).match(/<button[^>]*data-launch-warning="[^"]*"[^>]*>[\s\S]*?<\/button>/)||[''])[0];
  return item&&{says:item.replace(/<[^>]*>/g,'').trim(),shut:/ disabled/.test(item)};};
drawn();
assert.equal(blocked.pick('engine','E1'),false); // Unknown choices cannot appear as permission.
blocked.read='failed';assert.equal(blocked.pick('engine','E1'),false);
assert.ok(drawn().includes('data-launch-retry')&&drawn().includes(en.machineBuildEnginesUnread)&&blockOf('strata')==='',
  'the blocks could not be read: that is said over the tiles with the press that asks again, and no block is offered');
blocked.read='read';
blocked.warnings={Model:{strata:true}};
assert.equal(blocked.engines().length,7);
assert.deepEqual(blocked.engines().map(card=>card.key),['E1','E2','E3','E4','E5','E6','E7']);
assert.equal(blocked.engines().find(card=>card.key==='E3').ok,false,'Basalt\'s engine is none of this registry: its ID is no launch');
assert.equal(blocked.pick('engine','E4'),false);
assert.equal(blocked.put('engine','E4'),false);
assert.equal(blocked.press('engine','E4'),false);
assert.equal(blocked.pick('engine','E5'),true);
assert.deepEqual((({ok,refusal,ownModel})=>[ok,refusal,ownModel])(blocked.engines().find(card=>card.key==='E5')),[true,'',true],'an engine of its own weights says so, and is not refused');
assert.ok(tileOf('self').includes(en.engineTileOwnModel)&&!tileOf('incompatible').includes(en.engineTileOwnModel),'its tile says it picks its model itself; negative: another engine\'s does not');
assert.equal(blocked.pick('engine','E6'),true);
assert.equal(blocked.pick('engine','E7'),true);
assert.ok(tileOf('strata').includes('data-t-state="blocked"')&&tileOf('strata').includes(en.engineTileBlocked)&&/data-build-key="E4"[^>]* aria-disabled="true"/.test(tileOf('strata')));
assert.ok(!tileOf('llama-server').includes('data-t-state="blocked"')&&!tileOf('llama-server').includes('aria-disabled'),'negative: an engine nobody blocked is open');
blocked.engineBlock('Other','llama-server',true);
blocked.engineBlock('Model','llama-server',true);
assert.deepEqual(blocked.engines().map(card=>[card.key,card.unwanted]).slice(0,2),[['E1',true],['E2',false]],
  'issue #720: a blocked engine\'s ID keeps its place in the grid — the marks and the machine order it — and stands red');
blocked.engineBlock('Model','llama-server',false);
assert.equal(blocked.pick('engine','E1'),true);
blocked.step='quant';blocked.engineBlock('Model','llama-server',true);
assert.deepEqual([blocked.picked.engine,blocked.step],['','engine'],'the engine picked is blocked: it leaves the launch, and the stage shows where another is picked, whichever step it stood on');
blocked.engineBlock('Model','llama-server',false);
assert.equal(blocked.pick('engine','E1'),true);
blocked.pick('quant',line.files[0]);assert.ok(blocked.launch());
blocked.warnings.Model['llama-server']=true;assert.equal(blocked.launch(),null); // A stale held card cannot launch a now-blocked engine.
delete blocked.warnings.Model['llama-server'];
let stored={Model:{strata:true}};let writes=[];
blocked.panel.deps.admin=()=>true;
blocked.panel.deps.write=async(path,body)=>{writes.push({path,...body});stored={...stored,[body.model]:{...stored[body.model],[body.runner]:body.unwanted}}};
blocked.ask=async()=>({sets:[],warnings:stored});
const toggle={dataset:{launchWarning:'llama-server'},disabled:false};
await blocked.panel.blockEngine(toggle);
assert.deepEqual(writes,[{path:'/api/model-runner-warning',model:'Model',runner:'llama-server',unwanted:true}]);
assert.equal(blocked.picked.engine,'');assert.equal(blocked.picked.quant,line.files[0]);assert.equal(blocked.step,'engine');assert.equal(blocked.launch(),null);
assert.equal(blocked.pick('engine','E1'),false);
await blocked.panel.blockEngine(toggle);assert.equal(blocked.pick('engine','E1'),true);assert.ok(blocked.launch());
blocked.panel.deps.admin=()=>false;await blocked.panel.blockEngine(toggle);assert.equal(writes.length,2);
// The builder asks who looks as the panel does (machine-build.js `bind`): one word of the page for both.
blocked.admin=()=>blocked.panel.deps.admin();
assert.equal(blockOf('strata'),'','negative: a person who is no administrator is offered no block');
blocked.panel.deps.admin=()=>true;
assert.deepEqual([blockOf('strata'),blockOf('llama-server')],[{says:en.launchEngineUnblock,shut:false},{says:en.machineBuildBlockEngine,shut:false}],
  'the item says what it does now: a blocked engine is let go, another is blocked');
assert.ok(!/data-build-key="E[17]"[^>]* aria-disabled/.test(drawn()),'the engines nobody blocked are there to pick');
// Polling may replace the button during a write. A second button must not send the same pending choice again.
let finishWrite;
blocked.panel.deps.write=async(path,body)=>{writes.push({path,...body});await new Promise(resolve=>{finishWrite=resolve});stored={...stored,[body.model]:{...stored[body.model],[body.runner]:body.unwanted}}};
const pending=blocked.panel.blockEngine(toggle);
await blocked.panel.blockEngine({dataset:{launchWarning:'llama-server'},disabled:false});
assert.equal(writes.length,3);assert.equal(blocked.panel.blocking.size,1);
assert.deepEqual([blockOf('llama-server').shut,blockOf('strata').shut],[true,false],'while the word is on its way its item is shut, whatever draws the page; negative: another engine\'s is not');
finishWrite();await pending;assert.equal(blocked.panel.blocking.size,0);assert.equal(blockOf('llama-server').shut,false);
globalThis.__fields={toast:{textContent:'',classList:{add(){},remove(){}}}};
blocked.panel.deps.write=async()=>{throw new Error('Save failed')};
await blocked.panel.blockEngine(toggle);
assert.equal(globalThis.__fields.toast.textContent,'Save failed');
assert.equal(blocked.engineState('Model','llama-server'),'blocked');
assert.ok(blocked.panel.blocking.size===0&&blockOf('llama-server').says===en.launchEngineUnblock&&!blockOf('llama-server').shut,'a word that did not go leaves the block as it was, and the item to press again');
globalThis.__fields={};
bvm.AliasCatalogReader.PAGE.data=ALIASES;
const unknown=new MachineBuild();unknown.ask=async()=>({sets:[]});
unknown.html(line,'box',{runners:{rows,gate:()=>({ok:true})}});await unknown.readOnce();
assert.equal(unknown.read,'failed');assert.equal(unknown.warnings,null);assert.equal(unknown.pick('engine','E1'),false);
// The same live root moves into the reserved slot on the settings step; a page drawing remounts it, not its inputs.
const embedded=new MachineBuild();embedded.read='read';embedded.warnings={};
embedded.html(line,'box',{runners:{rows,gate:()=>({ok:true})}});
embedded.pick('engine','E1');embedded.pick('quant',line.files[0]);embedded.step='params';
const makeSlot=()=>({hasAttribute:name=>name==='data-launch-workspace-params',appendChild(node){node.parentElement=this;}});
let slot=makeSlot(),writesToRoot=0;
const body={appendChild(node){node.parentElement=this;}};
const liveRoot={hidden:false,style:{},classList:{toggle(){}},setAttribute(){},contains:()=>false,parentElement:body,getBoundingClientRect:()=>({height:200}),set innerHTML(html){writesToRoot++;this.html=html;}};
const builderAnchor={getBoundingClientRect:()=>({left:30,top:100,bottom:206,right:1000,width:970})};
const embeddedDoc={body,activeElement:null,defaultView:{innerWidth:1280,innerHeight:900},querySelector:selector=>selector==='[data-launch-workspace-params]'?slot:selector==='[data-t="machine-build"]'?builderAnchor:null,querySelectorAll:()=>[]};
embedded.panel.root=liveRoot;embedded.panel.doc=embeddedDoc;embedded.panel.deps.admin=()=>true;
embedded.panel.commandKey=JSON.stringify(embedded.launch());embedded.panel.mounted(embeddedDoc);
assert.ok(embedded.panel.shown&&embedded.panel.inline&&liveRoot.parentElement===slot&&!liveRoot.hidden);
assert.ok(liveRoot.html.includes('machine-build-command')&&!liveRoot.html.includes('data-launch-close'));
const firstWrites=writesToRoot;slot=makeSlot();embedded.panel.mounted(embeddedDoc);
assert.equal(embedded.panel.root,liveRoot);assert.equal(liveRoot.parentElement,slot);assert.equal(writesToRoot,firstWrites);
embedded.show('engine');embedded.panel.mounted(embeddedDoc);assert.ok(liveRoot.hidden);
embedded.show('params');embedded.panel.mounted(embeddedDoc);assert.ok(embedded.panel.inline&&embedded.panel.shown&&!liveRoot.hidden);
embedded.panel.dismiss();assert.ok(!liveRoot.hidden); // Escape is not a close action for a permanent section.
// The card of a set opens in the same slot, and another step closes it: the engine's step has no window of this panel (issue #748: an engine's
// own small window is gone, its tile has a «⋯»).
embedded.panel.showCard('defaults');assert.ok(embedded.panel.inline&&liveRoot.parentElement===slot&&!liveRoot.hidden&&liveRoot.html.includes('data-launch-close'));
embedded.show('engine');embedded.panel.mounted(embeddedDoc);assert.ok(liveRoot.hidden&&embedded.panel.card==='','another step closes the card of a set');
embedded.show('params');embedded.panel.mounted(embeddedDoc);assert.ok(embedded.panel.shown&&!liveRoot.hidden,'and the settings are back with their step');
// A saved assembly's nodes are its own: its engine is read in the stage's card, its settings are the cell's (cell-settings.js) — never this panel's.
for(const node of ['engine','params']){embedded.inspected='c1';embedded.nodes.set('c1',node);embedded.panel.open();embedded.panel.mounted(embeddedDoc);
  assert.ok(liveRoot.hidden,`negative: the panel of a new launch does not stand over the ${node} node of a saved assembly`);}
embedded.inspected="";
// The detached draft survives preset browsing, explicit none, engine switches and a fresh browser session.
const { LaunchPreferences } = await import('../static/js/launch-preferences.js');
const { LaunchSetNames } = await import('../static/js/launch-set-names.js');
const { LaunchModel } = await import('../static/js/launch-model.js');
const { LaunchSetEditor } = await import('../static/js/launch-set-editor.js');
const storage = { rows:new Map(),getItem(key){return this.rows.get(key) ?? null},setItem(key,value){this.rows.set(key,value)} };
const fresh = () => {
 const build=new MachineBuild();build.read='read';build.warnings={};build.defaults=()=>({});build.makerNow={Model:{temperature:1}};
 build.html(line,'box',{runners:{rows,gate:()=>({ok:true})}});build.pick('engine','E1');build.pick('quant',line.files[0]);return build;
};
const draft=fresh();draft.preferences.attach('alice',()=>storage);
draft.pick('params','defaults');draft.edit('context',5000);draft.edit('temperature',.4);
const last=JSON.stringify(draft.preferences.draft('Model','llama-server'));
draft.pick('params','maker');assert.equal(JSON.stringify(draft.preferences.draft('Model','llama-server')),last);
assert.equal(draft.application().values.temperature,1);
draft.pick('params','draft');assert.equal(draft.launch().values.context,5000);assert.equal(draft.application().values.temperature,.4);
draft.unpick('params');assert.deepEqual(draft.application().values,{});assert.equal(draft.launch().fields.TEMPERATURE,undefined);
assert.equal(JSON.stringify(draft.preferences.draft('Model','llama-server')),last);
assert.equal((draft.panel.html().match(/data-launch-field=/g)||[]).length,0);
assert.ok(draft.panel.html().includes('data-launch-add') && !draft.panel.html().includes('data-launch-slide'),'the actions stand, the old shelf\'s ‹ › arrows do not');
// No value set: the panel says so in words where the values would stand, never an empty box (the live page, 2026-11-15); a value set, no such words.
assert.ok(draft.panel.html().includes('<p class="launch-fields-none" data-t="machine-build-values" data-t-state="none">'),'no value set is said in words');
const reopened=fresh();reopened.preferences.attach('alice',()=>storage);reopened.pick('params','draft');
assert.equal(reopened.launch().values.context,5000);
reopened.removeParameter('context');assert.equal(reopened.application().values.context,undefined);assert.equal(reopened.launch().values.context,undefined);
assert.equal(LaunchSetNames.of({source:'owner',values:{context:5000}},draft),'window 5000');
assert.equal(LaunchSetNames.of({source:'owner',values:{context:32768}},draft),'window 32k');
assert.equal(LaunchSetNames.of({source:'owner',name:'Mine',values:{context:5000}},draft),'Mine');
// An engine with no engine ID of this catalog — the launch's engine (`runner`) is its, the ID picked none of its.
const onEngine=(runner,row)=>Object.create(draft,{runner:{value:runner},picked:{value:{engine:'',quant:'',params:''}},row:{value:()=>row}});
assert.equal(LaunchSetNames.of({source:'caravan',values:{}},onEngine('nothing',{id:'nothing',roleFields:{context:['CTX_SIZE']}})),'Basic');
assert.equal(LaunchSetNames.of({source:'caravan',values:{}},onEngine('inferssd',{id:'inferssd',roleFields:{context:['CTX_SIZE']},launcherArgs:['--context','32768']})),'window 32k');
// Issue #363 named a set by its package's legacy settings in the order written; the page reads no carriers of a registry row now (#651 step
// 5.4c, 5.5 takes them off): the values after the window name a set in the cards' one order (DefaultCard.order) — the slots and the KV cache
// by their roles, then the order of /params —, less what the caravan sets under the set anyway, two at most.
assert.equal(LaunchSetNames.of({source:'owner',values:{context:32768,temperature:.4,thinking:true,parallel:4}},draft),'window 32k · Parallel requests 4',
  'the slots by their role before the values of /params');
assert.equal(LaunchSetNames.of({source:'owner',values:{temperature:.4,thinking:true,parallel:1}},draft),'window 128k · Thinking mode On',
  'negative: the slots the caravan sets under the set anyway tell nothing of it; the window unsaid is the model\'s own');
// Finding 2 on !1149: the window of a set is read by the alias that holds the role of the window, whatever its ID. The caravan's ready
// aliases have IDs of their own (`u-…`): a window read by the ID `context` was found nowhere, and the card «По умолчанию» and the card
// beside it both read «Basic».
{
  const held = { ...ALIASES, aliases: ALIASES.aliases.map((alias) => alias.id === 'context' ? { ...alias, id: 'u-window' } : alias),
                 roles: ALIASES.roles.map((role) => role.id === 'context' ? { ...role, holder: 'u-window' } : role) };
  bvm.AliasCatalogReader.PAGE.data = held;
  assert.equal(LaunchSetNames.of({source:'owner',values:{'u-window':32768}},draft),'window 32k','finding 2: the window by its holder, u-window');
  assert.equal(LaunchSetNames.of({source:'owner',values:{context:32768}},draft),'window 128k',
    'finding 2, negative: a value under an ID no alias has is no window of the set — the model\'s own window stands');
  assert.equal(LaunchSetNames.unbuilt({key:'set:x',values:{'u-window':8192}},DefaultCard.catalog()),'window 8k',
    'finding 2: a card no builder places reads its window by the holder too');
  bvm.AliasCatalogReader.PAGE.data = ALIASES;
}
// Issue #720: no group of engines is kept per person any more — the grid's order is the marks' and the machine's —; the owner's block of
// an engine for the model refuses its ID's card.
draft.engineBlock('Model','strata',true);assert.equal(draft.pick('engine','E4'),false);
draft.engineBlock('Model','strata',false);assert.equal(draft.pick('engine','E4'),true);
const otherUser=new LaunchPreferences();otherUser.attach('bob',()=>storage);assert.equal(otherUser.draft('Model','llama-server'),null);
draft.preferences.attach('bob',()=>storage);assert.equal(draft.preferences.draft('Model','llama-server'),null);
const broken=new LaunchPreferences();storage.rows.set('caravan.launch.v1:broken','{corrupt');
assert.equal(broken.attach('broken',()=>storage),false);broken.returnTo('h1',{model:'M',picked:{engine:'',quant:'',params:''},step:'engine'});assert.equal(storage.rows.get('caravan.launch.v1:broken'),'{corrupt');
const denied=new LaunchPreferences();assert.equal(denied.attach('private',()=>{throw Error('denied')}),false);
const quota=new LaunchPreferences();quota.attach('quota',()=>({getItem:()=>null,setItem:()=>{throw Error('full')}}));
assert.equal(quota.remember('Model','llama-server',{values:{context:5000},fields:{},runner:'llama-server',baseId:''}),false);
assert.equal(quota.state,'failed');assert.equal(quota.draft('Model','llama-server').values.context,5000);
// An incompatible choice binds the explicit file; a runner's default model must never take its place.
const registry=JSON.parse(readFileSync(new URL('../contract/controller.json',import.meta.url),'utf8')).runners;
for(const id of ['llama-server','strata','transcribe','gr00t','vllm']) {
 const row=registry.find(row=>row.id===id);const config=LaunchModel.config({RUNNER:'whisper',MODEL_FILE:'wrong',VLLM_MODEL:'wrong'},row,line.files[0]);
 assert.equal(config.RUNNER,id);assert.equal(config[row.modelField],line.files[0]);
}
for(const id of ['voice-clone','custom','ollama','lmstudio','whisper','moonshine','translate']) assert.throws(()=>LaunchModel.config({RUNNER:id},registry.find(row=>row.id===id),line.files[0]));
// Issue #440: a carrier's file is a folder of its package's table of models (`table`), and its field carries that row's word — whisper's
// size, NLLB's repository, Moonshine's language — by the engine's registry row, not by a catalog of the page's own for each of the three.
const carrierOf=(id,file)=>{const config=LaunchModel.config({RUNNER:'llama-server'},registry.find(row=>row.id===id),file);return [config.RUNNER,config[registry.find(row=>row.id===id).modelField]];};
assert.deepEqual(carrierOf('whisper','faster-whisper-small/Systran/default'),['whisper','small']);
assert.deepEqual(carrierOf('whisper','faster-distil-whisper-large-v3/Systran/default'),['whisper','distil-large-v3']);
assert.deepEqual(carrierOf('translate','nllb-200-3.3B/facebook/default'),['translate','facebook/nllb-200-3.3B']);
assert.deepEqual(carrierOf('moonshine','small-streaming-es/moonshine-ai/quantized_26_08_24'),['moonshine','es']);
// Negative: a cache of before is no file of the library's list since #436; `moonshine/es` was the page's own word for a language; an unlisted
// repository's folder is no row of the table (the controller's list names it no runner, ModelTables::at); a folder of another engine's
// table is not this one's model. Each binds nothing, so the engine's default weights never stand in for the file.
for(const [id,file] of [['whisper','whisper/models--Systran--faster-whisper-small'],['translate','translate/models--facebook--nllb-200-distilled-600M'],
  ['translate','translate/models--someone--nllb-finetune'],['translate','nllb-finetune/someone/default'],['moonshine','moonshine/es'],
  ['whisper','nllb-200-3.3B/facebook/default']]) assert.throws(()=>LaunchModel.config({},registry.find(row=>row.id===id),file),Error,`${id}: ${file}`);
// Saving a viewed preset must not clear a different detached draft.
const saving=fresh();saving.edit('context',5000);saving.pick('params','maker');let saveOptions;
saving.panel.editor={open:options=>{saveOptions=options}};saving.panel.deps.admin=()=>true;
const saveAction={hasAttribute:name=>name==='data-launch-save',closest:selector=>selector.includes('[data-launch-save]')?saveAction:null};
saving.panel.clicked({target:saveAction});saveOptions.saved();assert.ok(saving.preferences.draft('Model','llama-server'));
saving.pick('params','draft');saving.panel.clicked({target:saveAction});saveOptions.saved();assert.equal(saving.preferences.draft('Model','llama-server'),null);
// Failed save leaves the draft intact and allows retry. Clearing happens only after success.
let saved=0;const submit={disabled:false},error={textContent:''};
const editor=new LaunchSetEditor({doc:{},catalog:()=>DefaultCard.catalog(),admin:()=>true,write:async()=>{throw Error('offline')},reload:async()=>{}});
editor.mode='set';editor.row={id:'s-new',source:'owner'};editor.readValues=()=>({context:5000});editor.saved=()=>saved++;
editor.dialog={querySelector:selector=>selector==='[name="name"]'?{value:''}:selector==='.launch-error'?error:submit};
assert.equal(await editor.save(),false);assert.equal(saved,0);assert.equal(submit.disabled,false);assert.equal(error.textContent,'offline');
let written;editor.write=async(path,row)=>{written=row;return {set:row}};editor.destroy=()=>{editor.dialog=null};
assert.equal(await editor.save(),true);assert.equal(saved,1);assert.equal(written.name,'');
// An alias of the operator's own (/params) is a value of the launch as any other: drawn by its ID and sent by its command, which the
// controller lays into the line — the page writes no EXTRA_ARGS for it (#651 step 5.4c).
{
  const custom={id:'u-dry',name:'Dry',comment:'',group:'tabChat',place:99,template:{type:'number'},commands:{E1:{words:['--dry-multiplier','{v}']}}};
  bvm.AliasCatalogReader.PAGE.data={...ALIASES,aliases:[...ALIASES.aliases,custom]};
  const flags=fresh();flags.addParameters({'u-dry':.7});
  assert.ok(flags.panel.html().includes('data-launch-field="u-dry"'));
  assert.ok(!flags.panel.html().includes('data-t="machine-build-values"'),'negative: a panel with values says no words of an empty set');
  assert.deepEqual([flags.launch().values['u-dry'],flags.application().fields.EXTRA_ARGS],[.7,undefined],
    'the own alias goes as its value; negative: no own words are written for it');
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
}
// Issue #122: a set taken from an assembly is the launch's settings whole. On an engine ID that starts from its fields (here llama.cpp's
// E1 read so) the card is the assembly's fields: a switch the assembly left to the engine stays empty in the launch, not the caravan's
// "1"; a set of values alone stands over the caravan's defaults — and takes no field itself (#651 R1).
{
  bvm.AliasCatalogReader.PAGE.data={...ALIASES,engineIds:BV.engineIds};
  const own=fresh();own.sets=b.sets;
  own.html({...line,launches:[{cellId:'c22007',slotConfig:{RUNNER:'llama-server',MODEL_FILE:line.files[0],CTX_SIZE:'5000',CACHE_PROMPT:''}}]},'box',{runners:{rows,gate:()=>({ok:true})}});
  assert.ok(own.pick('params','cell:c22007'));
  assert.deepEqual(own.launch().under,{},'#651 step 5.4c: a launch of an assembly\'s exact settings stands on no defaults of the caravan');
  assert.equal(own.settings().fields.CACHE_PROMPT,'','the assembly left the prompt cache to the engine, and so does the launch');
  assert.deepEqual([own.launch().fields.CACHE_PROMPT,own.launch().fields.CTX_SIZE],['','5000'],'and its window is its field: the ID starts from them');
  assert.equal(LaunchCards.name(own.held.params,own),'window 5000','finding 2: its card is named by its window field, read by the role');
  assert.equal(LaunchCards.name({source:'cell',runner:'strata',key:'cell:x',fields:{CTX_SIZE:'6000'},values:{}},own),'window 128k',
    'negative: the card of another engine\'s assembly gives no window of its field here: the model\'s window names it');
  // An ID where no alias holds the window: the card's window is its field all the same, as the controller starts it.
  bvm.AliasCatalogReader.PAGE.data={...ALIASES,engineIds:BV.engineIds,aliases:ALIASES.aliases.map(alias=>alias.id!=='context'?alias
    :{...alias,commands:Object.fromEntries(Object.entries(alias.commands).filter(([id])=>id!=='E1'))})};
  assert.equal(LaunchCards.name(own.held.params,own),'window 5000','finding 2: no alias holds the window on E1, and the card says its field');
  bvm.AliasCatalogReader.PAGE.data={...ALIASES,engineIds:BV.engineIds};
  assert.ok(own.pick('params','set:s-test'));
  assert.equal(own.settings().fields.CACHE_PROMPT,'1','negative: a set of values alone stands over the caravan\'s defaults');
  assert.equal(own.launch().fields.CTX_SIZE,'','#651 R1: the set\'s window is written into no field of an ID on fields');
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
}
// #651 R3: on an engine ID that starts from its values, an assembly that still stands on its fields is no card to launch from — its card is
// unavailable, and its words name the way onto values, the assembly's own Settings tab (BuildDraft). The page makes up no values out of
// fields. An assembly on values — what that way leaves — is a card of its values whole: picked, it launches with them, nothing under them.
{
  const own=fresh();own.sets=b.sets;
  own.html({...line,launches:[{cellId:'c22007',slotConfig:{RUNNER:'llama-server',MODEL_FILE:line.files[0],CTX_SIZE:'5000',CACHE_PROMPT:''}},
    {cellId:'c22008',slotConfig:{RUNNER:'llama-server',MODEL_FILE:line.files[0],CTX_SIZE:'5000'},slotValues:{context:'5000',jinja:false}}]},
    'box',{runners:{rows,gate:()=>({ok:true})}});
  const onFields=own.cards('params').find(card=>card.key==='cell:c22007');
  const words=en.launchCardOnFields.replace('{id}','E1');
  assert.ok(onFields && onFields.ok===false && onFields.why===words && own.cardHtml(onFields).includes(words.slice(0,40)),
    `#651 R3: the card of an assembly on fields of a moved engine is unavailable and says the way onto values (${JSON.stringify(onFields?.why)})`);
  assert.equal(own.pick('params','cell:c22007'),false,'#651 R3: and it is not picked');
  assert.equal(LaunchCards.name(onFields,own),'window 5000',
    'finding 2: the card of an assembly on fields is named by its own window — the field of the role of the window —, not by the model\'s');
  assert.ok(own.pick('params','cell:c22008'),'#651 R3, negative: the assembly on values is picked');
  assert.deepEqual([own.launch().values,own.launch().under,own.launch().exact],[{context:'5000',jinja:false},{},true],
    '#651 R3: it launches with its values whole, nothing of the caravan\'s under them');
  assert.equal(own.panel.source('context').cls,'is-set','its values\' source is the assembly');
  bvm.AliasCatalogReader.PAGE.data=null;
  // Unread, the two assemblies of one window are one card (MachineBuild.distinct): which of them stands on values is not known.
  const unread=own.cards('params').filter(card=>card.source==='cell');
  assert.ok(unread.length===1 && unread[0].ok===false && unread[0].why===bvm.AliasCatalogReader.PAGE.unreadWords(),
    `negative: while the aliases are not read, the card says so and is not taken (${JSON.stringify(unread.map(card=>[card.key,card.why]))})`);
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
}
// #651 step 5.4d: the card «По умолчанию» asks what the caravan sets at a new start of the launch whatever card is picked: an assembly's
// exact settings are asked as no assembly's own — not exact, the caravan's defaults under them, which the exact launch itself stands on
// none of. An engine of no llama.cpp config stands on none of the caravan's defaults, even one that carries a field of them.
{
  const own=fresh();own.sets=b.sets;
  own.html({...line,launches:[{cellId:'c22007',slotConfig:{RUNNER:'llama-server',MODEL_FILE:line.files[0]},slotValues:{context:'5000'}}]},'box',{runners:{rows,gate:()=>({ok:true})}});
  assert.ok(own.pick('params','cell:c22007'));
  const asked=[];own.caravan=(launch)=>{asked.push(launch);return {state:'values',id:'E1',values:{}};};
  own.cards('params');
  assert.ok(own.launch().exact && asked.length>0);
  assert.equal(asked.at(-1).exact,false,'#651 step 5.4d: a launch of an assembly\'s exact settings is asked as no assembly\'s own');
  assert.ok(Object.keys(own.underValues()).length>0,'the caravan has defaults for llama.cpp');
  assert.deepEqual(asked.at(-1).under,own.underValues(),'and they stand under it, though the exact launch itself stands on none of them');
  bvm.AliasCatalogReader.PAGE.data={...ALIASES,engineIds:[...ALIASES.engineIds,{number:'E5',engine:'other'}]};
  const other=fresh();
  other.html(line,'box',{runners:{rows:[...rows,{id:'other',roleFields:{parallel:['PARALLEL']}}],gate:()=>({ok:true})}});
  assert.ok(other.pick('engine','E5'));
  assert.deepEqual(other.underValues(),{},
    '#651 step 5.4d, negative: an engine of no llama.cpp config stands on none of the caravan\'s defaults, even one that carries a field of them');
  // vLLM's ID starting from its values, its roles in the fields of llama.cpp's table, and an alias of the window and of the slots on it:
  // the caravan's defaults are still none of its, and the card «По умолчанию» gives it no window of 0 — vLLM reads a window of 0 as said,
  // a line of `--max-model-len 0` (Runner::zero_window).
  bvm.AliasCatalogReader.PAGE.data={...ALIASES,engineIds:BV.engineIds.map(row=>({...row,fromCommands:['E1','E2'].includes(row.number)}))};
  const vllm=fresh();
  vllm.html(line,'box',{runners:{rows:rows.map(row=>row.id==='vllm'?{...row,roleFields:{context:['CTX_SIZE'],parallel:['PARALLEL']}}:row),gate:()=>({ok:true})}});
  assert.ok(vllm.pick('engine','E2') && vllm.launchAliases()?.number==='E2' && vllm.launchAliases()?.fromCommands===true);
  assert.deepEqual([vllm.underValues(),vllm.defaultValues()],[{},{}],
    '#651 R2, negative: an engine outside llama.cpp\'s config, on an ID of values with the roles\' aliases, gets no default of the caravan and no window of 0');
  // #653: the yellow line of a new assembly on vLLM with its usual settings, the window and the requests at once. The words are the ones a
  // person reads: with the list of vLLM's flags read, none is said unknown; with a flag the list lacks, that flag alone; with a help that
  // was no list (the scout says it failed) or none at all, the flags are not known, and nothing is said against any of them.
  vllm.addParameters({context:32768,parallel:4});
  const warned=(row)=>{
    vllm.flags=row===undefined?{}:{box:{vllm:row}};
    const said=vllm.panel.html().match(/<p class="launch-sub">([^<]*build[^<]*)<\/p>(?:<p class="launch-warning">([^<]*)<\/p>)?/);
    return [said?.[1],said?.[2]];
  };
  const LIST=['--gpu-memory-utilization','--help','--max-model-len','--max-num-seqs'];
  assert.deepEqual(warned({state:'read',flags:LIST}),[en.launchFlagsHost,undefined],'#653: vLLM knows its usual settings, and no yellow line says otherwise');
  assert.deepEqual(warned({state:'read',flags:LIST.filter(flag=>flag!=='--max-num-seqs')}),
    [en.launchFlagsHost,'The checked build does not know --max-num-seqs. The assembly may fail to start.'],
    '#653: a flag the engine really lacks is named, as before, and it alone');
  assert.deepEqual([warned({state:'failed',error:'its help shows the way to the list'}),warned({state:'absent'}),warned(undefined)],
    Array(3).fill([en.launchFlagsUnread,undefined]),'#653, negative: where the list was not read, the flags are not known, and no yellow line stands');
  const llama=fresh();
  llama.html(line,'box',{runners:{rows,gate:()=>({ok:true})}});
  assert.ok(llama.pick('engine','E1'));
  assert.deepEqual(llama.defaultValues(),{...UNDER,context:0},'and llama.cpp\'s card «По умолчанию» gives the defaults by role and the trained window');
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
}
// #556: the builder's «Add to this run» offers what the model of the launch takes, of the aliases with a command on the engine ID the
// launch is put on (#651 step 5.4c). Loop is a Qwen4 build's alone (cell-config.js Qwen4Build, asked by the role the alias holds); every
// other alias of the ID is offered as before. An ID that starts from its fields takes no value of a run (R1): nothing is offered, and the
// picker says why — never a value offered that the launch then names as not sent.
{
  const registry=JSON.parse(readFileSync(new URL('../contract/controller.json',import.meta.url),'utf8')).runners;
  const BUILD=JSON.parse(readFileSync(new URL('./fixtures/strata-qwen4-places.json',import.meta.url),'utf8')).sets.compact.find(path=>path.endsWith('.strata'));
  const PACK=JSON.parse(readFileSync(new URL('../contract/runner_lines.json',import.meta.url),'utf8')).lines.find(line=>line.runner==='strata').config.MODEL_FILE;
  // The panel's own picker, on a page that keeps what it was drawn with: the ids it offers are the rows of its dialog.
  const dialogs=[];
  const doc={body:{appendChild:d=>dialogs.push(d)},createElement:()=>({open:false,setAttribute(){},addEventListener(){},showModal(){},close(){},remove(){},querySelectorAll:()=>[],querySelector:()=>({textContent:'',focus(){}})})};
  const offered=(file)=>{
    const launch=new MachineBuild();launch.read='read';launch.warnings={};launch.defaults=()=>({});
    const built=[MachineModels.build({path:file,sizeGb:8})];
    launch.html({name:'Model',builds:built,files:[built[0].file],sizes:[8],launches:[],window:{}},'box',{runners:{rows:registry,gate:()=>({ok:true})}});
    launch.pick('engine','E4');launch.pick('quant',built[0].file);
    launch.panel.editor=new LaunchSetEditor({doc,catalog:()=>DefaultCard.catalog(),admin:()=>true,write:async()=>({}),reload:async()=>{}});
    const action={hasAttribute:name=>name==='data-launch-add',closest:selector=>selector.includes('[data-launch-add]')?action:null};
    launch.panel.clicked({target:action});
    const html=dialogs.at(-1).innerHTML;
    return {ids:[...html.matchAll(/data-set-id="([^"]+)"/g)].map(m=>m[1]).sort(),onFields:html.includes(en.launchSetOnFields)};
  };
  bvm.AliasCatalogReader.PAGE.data={...ALIASES,engineIds:ALIASES.engineIds.map(row=>({...row,fromCommands:['E1','E4'].includes(row.number)}))};
  const strata=ALIASES.aliases.filter(alias=>alias.commands?.E4).map(alias=>alias.id).sort();
  assert.ok(strata.includes('loop')&&strata.length>=5,'the condition of this pin: the aliases of Strata\'s E4 hold Loop and four more');
  assert.deepEqual(offered(BUILD),{ids:strata.filter(id=>id!=='draft-language'&&id!=='vram-reserve'),onFields:false},
    'a Qwen4 build is offered Loop, and neither a draft vocabulary nor a reserve of its card (#557)');
  assert.deepEqual(offered(PACK),{ids:strata.filter(id=>id!=='loop'),onFields:false},'a Flash-Next pack is not offered Loop, and everything else as before');
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
  assert.deepEqual(offered(PACK),{ids:[],onFields:true},'#651 R1: Strata\'s E4 on its fields is offered nothing, and the picker says why');
}
// #561: the values of a set go by the same rule as the picker's offer (Qwen4Build.takes, asked by the role an alias holds). A value the
// model of the launch takes none of is sent in no value — the start would refuse it (the reader's Important 2 on !1149: Loop of a set went
// with a Flash-Next pack) —, is drawn as no setting that applies, and is said in words; the set keeps it for a model that takes it. On
// Strata's E4 starting from its values (#651 step 5.4c), a set's value is a value of the launch, never a field.
{
  const { LaunchConfig } = await import('../static/js/launch-config.js');
  const pageState = await import('../static/js/state.js');
  const registry=JSON.parse(readFileSync(new URL('../contract/controller.json',import.meta.url),'utf8')).runners;
  pageState.setState({config:{},runners:registry,models:[],artifacts:[],paths:{}});
  bvm.AliasCatalogReader.PAGE.data={...ALIASES,engineIds:ALIASES.engineIds.map(row=>({...row,fromCommands:['E1','E4'].includes(row.number)}))};
  const catalog=DefaultCard.catalog();
  const BUILD=JSON.parse(readFileSync(new URL('./fixtures/strata-qwen4-places.json',import.meta.url),'utf8')).sets.compact.find(path=>path.endsWith('.strata'));
  const PACK=JSON.parse(readFileSync(new URL('../contract/runner_lines.json',import.meta.url),'utf8')).lines.find(line=>line.runner==='strata').config.MODEL_FILE;
  const deps={...LaunchConfig.deps(),runners:()=>registry,rowOf:()=>undefined,artifactOf:()=>undefined,defaults:()=>({})};
  const standing=(values,{file=PACK,engine='strata',number='E4',launches=[],pick='set:s-561'}={})=>{
    const launch=new MachineBuild();launch.read='read';launch.warnings={};launch.defaults=()=>({});
    launch.sets=[{id:'s-561',name:'With all',source:'owner',engine,values}];
    const built=[PACK,BUILD].map(path=>MachineModels.build({path,sizeGb:8}));
    launch.html({name:'Model',builds:built,files:built.map(one=>one.file),sizes:[8,8],launches,window:{}},'box',{runners:{rows:registry,gate:()=>({ok:true})}});
    launch.pick('engine',number);if(file)launch.pick('quant',built.find(one=>one.file.endsWith(file.split('/').pop())).file);
    assert.ok(launch.pick('params',pick),`the condition of this pin: ${pick} stands among the sets`);
    return launch;
  };
  const warnings=(html)=>[...html.matchAll(/<p class="launch-warning">([^<]*)<\/p>/g)].map(m=>m[1]);
  // What a person and the start get of one alias: the launch's value, the value its start sends, the row of the panel, the words.
  const seen=(launch,id)=>{
    const html=launch.panel.html();
    return {launch:launch.launch().values[id]??null,sent:LaunchConfig.of(launch.launch(),deps).values?.[id]??null,
      drawn:html.includes(`data-launch-field="${id}"`),said:warnings(html).filter(line=>line.startsWith(catalog.alias(id).name))};
  };
  const none=(id,value)=>({launch:null,sent:null,drawn:false,said:[`${catalog.alias(id).name}: ${value} - ${en.launchNotForModel}`]});
  assert.deepStrictEqual({
    loopOnPack:seen(standing({loop:true}),'loop'),
    reserveOnBuild:seen(standing({'vram-reserve':2048},{file:BUILD}),'vram-reserve'),
    vocabOnBuild:seen(standing({'draft-language':'en'},{file:BUILD}),'draft-language'),
  },{
    loopOnPack:none('loop',en.enabled),
    reserveOnBuild:none('vram-reserve','2048'),
    vocabOnBuild:none('draft-language','en'),
  },'#561: a set\'s value the model takes none of is sent in no value, is no setting of the panel, and is said');
  // As before: Loop of a Qwen4 build, and the reserve and the vocabulary of a Flash-Next pack — sent in the words the controller keeps.
  const applied=(launch,sent)=>({launch,sent,drawn:true,said:[]});
  assert.deepStrictEqual(seen(standing({loop:true},{file:BUILD}),'loop'),applied(true,true),'a Qwen4 build takes Loop of a set');
  assert.deepStrictEqual(seen(standing({'vram-reserve':2048}),'vram-reserve'),applied(2048,'2048'),'a Flash-Next pack takes the reserve of a set');
  assert.deepStrictEqual(seen(standing({'draft-language':'en'}),'draft-language'),applied('en','en'),'a Flash-Next pack takes the vocabulary of a set');
  // Strata · DeepSeek's engine ID starts from its fields: it takes no value of a set (#651 R1), each named.
  const ids=bvm.AliasCatalogReader.PAGE.data;
  bvm.AliasCatalogReader.PAGE.data={...ids,engineIds:[...ids.engineIds,{number:'E9',engine:'strata-ds',fromCommands:false}]};
  const ds=standing({'vram-reserve':2048,'draft-language':'en',loop:true},{engine:'strata-ds',number:'E9'});
  bvm.AliasCatalogReader.PAGE.data=ids;
  assert.deepStrictEqual(ds.application().skipped.map(row=>[row.id,row.why]),
    [['vram-reserve','launchSetOnFields'],['draft-language','launchSetOnFields'],['loop','launchSetOnFields']],'DeepSeek: no value of a set, each named');
  // The set keeps the value: what a save takes still has it, and another model of the same launch takes it.
  const moved=standing({loop:true,context:32768});
  assert.equal(moved.application().values.loop,true,'a save of this launch keeps the set\'s Loop');
  assert.deepEqual([moved.launch().values.loop,moved.launch().values.context],[undefined,32768],'the Flash-Next pack is sent no Loop, and the values beside it go');
  moved.pick('quant',moved.drawn.line.files.find(file=>file.endsWith('.strata')));
  assert.equal(moved.launch().values.loop,true,'the same set on a Qwen4 build applies Loop');
  // With no file picked there is no model to ask, and nothing is claimed of one.
  assert.deepStrictEqual(standing({loop:true},{file:''}).application().skipped,[],'no file picked: no value is called untaken');
  // The set's own card, its summary and its name say the same of the value: not «will apply».
  const card={key:'set:s-561',source:'owner',name:'With all',values:{loop:true}};
  const pack=standing({loop:true}), build=standing({loop:true},{file:BUILD});
  assert.deepStrictEqual(LaunchCards.rows(card,pack).map(row=>row.why),[en.launchNotForModel]);
  assert.deepStrictEqual(LaunchCards.rows(card,build).map(row=>row.why),['']);
  const unnamed={key:'cell:c1',source:'cell',runner:'strata',fields:{},values:{loop:true}};
  assert.ok(!LaunchSetNames.of(unnamed,pack).includes(catalog.alias('loop').name),'a set is not named by a value this model takes none of');
  assert.ok(LaunchSetNames.of(unnamed,build).includes(catalog.alias('loop').name),'negative: a Qwen4 build\'s set is named by its Loop');
  // A saved assembly's own card is its values whole — less what the model takes none of.
  const cell={cellId:'c22061',slotConfig:{RUNNER:'strata',MODEL_FILE:BUILD},slotValues:{context:'32768','vram-reserve':'2048','draft-language':'en'}};
  const own=standing({},{file:BUILD,launches:[cell],pick:'cell:c22061'});
  assert.equal(own.application().exact,true,'the condition of this pin: the assembly\'s own values stand');
  assert.deepStrictEqual([seen(own,'vram-reserve'),seen(own,'draft-language')],[none('vram-reserve','2048'),none('draft-language','en')],
    '#561: an assembly\'s own values lay no reserve and no vocabulary on a Qwen4 build');
  assert.equal(own.launch().values.context,'32768');
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
}
// The review's Important F on 0558c3771 (#651): an emptied field is the engine's word, as on main — it keeps its row and its ✕, the engine's
// word stands under it, and neither the preview, nor the save, nor the start carries its flag; a number typed again goes in each. A word
// its template refuses keeps its field too, the reason beside it, and the start refuses it before anything is saved. The same rule for a
// list, a text and a switch; «Add to this run» offers again a value no row holds (the coordinator's borders).
{
  const { LaunchConfig } = await import('../static/js/launch-config.js');
  const { LaunchTarget } = await import('../static/js/launch-target.js');
  const { MachinePlan, MachinePlanStart } = await import('../static/js/machine-plan.js');
  const pageState = await import('../static/js/state.js');
  const registry=JSON.parse(readFileSync(new URL('../contract/controller.json',import.meta.url),'utf8')).runners;
  pageState.setState({config:{},runners:registry,models:[],artifacts:[],paths:{}});
  const deps={...LaunchConfig.deps(),runners:()=>registry,rowOf:()=>undefined,artifactOf:()=>undefined,defaults:()=>({})};
  const catalog=DefaultCard.catalog(), named=(id)=>catalog.alias(id).name, decides='llama-server decides';
  const builder=(sets=[])=>{
    const one=new MachineBuild();one.read='read';one.warnings={};one.sets=sets;one.defaults=()=>({});one.notes=()=>({texts:{},unread:false});
    one.html(line,'box',{runners:{rows:registry,gate:()=>({ok:true})}});
    one.pick('engine','E1');one.pick('quant',line.files[0]);
    assert.ok(one.pick('params',sets.length?`set:${sets[0].id}`:'defaults'),'the condition of this pin: the card stands');
    return one;
  };
  // A word typed into a field or picked in a list, as the panel reads it (launch-settings.js `input`).
  const type=(one,id,word)=>one.panel.input({target:{value:word,dataset:{launchValue:id},matches:(selector)=>selector==='[data-launch-value]',closest:()=>null}});
  // What the panel draws of alias `id`: its field, its ✕, the words under the field and their tone, and the warnings below the fields.
  const drawn=(one,id)=>{
    const html=one.panel.html(), at=html.indexOf(`data-launch-field="${id}"`);
    const said=[...html.matchAll(/<p class="launch-warning">([^<]*)<\/p>/g)].map(m=>m[1]).filter(line=>line.startsWith(named(id)));
    if(at<0) return {field:false,said};
    const piece=html.slice(at).split(/data-launch-field="|<p class=/)[1];
    const hint=piece.match(/<span class="am-hint([^"]*)" title="[^"]*">([^<]*)<\/span>/);
    return {field:true,remove:piece.includes(`data-launch-remove="${id}"`),hint:hint?[hint[1].trim(),hint[2]]:null,said};
  };
  // What the preview is asked with (LaunchConfig.of: the values the line and the start are made of) and what it names as not sent.
  const sent=(one,id)=>{
    const filled=LaunchConfig.of(one.launch(),deps);
    return {value:filled.values?.[id]??null,unsent:filled.skipped.filter(line=>line.includes(named(id)))};
  };
  // The plan's Start of the launch, as main.js binds it: the builder's refusal, the controller asked of the build its save sends, the
  // save, the start. Each step logged with the value of `id` it carries.
  const started=async(one,id)=>{
    const log=[], plan=new MachinePlan();
    plan.set('new',{how:'plan',fields:{}});
    const target=await new LaunchTarget({launch:()=>one.launch(),config:async(launch)=>LaunchConfig.of(launch,deps),
      same:async(host,config,values)=>{log.push(['same',values?.[id]??null]);return {cellId:null};},
      map:()=>({node:{},launch:{},planQuestion:()=>'make it?'}),seen:()=>null,notify:(words)=>log.push(['said',words]),
      refused:(config)=>one.refusal(config)}).of(plan);
    if(!target) return log;
    await new MachinePlanStart({save:async(body)=>{log.push(['save',body.values?.[id]??null]);return {ok:true,cellId:'c3f9a02b1'};},
      act:async(cell,action)=>{log.push([action,String(cell)]);return true;},phase:async()=>'starting',pause:async()=>{},now:()=>0}).run({plan,...target});
    return log;
  };
  const went=(value)=>[['same',value],['save',value],['start','c3f9a02b1']];
  const comment=(id)=>String(catalog.alias(id).comment||'').trim();
  // Test 1 and the first half of test 2: 2 → "" → 3.
  const one=builder();
  type(one,'parallel','2');
  type(one,'parallel','');
  assert.deepStrictEqual({drawn:drawn(one,'parallel'),sent:sent(one,'parallel'),start:await started(one,'parallel')},
    {drawn:{field:true,remove:true,hint:['',decides],said:[]},sent:{value:null,unsent:[]},start:went(null)},
    'F: an emptied field keeps its row and its ✕, the engine\'s word under it; the preview, the save and the start carry no value of it');
  type(one,'parallel','3');
  assert.deepStrictEqual({drawn:drawn(one,'parallel'),sent:sent(one,'parallel'),start:await started(one,'parallel')},
    {drawn:{field:true,remove:true,hint:['',comment('parallel')],said:[]},sent:{value:'3',unsent:[]},start:went('3')},
    'F: a number typed again goes into the preview, the save and the start');
  // Test 2, the second half: a word its template refuses stays in its field, the reason beside it, and the start refuses it.
  for (const [word,why] of [['0','Out of range: 1–999999.'],['1.5',en.bvNotInteger],['abc',en.bvNotNumber]]) {
    const wrong=builder();type(wrong,'parallel',word);
    const start=await started(wrong,'parallel');
    assert.deepStrictEqual({drawn:drawn(wrong,'parallel'),start:start.map(([what])=>what)},
      {drawn:{field:true,remove:true,hint:['launch-warning',why],said:[]},start:['said']},
      `F: ${word} keeps its field with the reason beside it, and nothing is asked, saved or started`);
    assert.ok(start[0][1].includes(named('parallel')) && start[0][1].includes(why),`F: the start says which value and why: ${start[0][1]}`);
  }
  // Test 3: the edit taken back after the empty step gives the card's value again.
  const reset=builder();type(reset,'parallel','2');type(reset,'parallel','');reset.resetEdit('parallel');
  assert.deepStrictEqual([reset.application().values.parallel,drawn(reset,'parallel').field,sent(reset,'parallel').value],['1',true,'1'],
    'F: resetEdit after the empty step gives back the value before it');
  // A list's «llama-server decides», a text emptied and a switch said no value are the engine's word as well; a switch of no switch's word is refused.
  const list=builder();type(list,'kv-cache','q4_0');type(list,'kv-cache','');
  assert.deepStrictEqual({drawn:drawn(list,'kv-cache'),sent:sent(list,'kv-cache'),start:await started(list,'kv-cache')},
    {drawn:{field:true,remove:true,hint:['',decides],said:[]},sent:{value:null,unsent:[]},start:went(null)},'F: a list\'s «llama-server decides» is the engine\'s word');
  const text=builder();text.addParameters({'chat-template':'chatml'});type(text,'chat-template','');
  assert.deepStrictEqual({drawn:drawn(text,'chat-template'),sent:sent(text,'chat-template')},
    {drawn:{field:true,remove:true,hint:['',decides],said:[]},sent:{value:null,unsent:[]}},'F: an emptied text is the engine\'s word');
  const toggle=builder();toggle.edit('flash-attention','');
  assert.deepStrictEqual({drawn:drawn(toggle,'flash-attention'),sent:sent(toggle,'flash-attention'),start:await started(toggle,'flash-attention')},
    {drawn:{field:true,remove:true,hint:['',decides],said:[]},sent:{value:null,unsent:[]},start:went(null)},'F: a switch that says no value is the engine\'s word');
  toggle.edit('flash-attention','yes');
  assert.deepStrictEqual([drawn(toggle,'flash-attention'),(await started(toggle,'flash-attention')).map(([what])=>what)],
    [{field:true,remove:true,hint:['launch-warning',en.bvNotSwitch],said:[]},['said']],'F: a switch\'s wrong word keeps its field, and the start refuses it');
  // An empty value names nothing: no flag of it is asked of the machine's engine, and no card or name says a blank of it.
  one.flags={box:{'llama-server':{state:'read',flags:['--ctx-size']}}};
  const missing=(build)=>(build.panel.html().match(/does not know ([^.<]*)\./)||[,''])[1];
  assert.ok(missing(one).includes('--parallel'),'the condition of this pin: a value of 3 asks the machine for --parallel');
  type(one,'parallel','');
  assert.ok(!missing(one).includes('--parallel'),'F: an emptied value asks the machine for no flag');
  assert.deepStrictEqual(LaunchCards.rows({key:'draft',source:'draft',values:{parallel:''}},one).map(row=>[row.value,row.why]),[[decides,'']],
    'F: a card says an emptied value in the engine\'s word');
  assert.ok(!LaunchSetNames.of({key:'cell:c1',source:'cell',runner:'llama-server',fields:{},values:{parallel:''}},one).includes(named('parallel')),
    'F: no name is made of an emptied value');
  // Border 2: a card's value the engine ID takes no word of stays a warning below the fields, as before; «Add to this run» locks only
  // the aliases a row holds, so that value can be added again.
  const odd=builder([{id:'s-odd',name:'Odd',source:'owner',values:{'kv-cache':'q5_1',parallel:4}}]);
  assert.deepStrictEqual(drawn(odd,'kv-cache'),{field:false,said:[`${named('kv-cache')}: q5_1 - ${en.launchNoValue}`]},
    'the condition of this pin: the set\'s word is a warning below the fields');
  const dialogs=[];
  const doc={body:{appendChild:d=>dialogs.push(d)},createElement:()=>({open:false,setAttribute(){},addEventListener(){},showModal(){},close(){},remove(){},querySelectorAll:()=>[],querySelector:()=>({textContent:'',focus(){}})})};
  odd.panel.editor=new LaunchSetEditor({doc,catalog:()=>DefaultCard.catalog(),admin:()=>true,write:async()=>({}),reload:async()=>{}});
  const add={hasAttribute:name=>name==='data-launch-add',closest:selector=>selector.includes('[data-launch-add]')?add:null};
  odd.panel.clicked({target:add});
  const locked=(id)=>dialogs.at(-1).innerHTML.includes(`data-set-include="${id}" checked disabled>`);
  assert.deepStrictEqual([locked('kv-cache'),locked('parallel')],[false,true],'F: the picker offers the alias no row holds, and locks the one a row holds');
  odd.addParameters({'kv-cache':'f16'});
  assert.deepStrictEqual([drawn(odd,'kv-cache'),sent(odd,'kv-cache').value],[{field:true,remove:true,hint:['',comment('kv-cache')],said:[]},'f16'],
    'F: added again, the value stands in its row and goes');
}
console.log('launch next OK: draft isolation/reload/none, storage failures, names, engine IDs and the block, explicit model binding and save retry');
console.log('launch settings OK: edit/reset, retained unsupported edits, four maker states, role controls, preview, focus and filters');
'''
        probe = ROOT / 'scripts/.probe_launch_settings.tmp.mjs'
        probe.write_text(source)
        try:
            env = {**os.environ, 'JS_ROOT': str(ROOT / 'static/js'), 'JS_STUBS': 'i18n,dialogs'}
            result = subprocess.run(probe_args(find_node(), ROOT / 'scripts/_js_harness.mjs', probe), cwd=ROOT, env=env, text=True, capture_output=True, timeout=30)
        finally:
            probe.unlink(missing_ok=True)
        print(result.stdout or result.stderr)
        return result.returncode


if __name__ == '__main__':
    raise SystemExit(LaunchSettingsPins().run())
