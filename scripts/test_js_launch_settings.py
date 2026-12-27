#!/usr/bin/env python3
"""State pins for the settings of a new build: precedence, engine switches, the draft, the sets, roles, the launch command, and what the start is sent."""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class LaunchSettingsPins:
    """Exercise the actual builder and its «Settings» step without making a cell or reading a real machine."""

    def run(self):
        source = r'''
import './_js_globals.mjs';
import { readFileSync } from 'node:fs';
import { setTimeout as later } from 'node:timers';
import assert from 'node:assert/strict';
import { Page, seen } from './_js_dom.mjs';
import { command, read, says } from './_js_settings_table.mjs';
const en = (await import('../static/js/i18n/en.js')).default;
const { setLang, t } = await import('../static/js/i18n.js');
const { MachineBuild } = await import('../static/js/machine-build.js');
const { LaunchCards, DefaultCard } = await import('../static/js/launch-cards.js');
const { CellLines } = await import('../static/js/cell-lines.js');
const { LaunchLine } = await import('../static/js/launch-line.js');
const { LaunchRows } = await import('../static/js/launch-rows.js');
const { RamPlanAsk } = await import('../static/js/ram-plan.js');
const { SetTile } = await import('../static/js/settings-set-tiles.js');
// The step of a build window as a person reads it (issue #752), on its tab with every setting; one setting of it — what its field says, what stands beside it, its state,
// whether there is a control to say it with —; whose each value of the launch is; and what the step names as not going into the launch.
const step=(one)=>{one.panel.view.tab='all';return new Page(`<main>${one.panel.html()}</main>`);};
const hand=(row)=>!!row.querySelector('[data-launch-value], [data-launch-set]');
const drawnRow=(one,id)=>{const at=step(one),said=read(at,id);return said&&{field:said[0],note:said[1],state:said[3],hand:hand(at.hit(`[data-setting-row="${id}"]`))};};
const whose=(one)=>Object.fromEntries(new LaunchRows(one).rows.filter((row)=>row.from).map((row)=>[row.id,row.from]));
const missed=(one)=>step(one).querySelectorAll('[data-t="machine-build-missed"]').map((row)=>seen(row));
// The command and the memory ceiling are asked of the controller a moment after a change; here at once, and the ceiling of nobody but where a pin says so.
CellLines.WAIT=0;
const turns=async(n=8)=>{for(let at=0;at<n;at++) await new Promise((done)=>later(done,1));};
const quiet=(one,ram={said:'asking',plan:null,planFor(){},ceilingLine:()=>RamPlanAsk.askingLine()})=>{one.panel._line=new LaunchLine(()=>one.panel.deps,{ram});return one;};
/** The command of the step once the controller has answered. */
const answered=async(one)=>{one.panel.line.again();one.panel.follow();await turns();return command(step(one));};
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
assert.equal(LaunchCards.rows({values:{context:0}},b)[0].value, 'Trained window: 131 072 tokens');
const of=(one,...asked)=>asked.map((id)=>whose(one)[id]);
assert.deepEqual(of(b,'context','temperature','parallel'),['set','set','caravan'],'#752: whose each value is: the set\'s, or the caravan\'s where the set says nothing');
b.edit('context',32768);
assert.deepEqual(b.launch().values,{context:32768,temperature:.6},'#651 step 5.4c: an edit is a value of the launch');
// Issue #205: an edit makes the set a draft — the operator's own now, no saved set standing: the mark goes with the set.
assert.equal(b.launch().set,null);
assert.deepEqual(of(b,'context','temperature'),['edit','set'],'the value changed is the person\'s; negative: the one beside it is still the set\'s');
b.edit('context',8192);
assert.deepEqual([b.launch().values.context,b.picked.params,b.launch().set],[8192,'set:s-test',{id:'s-test',name:'Portable'}],
  '#752: said again as the set says it, it is no change: the set itself stands, with its mark');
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
// Issue #135: the trained window goes to its string as the number itself, and the string counts it in the page's language. «Обученное окно:
// 131,072 токенов» was a figure formatted by the browser's locale before the string saw it, and the word in one form.
{
  const said=[];
  for(const code of ['ru','ar','en']){await setLang(code);said.push(b.defaultWord(holding('context')));}
  assert.deepEqual(said, ['Обученное окно: 131\u00a0072 токена', 'نافذة التدريب: 131,072 رمزاً', 'Trained window: 131,072 tokens'],
    'issue #135: the trained window in the page\'s figures, its word in the number\'s form; negative: a figure formatted before the string counts it leaves the count unwritten');
}
assert.deepEqual(b.params().map(card=>card.key),['maker','defaults','set:s-test','draft'],'#752: the maker\'s set, the caravan\'s, the person\'s own, the draft last');
assert.equal(b.makerSet(line,'llama-server').state,'numbers');
b.makerNow={}; assert.equal(b.makerSet(line,'llama-server').state,'text');
b.notes=()=>({texts:{},unread:false}); assert.equal(b.makerSet(line,'llama-server').state,'none');
b.notes=()=>({texts:null,unread:true}); assert.equal(b.makerSet(line,'llama-server').state,'unread');
const unportable=MachineBuild.fieldsOfCell({PORT:'123',VLLM_MODEL:'other/model',STRATA_META_FILE:'x',SPEC_DRAFT_MODEL_FILE:'draft',CTX_SIZE:'4096'});
assert.deepEqual(unportable,{CTX_SIZE:'4096'});
b.admin=b.panel.deps.admin=()=>false; assert.ok(!b.panel.html().includes('data-launch-save'));
b.admin=b.panel.deps.admin=()=>true; assert.ok(b.panel.html().includes('data-launch-save'));
// #651 step 5.4c: the maker's flags that no alias of the engine ID its values are placed on takes (`makerSkipped`, `makerEngineId` of the
// answer) are named where the maker's set stands, in the words the form names an advice by (build-values.js ModelAdvicePlaces.said). A folder
// whose flags all have an alias names none, and the folder of another model says nothing on this one.
{
  const one=quiet(new MachineBuild());
  Object.assign(one,{read:'read',warnings:{},sets:b.sets,makerNow:{Model:{temperature:1}},makerEngineId:'E1',notes:()=>({texts:{},unread:false}),
    makerSkipped:{Model:[{words:['--temp','0.6'],why:'none',flag:'--temp'},{words:['--top-k','20'],why:'many',aliases:['top-k','top-k-2']}]}});
  one.html(line,'box',{runners:{rows,gate:()=>({ok:true})}});
  one.pick('engine','E1');one.pick('quant',line.files[0]);one.pick('params','set:s-test');
  assert.deepEqual(missed(one),[],'negative: another set stands, and nothing is said of the maker\'s');
  one.pick('params','maker');
  const said=['--temp 0.6 no alias on E1 has the flag --temp.','--top-k 20 several aliases write it: top-k, top-k-2.'];
  assert.deepEqual(missed(one),said,'the flag no alias takes is named with its ID, a flag two aliases write with them');
  one.edit('temperature',.3);
  assert.deepEqual([one.picked.params,missed(one)],['draft',said],'and over a change of the maker\'s set as well');
  one.pick('params','maker');one.makerSkipped={Other:one.makerSkipped.Model};
  assert.deepEqual(missed(one),[],'negative: the folder of another model names nothing on this one');
}
// The launch command is asked of the very launch (#651 step 5.4c): with its values on an engine ID that starts from them — the window the draft says is a value, not a
// field —, by its fields alone on one that starts from its fields. What the pick of the model writes and no setting takes is named under it.
{
  const asked=[],keeps=(more)=>async(launch)=>({config:{...launch.fields,RUNNER:launch.runner,MODEL_FILE:launch.file},values:{...launch.under,...launch.values},...more});
  let reply={ok:true,tokens:['--ctx-size','65536'],sources:['alias','alias'],aliases:['context','context'],basis:'values'};
  quiet(b);
  b.panel.deps.config=keeps({});b.panel.deps.preview=async(config,values)=>{asked.push({config,values});return reply;};
  const {state,words}=await answered(b);
  assert.deepEqual([state,words.join(' ').replace(/alias: /g,''),asked.at(-1).values.context],['ready','--ctx-size 65536',65536],'the command of the launch, asked of its values');
  // Issue #205: the command knows nothing of the set's mark: it rides beside the config and the values, never in them.
  assert.ok(!('setProvenance' in b.settings().fields) && !/Portable|s-test|setProvenance/.test(JSON.stringify(asked.at(-1))),
    'issue #205: the mark is no field of the config the command is built of, nor a value: the engine runs the config, not the memory of a set');
  const left='--spec-type draft: no setting of E1 takes it', named=()=>step(b).querySelectorAll('[data-t="machine-build-not-sent"]').map((one)=>seen(one));
  b.panel.deps.config=keeps({unplaced:[left]});await answered(b);
  assert.deepEqual(named(),[left],'#651 step 5.4c: what the start does not send, and no row can say, is named under the command');
  reply={ok:false,error:'no line'};
  assert.deepEqual([(await answered(b)).gap,named()],['no line',[left]],'a command that could not be built leaves what is not sent named all the same');
  // The review's finding on !1149: a refusal of the line is kept whole, and said by the one rule of the line's blocks at each drawing
  // (build-values.js BuildLineSources.refusalWords: the page's words for its key in the reader's language, i18n.js errorWords).
  reply={ok:false,error:'no alias holds the role context',key:'aliasRoleNoHolder',params:{role:'context'},tokens:[]};
  const gaps=[(await answered(b)).gap];await setLang('ru');gaps.push(command(step(b)).gap);await setLang('en');
  assert.deepEqual(gaps,['No alias holds the role “Context window”. Give the role to an alias on /params.','Нет алиаса с ролью «Окно контекста». Назначьте роль алиасу на странице /params.'],
    'a refusal by its key is said in the reader\'s language, again after a change of it; negative: not the English sentence of the controller');
  reply={ok:true,tokens:['--ctx-size','65536'],owners:['CTX_SIZE','CTX_SIZE']};
  b.panel.deps.config=async(launch)=>({config:{...launch.fields,RUNNER:launch.runner,MODEL_FILE:launch.file},values:null});await answered(b);
  assert.deepEqual([asked.at(-1).values,named()],[null,[]],'negative: a launch on fields is asked by its fields alone, and nothing is named where nothing is left out');
}
// #651 step 5.4d: the set «Caravan defaults» says what the caravan sets at a new start of the launch — the start's own computation
// (launch-config.js LaunchConfig.caravan, stubbed here: its pins are in test_js_launch_config.py) —, each value of an alias with a command on
// the engine ID: the window, the slots and the KV cache by their roles, then the rest in the order of /params. Its tile names the first of them
// and counts the rest (settings-set-tiles.js), its tip says all; a launch the caravan sets no alias value for says so, and aliases unread are
// said, never «nothing».
{
  const { AliasFavorites }=await import('../static/js/alias-favorites.js');
      const set={temperature:'0.6',batch:'1024','flash-attention':true,'kv-cache':'q8_0',parallel:'1',context:'16384'};
  let said={state:'values',id:'E1',values:set};
  const asked=[];
  b.caravan=(launch)=>{asked.push(launch);return said;};
  const stars=new AliasFavorites(async()=>({}));
  b.favorites=()=>stars;
  const card=()=>b.cards('params').find(one=>one.key==='defaults'), tile=()=>new SetTile(card(),b);
  const ids=()=>LaunchCards.rows(card(),b).map(row=>row.id);
  const before={launch:JSON.stringify(b.launch()),values:JSON.stringify(card().values)};
  const order=['context','parallel','kv-cache','flash-attention','batch','temperature'];
  assert.deepEqual(ids(),order,'#651 step 5.4d: the window, the slots and the KV cache by their roles, then the rest in the order of /params');
  assert.deepEqual(LaunchCards.rows(card(),b).slice(0,4).map(row=>[row.label,row.value]),
    [['Context window','16 384'],['Parallel requests','1'],['KV cache type','q8_0'],['Flash attention','On']],
    'each value is named by its alias, a switch by its word');
  assert.deepEqual(asked.at(-1).values,{},'the set is asked of the launch with no values of its own: what the caravan sets');
  assert.equal(asked.at(-1).exact,false,'and as a launch that is no assembly\'s own');
  assert.deepEqual(asked.at(-1).under,b.launch().under,'with the caravan\'s defaults under it');
  assert.equal(tile().words,'window 16 384 · requests 1 · 4 more','two on the tile, and how many more there are');
  assert.ok(['Context window','Parallel requests','KV cache type','Flash attention','Batch size','Temperature'].every(name=>tile().tip.includes(`${name}: `)),
    'the tip of the tile says every value');
  assert.ok(card().detail==='' && !tile().tip.includes(en.launchTileCaravanNone),'negative: a set that shows values says no words of an empty one');
  stars.ids=['temperature','top-p'];
  assert.deepEqual([ids(),{launch:JSON.stringify(b.launch()),values:JSON.stringify(card().values)}],[order,before],
    '#752: a star moves its setting into «Main» of the table, and nothing in a set; the launch and the values stay the same');
  stars.ids=[];
  said={state:'values',id:'E1',values:{ghost:'7',...set}};
  assert.deepEqual(LaunchCards.rows(card(),b).at(-1),{id:'ghost',label:'ghost',value:'7',why:en.launchUnknownMeaning},
    'a value of an alias the catalog does not name stays last, under its ID: none is dropped');
  said={state:'values',id:'E1',values:{context:'16384',parallel:'1','kv-cache':'q8_0'}};
  assert.equal(tile().words,'window 16 384 · requests 1 · KV q8_0','negative: three values are all on the tile, and none is counted');
  said={state:'values',id:'E1',values:set};
  // A reading whose aliases cannot be read (no list of them): the engine IDs of the launch still stand (issue #720: the launch is put on
  // one of them), the values have no alias to be named by.
  bvm.AliasCatalogReader.PAGE.data={...ALIASES,aliases:null};
  assert.deepEqual(LaunchCards.rows(card(),b),[],'values with no aliases to name them by make no row');
  assert.deepEqual([card().detail,tile().words],[en.bvCatalogUnread,en.bvCatalogUnread],'negative: such a set says the aliases are not read, never shows an empty tile');
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
  // What the tile says is shown, never applied: the set picked gives the launch what it gave before 5.4d, whatever the start computation
  // says — a set computed for one model, held with the card, would ride into a launch of another model.
  const was={picked:b.picked.params,held:b.held.params,edits:{...b.edits}};
  assert.ok(b.pick('params','defaults'));
  const picked={launch:JSON.stringify(b.launch()),values:JSON.stringify(b.application().values)};
  b.caravan=()=>null;
  assert.ok(b.pick('params','defaults'));
  assert.deepEqual({launch:JSON.stringify(b.launch()),values:JSON.stringify(b.application().values)},picked,
    '#651 step 5.4d: the set «Defaults of the caravan» picked gives the same launch whether or not the start computation is read: what it shows is never its own values');
  b.picked.params=was.picked; b.held.params=was.held; b.edits=was.edits;
  b.caravan=(launch)=>{asked.push(launch);return said;};
  // The window of the model is llama.cpp's own word of 0: an engine of another config has none, and where the start sets nothing its set is empty.
  said={state:'values',id:'E1',values:{}};
  assert.equal(tile().words,'window 131 072','the window nobody set is the model\'s, and the set names it');
  const vllm=quiet(new MachineBuild());Object.assign(vllm,{read:'read',warnings:{},sets:[],caravan:()=>said});
  vllm.html(line,'box',{runners:{rows,gate:()=>({ok:true})}});vllm.pick('engine','E2');vllm.pick('quant',line.files[0]);
  const says=(one=vllm)=>{const card=one.cards('params').find(({key})=>key==='defaults'),tile=new SetTile(card,one);return [LaunchCards.rows(card,one),card.detail,tile.words,tile.tip];};
  const nothing=(words)=>[[],words,words,`Defaults of the caravan: ${words}`];
  said={state:'values',id:'E2',values:{}};
  assert.deepEqual(says(),nothing('The caravan sets nothing for this engine'),'a launch the caravan sets no alias value for says so, on its tile and in the tip');
  said={state:'fields',id:'E9',values:{}};
  assert.deepEqual([says(),says(b)],Array(2).fill(nothing('The caravan sets nothing for this engine')),'an engine ID on its fields: no alias value is set, and none is shown');
  said=null;
  assert.deepEqual([says(),says(b)],Array(2).fill(nothing(en.bvCatalogUnread)),'negative: aliases unread are said, never «sets nothing»');
  b.caravan=()=>null; b.favorites=()=>null;
}
// Issue #207: the step says the memory ceiling of the very launch it builds — the figure and the sentence are the cell form's (RamPlan.ceilingWords),
// asked by the same asking (/api/cell-ram-plan), of the same config a start keeps. What each state is called is pinned by
// test_js_launch_settings_step.py («line_ceilings»); here is that the sentence is the one rule's, and what the question says.
{
  const { RamPlan } = await import('../static/js/ram-plan.js');
  const { AliasRoles } = await import('../static/js/alias-roles.js');
  const asked=[], answer={ok:true,runner:'llama-server',ram:{reserveMiB:47104,who:'llama.cpp'},headroomMiB:2048,
    ceiling:{highMiB:60096,maxMiB:61120,totalMiB:65536,raised:true,measured:true,needMiB:59072}};
  quiet(b,new RamPlanAsk({delay:0,call:async(path,opts)=>{const body=JSON.parse(opts.body),sent=body.config;
    asked.push([path,sent[AliasRoles.KEY]?.context??null,sent.CTX_SIZE??null,body.engineId??null,body.values?.context??null,body.cellId??null]);return answer;}}));
  // A launch on values says its window as a value: the ceiling is asked of the config with the role words of its values laid on it (`view`,
  // main.js launchConfig, AliasRoles.KEY) — the controller reads the window of such a build there, as of a saved build on values.
  const heldConfig=b.panel.deps.config;
  b.panel.deps.config=async(launch)=>{const config={...launch.fields,RUNNER:launch.runner,MODEL_FILE:launch.file};
    return {config,values:launch.values,view:{...config,[AliasRoles.KEY]:{context:String(launch.values.context??'')}}};};
  const fact=()=>{const one=step(b).hit('[data-t="machine-build-fact"][data-t-id="ceiling"]');return [one.dataset.tState,one.getAttribute('title')];};
  b.edit('context',131072);
  await answered(b);await turns();
  assert.deepEqual(asked,[['/api/cell-ram-plan','131072','','E1',b.launch().values.context,'']],
    'issue #207: the ceiling is asked once, of the launch as it is now — the window the operator just typed, in the role words of the config a '
    + 'start keeps (#651 step 5.4c: a value, not the field CTX_SIZE); issue #724: with the engine ID the build window put it on and the '
    + 'values its save sends, as the cell window asks (#712), so the controller sets aside only a running copy on that engine ID — and '
    + 'no cell: the build is not made yet');
  const words=RamPlan.from(answer).ceilingWords();
  assert.ok(fact()[0]==='known' && fact()[1].includes(words.text) && fact()[1].includes(words.title),
    `issue #207: the step says the ceiling in the very words the cell form says it (${fact()})`);
  b.edit('context',65536);b.panel.follow();
  assert.deepEqual(fact(),['asking',en.launchCeilingAsking],'the launch changed: the question is on its way, and the former ceiling is not promised meanwhile');
  await turns();
  // One fact, one place: the step reads the sentence through the shared rule and never counts gigabytes itself.
  const lineSource=readFileSync(new URL('../static/js/launch-line.js',import.meta.url),'utf8'), planSource=readFileSync(new URL('../static/js/ram-plan.js',import.meta.url),'utf8');
  assert.ok(lineSource.includes('.ceilingLine()') && planSource.includes('this.plan.ceilingWords()'),
    'issue #207: the step\'s sentence is the asking\'s ceilingLine() (ceilingWords() inside it): no second copy of it lives in the page');
  b.panel.deps.config=heldConfig;quiet(b);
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
// The detached draft survives preset browsing, explicit none, engine switches and a fresh browser session.
const { LaunchPreferences } = await import('../static/js/launch-preferences.js');
const { LaunchSetNames } = await import('../static/js/launch-set-names.js');
const { LaunchModel } = await import('../static/js/launch-model.js');
const { LaunchSetEditor } = await import('../static/js/launch-set-editor.js');
const storage = { rows:new Map(),getItem(key){return this.rows.get(key) ?? null},setItem(key,value){this.rows.set(key,value)} };
const fresh = () => {
 const build=quiet(new MachineBuild());build.read='read';build.warnings={};build.defaults=()=>({});build.makerNow={Model:{temperature:1}};build.admin=build.panel.deps.admin=()=>true;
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
assert.deepEqual(Object.values(whose(draft)).filter((from)=>from!=='caravan'),[],'no set picked: nothing of a set and nothing of a person stands in the launch');
// No set picked: the step says so in words, and whose the values are that go all the same — never an empty box (the live page, 2026-11-15).
assert.deepEqual(step(draft).querySelectorAll('[data-t="machine-build-fact"]').slice(0,2).map((one)=>[one.dataset.tId,one.dataset.tState,one.getAttribute('title')||'']),
  [['set','none','not picked'],['starts','known','added by the caravan 8']],'no set picked is said in words');
const reopened=fresh();reopened.preferences.attach('alice',()=>storage);reopened.pick('params','draft');
assert.equal(reopened.launch().values.context,5000);
reopened.panel.say('context','');
assert.deepEqual([reopened.launch().values.context,of(reopened,'context','temperature')],[0,['caravan','edit']],'the window taken away: the launch asks for the model\'s own; the other change stays');
assert.equal(LaunchSetNames.of({source:'owner',values:{context:5000}},draft),'window 5000');
assert.equal(LaunchSetNames.of({source:'owner',values:{context:32768}},draft),'window 32k');
assert.equal(LaunchSetNames.of({source:'owner',name:'Mine',values:{context:5000}},draft),'Mine');
// An engine with no engine ID of this catalog — the launch's engine (`runner`) is its, the ID picked none of its.
const onEngine=(runner,row)=>Object.create(draft,{runner:{value:runner},picked:{value:{engine:'',quant:'',params:''}},row:{value:()=>row}});
assert.equal(LaunchSetNames.of({source:'owner',values:{}},onEngine('nothing',{id:'nothing',roleFields:{context:['CTX_SIZE']}})),'Basic');
assert.equal(LaunchSetNames.of({source:'owner',values:{}},onEngine('inferssd',{id:'inferssd',roleFields:{context:['CTX_SIZE']},launcherArgs:['--context','32768']})),'window 32k');
// Issue #752: the caravan's own set and a build's are called by what they are, on every engine alike: their values name nobody.
for(const [runner,row] of [['nothing',{id:'nothing'}],['inferssd',{id:'inferssd',launcherArgs:['--context','32768']}]])
  assert.equal(LaunchSetNames.of({source:'caravan',values:{}},onEngine(runner,row)),'Defaults of the caravan');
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
// Issue #772: a draft made of a saved build keeps a value with its place, as the train left it, and is read again like any other. A row nobody can read takes no
// other with it and does not shut the storage: it lies there as it was.
{
  const key='caravan.launch.v1:dora',rowsOf=()=>JSON.parse(storage.rows.get(key)),opened=()=>{const one=new LaunchPreferences();return [one,one.attach('dora',()=>storage)];};
  const experts={place:'ram',value:'30'},whole={values:{experts,context:5000},fields:{},omitted:[],runner:'llama-server',whole:true,baseId:'',base:{key:'cell:c1',values:{experts}}};
  const back={model:'Model',picked:{engine:'E1',quant:'',params:''},step:'quant'},[first]=opened();
  assert.equal(first.remember('Model','llama-server',whole)&&first.rename('Model','set:a','Mine')&&first.returnTo('box',back),true);
  const [second,read]=opened();
  assert.deepEqual([read,second.draft('Model','llama-server')],[true,whole],'a value with its place is a value of a draft');
  const rows=rowsOf(),bad={drafts:second.pair('Bad','llama-server'),names:second.pair('Bad','set:a')};
  rows.drafts[bad.drafts]={...whole,values:{context:null}};rows.names[bad.names]=7;rows.returns.gone={model:7};
  storage.rows.set(key,JSON.stringify(rows));
  const [third,again]=opened();
  assert.deepEqual([again,third.draft('Model','llama-server'),third.name('Model','set:a'),third.draft('Bad','llama-server'),third.name('Bad','set:a'),third.takeReturn('gone')],
    [true,whole,'Mine',null,'',null],'one row nobody can read: the others are there, and it is not handed out');
  assert.deepEqual([third.remember('Other','llama-server',whole),Object.keys(rowsOf().drafts).length,rowsOf().drafts[bad.drafts],third.takeReturn('box')],
    [true,3,{...whole,values:{context:null}},back],'a new draft is kept beside them, and nothing of the browser is lost');
}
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
{
  const saving=fresh();let options;
  saving.panel.editor={open:(said)=>{options=said;}};
  const save=()=>{assert.ok(saving.panel.clicked({target:step(saving).hit('[data-launch-save]')}));options.saved();};
  const kept=()=>saving.preferences.draft('Model','llama-server');
  saving.edit('context',5000);saving.pick('params','maker');save();assert.ok(kept(),'the maker\'s set was saved: the draft of other values stays');
  saving.pick('params','draft');save();assert.equal(kept(),null,'the draft itself was saved: it is let go');
}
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
  const flags=fresh();flags.panel.say('u-dry','.7');
  assert.deepEqual(drawnRow(flags,'u-dry'),{field:'0.7',note:'was not set',state:'changed',hand:true});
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
  assert.equal(LaunchCards.name(own.held.params,own),'From assembly c22007','#752: its card is called by the assembly it comes from: its number, before it the quant the model\'s line knows of its file');
  assert.equal(LaunchCards.name({source:'cell',runner:'strata',key:'cell:c22009',cellId:'c22009',detail:'Q8',fields:{CTX_SIZE:'6000'},values:{}},own),
    'From assembly Q8 · c22009','negative: no window stands in it — neither the model\'s nor a field\'s of another engine');
  assert.ok(own.pick('params','set:s-test'));
  assert.equal(own.settings().fields.CACHE_PROMPT,'1','negative: a set of values alone stands over the caravan\'s defaults');
  assert.equal(own.launch().fields.CTX_SIZE,'','#651 R1: the set\'s window is written into no field of an ID on fields');
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
}
// #651 R3: on an engine ID that starts from its values, an assembly that still stands on its fields is no set to launch from — its tile is
// shut, and its words name the way onto values, the assembly's own Settings step (BuildDraft). The page makes up no values out of
// fields. An assembly on values — what that way leaves — is a set of its values whole: picked, it launches with them, nothing under them.
{
  const own=fresh();own.sets=b.sets;
  own.html({...line,launches:[{cellId:'c22007',slotConfig:{RUNNER:'llama-server',MODEL_FILE:line.files[0],CTX_SIZE:'5000',CACHE_PROMPT:''}},
    {cellId:'c22008',slotConfig:{RUNNER:'llama-server',MODEL_FILE:line.files[0],CTX_SIZE:'5000'},slotValues:{context:'5000',jinja:false}}]},
    'box',{runners:{rows,gate:()=>({ok:true})}});
  const onFields=own.cards('params').find(card=>card.key==='cell:c22007');
  const words=en.launchCardOnFields.replace('{id}','E1'), tile=onFields && new SetTile(onFields,own);
  assert.ok(onFields && onFields.ok===false && onFields.why===words && tile.words===words && tile.html(true).includes('aria-disabled="true"'),
    `#651 R3: the set of an assembly on fields of a moved engine is unavailable and says the way onto values (${JSON.stringify(onFields?.why)})`);
  assert.equal(own.pick('params','cell:c22007'),false,'#651 R3: and it is not picked');
  assert.equal(LaunchCards.name(onFields,own),'From assembly c22007','#752: an assembly on fields is called as one on values is');
  assert.ok(own.pick('params','cell:c22008'),'#651 R3, negative: the assembly on values is picked');
  assert.deepEqual([own.launch().values,own.launch().under,own.launch().exact],[{context:'5000',jinja:false},{},true],
    '#651 R3: it launches with its values whole, nothing of the caravan\'s under them');
  assert.deepEqual(whose(own),{context:'set',jinja:'set'},'its values are the set\'s, and the caravan adds none');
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
  // #653: the yellow line of a new assembly on vLLM with its usual settings, the window and the requests at once. The words are the ones a
  // person reads: with the list of vLLM's flags read, none is said unknown; with a flag the list lacks, that flag alone; with a help that
  // was no list (the scout says it failed) or none at all, the flags are not known, and nothing is said against any of them.
  vllm.edit('context',32768);vllm.edit('parallel',4);
  const { LaunchFlags } = await import('../static/js/launch-flags.js');
  const warned=(row)=>{
    vllm.flags=row===undefined?{}:{box:{vllm:row}};
    const {source,warning}=new LaunchFlags(vllm,new LaunchRows(vllm).rows);
    return [source,warning];
  };
  const LIST=['--gpu-memory-utilization','--help','--max-model-len','--max-num-seqs'], checked='flags checked against the engine\'s help on box';
  assert.deepEqual(warned({state:'read',flags:LIST}),[checked,''],'#653: vLLM knows its usual settings, and no yellow line says otherwise');
  assert.deepEqual(warned({state:'read',flags:LIST.filter(flag=>flag!=='--max-num-seqs')}),
    [checked,'The engine on box does not know --max-num-seqs. The assembly may fail to start.'],
    '#653: a flag the engine really lacks is named, as before, and it alone');
  assert.deepEqual([warned({state:'failed',error:'its help shows the way to the list'}),warned({state:'absent'}),warned(undefined)],
    Array(3).fill([en.launchFlagsUnread,'']),'#653, negative: where the list was not read, the flags are not known, and no yellow line stands');
  const llama=fresh();
  llama.html(line,'box',{runners:{rows,gate:()=>({ok:true})}});
  assert.ok(llama.pick('engine','E1'));
  assert.deepEqual(llama.defaultValues(),{...UNDER,context:0},'and llama.cpp\'s card «По умолчанию» gives the defaults by role and the trained window');
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
}
// #556: the step of a new build offers what the model of the launch takes, of the aliases with a command on the engine ID the launch is
// put on (#651 step 5.4c). Loop is a Qwen4 build's alone (cell-config.js Qwen4Build, asked by the role the alias holds); every other alias of
// the ID is offered as before. What the model takes none of stands with no control, and its row says why (#752: the tab names every setting of
// the ID). An ID that starts from its fields takes no value of a run (R1): nothing is offered, and the step says why — never a value offered
// that the launch then names as not sent.
{
  const registry=JSON.parse(readFileSync(new URL('../contract/controller.json',import.meta.url),'utf8')).runners;
  const BUILD=JSON.parse(readFileSync(new URL('./fixtures/strata-qwen4-places.json',import.meta.url),'utf8')).sets.compact.find(path=>path.endsWith('.strata'));
  const PACK=JSON.parse(readFileSync(new URL('../contract/runner_lines.json',import.meta.url),'utf8')).lines.find(line=>line.runner==='strata').config.MODEL_FILE;
  const offered=(file)=>{
    const launch=quiet(new MachineBuild());launch.read='read';launch.warnings={};launch.defaults=()=>({});launch.panel.deps.admin=()=>true;
    const built=[MachineModels.build({path:file,sizeGb:8})];
    launch.html({name:'Model',builds:built,files:[built[0].file],sizes:[8],launches:[],window:{}},'box',{runners:{rows:registry,gate:()=>({ok:true})}});
    launch.pick('engine','E4');launch.pick('quant',built[0].file);
    const at=step(launch), rows=at.querySelectorAll('[data-setting-row]');
    return {ids:rows.filter(hand).map((row)=>row.dataset.settingRow).sort(),shut:rows.filter((row)=>!hand(row)).map((row)=>[row.dataset.settingRow,seen(row.querySelector('.sr-note'))]).sort(),
      said:says(at).map(({words})=>words)};
  };
  bvm.AliasCatalogReader.PAGE.data={...ALIASES,engineIds:ALIASES.engineIds.map(row=>({...row,fromCommands:['E1','E4'].includes(row.number)}))};
  const strata=ALIASES.aliases.filter(alias=>alias.commands?.E4).map(alias=>alias.id).sort(), shut=(...ids)=>ids.map((id)=>[id,en.launchNotForModel]);
  assert.ok(strata.includes('loop')&&strata.length>=5,'the condition of this pin: the aliases of Strata\'s E4 hold Loop and four more');
  assert.deepEqual(offered(BUILD),{ids:strata.filter(id=>id!=='draft-language'&&id!=='vram-reserve'),shut:shut('draft-language','vram-reserve'),said:[]},
    'a Qwen4 build is offered Loop, and neither a draft vocabulary nor a reserve of its card (#557)');
  assert.deepEqual(offered(PACK),{ids:strata.filter(id=>id!=='loop'),shut:shut('loop'),said:[]},'a Flash-Next pack is not offered Loop, and everything else as before');
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
  assert.deepEqual(offered(PACK),{ids:[],shut:[],said:[t('bvEngineFields',{engine:'Strata'})]},'#651 R1: Strata\'s E4 on its fields is offered nothing, and the step says why');
}
// #561: the values of a set go by the same rule as the offer (Qwen4Build.takes, asked by the role an alias holds). A value the
// model of the launch takes none of is sent in no value — the start would refuse it (the reader's Important 2 on !1149: Loop of a set went
// with a Flash-Next pack) —, has no control to say it with, and is said in words; the set keeps it for a model that takes it. On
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
    const launch=quiet(new MachineBuild());launch.read='read';launch.warnings={};launch.defaults=()=>({});
    launch.sets=[{id:'s-561',name:'With all',source:'owner',engine,values}];
    const built=[PACK,BUILD].map(path=>MachineModels.build({path,sizeGb:8}));
    launch.html({name:'Model',builds:built,files:built.map(one=>one.file),sizes:[8,8],launches,window:{}},'box',{runners:{rows:registry,gate:()=>({ok:true})}});
    launch.pick('engine',number);if(file)launch.pick('quant',built.find(one=>one.file.endsWith(file.split('/').pop())).file);
    assert.ok(launch.pick('params',pick),`the condition of this pin: ${pick} stands among the sets`);
    return launch;
  };
  // What a person and the start get of one alias: the launch's value, the value its start sends, whether it can be said here, and what is said of it.
  const got=(launch,id)=>({launch:launch.launch().values[id]??null,sent:LaunchConfig.of(launch.launch(),deps).values?.[id]??null,
    hand:drawnRow(launch,id).hand,said:missed(launch).filter(line=>line.startsWith(catalog.alias(id).name))});
  const none=(id,value)=>({launch:null,sent:null,hand:false,said:[`${catalog.alias(id).name} ${value} ${en.launchNotForModel}`]});
  assert.deepStrictEqual({
    loopOnPack:got(standing({loop:true}),'loop'),
    reserveOnBuild:got(standing({'vram-reserve':2048},{file:BUILD}),'vram-reserve'),
    vocabOnBuild:got(standing({'draft-language':'en'},{file:BUILD}),'draft-language'),
  },{
    loopOnPack:none('loop',en.bvOn),
    reserveOnBuild:none('vram-reserve','2048'),
    vocabOnBuild:none('draft-language','en'),
  },'#561: a set\'s value the model takes none of is sent in no value, cannot be said in its row, and is named as not going');
  // As before: Loop of a Qwen4 build, and the reserve and the vocabulary of a Flash-Next pack — sent in the words the controller keeps.
  const applied=(launch,sent)=>({launch,sent,hand:true,said:[]});
  assert.deepStrictEqual(got(standing({loop:true},{file:BUILD}),'loop'),applied(true,true),'a Qwen4 build takes Loop of a set');
  assert.deepStrictEqual(got(standing({'vram-reserve':2048}),'vram-reserve'),applied(2048,'2048'),'a Flash-Next pack takes the reserve of a set');
  assert.deepStrictEqual(got(standing({'draft-language':'en'}),'draft-language'),applied('en','en'),'a Flash-Next pack takes the vocabulary of a set');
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
  // The set's own card and its name say the same of the value: not «will apply».
  const card={key:'set:s-561',source:'owner',name:'With all',values:{loop:true}};
  const pack=standing({loop:true}), build=standing({loop:true},{file:BUILD});
  assert.deepStrictEqual(LaunchCards.rows(card,pack).map(row=>row.why),[en.launchNotForModel]);
  assert.deepStrictEqual(LaunchCards.rows(card,build).map(row=>row.why),['']);
  const unnamed={key:'set:s-562',source:'owner',runner:'strata',values:{loop:true}};
  assert.ok(!LaunchSetNames.of(unnamed,pack).includes(catalog.alias('loop').name),'a set is not named by a value this model takes none of');
  assert.ok(LaunchSetNames.of(unnamed,build).includes(catalog.alias('loop').name),'negative: a Qwen4 build\'s set is named by its Loop');
  // A saved assembly's own card is its values whole — less what the model takes none of.
  const cell={cellId:'c22061',slotConfig:{RUNNER:'strata',MODEL_FILE:BUILD},slotValues:{context:'32768','vram-reserve':'2048','draft-language':'en'}};
  const own=standing({},{file:BUILD,launches:[cell],pick:'cell:c22061'});
  assert.equal(own.application().exact,true,'the condition of this pin: the assembly\'s own values stand');
  assert.deepStrictEqual([got(own,'vram-reserve'),got(own,'draft-language')],[none('vram-reserve','2048'),none('draft-language','en')],
    '#561: an assembly\'s own values lay no reserve and no vocabulary on a Qwen4 build');
  assert.equal(own.launch().values.context,'32768');
  bvm.AliasCatalogReader.PAGE.data=ALIASES;
}
// The review's Important F on 0558c3771 (#651): an emptied field leaves the setting to the engine — its row stays, says what stood there, and
// neither the command, nor the save, nor the start carries its flag; a number typed again goes in each. A word its template refuses keeps its
// field too, the reason beside it, and the start refuses it before anything is saved. The same rule for a list, a text and a switch; the row of
// a set's value the engine takes no word of is empty, and takes another (the coordinator's borders).
{
  const { LaunchConfig } = await import('../static/js/launch-config.js');
  const { LaunchTarget } = await import('../static/js/launch-target.js');
  const { MachinePlan, MachinePlanStart } = await import('../static/js/machine-plan.js');
  const pageState = await import('../static/js/state.js');
  const registry=JSON.parse(readFileSync(new URL('../contract/controller.json',import.meta.url),'utf8')).runners;
  pageState.setState({config:{},runners:registry,models:[],artifacts:[],paths:{}});
  const deps={...LaunchConfig.deps(),runners:()=>registry,rowOf:()=>undefined,artifactOf:()=>undefined,defaults:()=>({})};
  const catalog=DefaultCard.catalog(), named=(id)=>catalog.alias(id).name, decides='llama-server decides';
  const { SettingRow } = await import('../static/js/settings-model.js');
  const brief=(id)=>new SettingRow({alias:catalog.alias(id)}).brief;
  const builder=(sets=[])=>{
    const one=quiet(new MachineBuild());one.read='read';one.warnings={};one.sets=sets;one.defaults=()=>({});one.notes=()=>({texts:{},unread:false});
    one.html(line,'box',{runners:{rows:registry,gate:()=>({ok:true})}});
    one.pick('engine','E1');one.pick('quant',line.files[0]);
    assert.ok(one.pick('params',sets.length?`set:${sets[0].id}`:'defaults'),'the condition of this pin: the card stands');
    return one;
  };
  // A word typed into a field or picked in a list, as the step reads it (launch-settings.js `input`).
  const type=(one,id,word)=>one.panel.input({value:word,dataset:{launchValue:id},matches:(selector)=>selector==='[data-launch-value]'});
  // What the step shows of alias `id`: what its field says, what stands beside it, the state of its row; and what is named as not going.
  const drawn=(one,id)=>{const {field,note,state,hand}=drawnRow(one,id);assert.ok(hand,`${id} has a control`);return {row:[field,note,state],lost:missed(one).filter((line)=>line.startsWith(named(id)))};};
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
  // Test 1 and the first half of test 2: 2 → "" → 3.
  const one=builder();
  type(one,'parallel','2');
  type(one,'parallel','');
  assert.deepStrictEqual({drawn:drawn(one,'parallel'),sent:sent(one,'parallel'),start:await started(one,'parallel')},
    {drawn:{row:['(—)','was 1','changed'],lost:[]},sent:{value:null,unsent:[]},start:went(null)},
    'F: an emptied field keeps its row, which says what the caravan had put there; the command, the save and the start carry no value of it');
  type(one,'parallel','3');
  assert.deepStrictEqual({drawn:drawn(one,'parallel'),sent:sent(one,'parallel'),start:await started(one,'parallel')},
    {drawn:{row:['3','was 1','changed'],lost:[]},sent:{value:'3',unsent:[]},start:went('3')},
    'F: a number typed again goes into the command, the save and the start');
  // Test 2, the second half: a word its template refuses stays in its field, the reason beside it, and the start refuses it.
  for (const [word,why] of [['0','Out of range: 1–999 999.'],['1.5',en.bvNotInteger],['abc',en.bvNotNumber]]) {
    const wrong=builder();type(wrong,'parallel',word);
    const start=await started(wrong,'parallel');
    assert.deepStrictEqual({drawn:drawn(wrong,'parallel'),start:start.map(([what])=>what)},
      {drawn:{row:[word,why,'refused'],lost:[]},start:['said']},
      `F: ${word} keeps its field with the reason beside it, and nothing is asked, saved or started`);
    assert.ok(start[0][1].includes(named('parallel')) && start[0][1].includes(why),`F: the start says which value and why: ${start[0][1]}`);
  }
  // Test 3: the change let go after the empty step gives the set's value again.
  const reset=builder();type(reset,'parallel','2');type(reset,'parallel','');reset.panel.undo();
  assert.deepStrictEqual([reset.application().values.parallel,drawn(reset,'parallel').row[0],reset.picked.params,sent(reset,'parallel').value],['1','1','defaults','1'],
    'F: «Discard» after the empty step gives back the value before it');
  // A list's «llama-server decides», a text emptied and a switch said no value are the engine's word as well; a switch of no switch's word is refused.
  const list=builder();type(list,'kv-cache','q4_0');type(list,'kv-cache','');
  assert.deepStrictEqual({drawn:drawn(list,'kv-cache'),sent:sent(list,'kv-cache'),start:await started(list,'kv-cache')},
    {drawn:{row:['(—)','was q8_0','changed'],lost:[]},sent:{value:null,unsent:[]},start:went(null)},'F: «—» of a list leaves it to the engine');
  const text=builder();type(text,'chat-template','chatml');
  assert.deepStrictEqual([drawn(text,'chat-template').row,sent(text,'chat-template').value],[['chatml','was not set','changed'],'chatml'],'the condition of this pin: the text stands');
  type(text,'chat-template','');
  assert.deepStrictEqual({drawn:drawn(text,'chat-template'),sent:sent(text,'chat-template')},
    {drawn:{row:['(not set)',brief('chat-template'),'empty'],lost:[]},sent:{value:null,unsent:[]}},'F: an emptied text is left to the engine, and where nobody had set it, it is no change at all');
  const toggle=builder();toggle.edit('flash-attention','');
  assert.deepStrictEqual({drawn:drawn(toggle,'flash-attention'),sent:sent(toggle,'flash-attention'),start:await started(toggle,'flash-attention')},
    {drawn:{row:['—','was on','changed'],lost:[]},sent:{value:null,unsent:[]},start:went(null)},'F: a switch that says no value is left to the engine');
  toggle.edit('flash-attention','yes');
  assert.deepStrictEqual([drawn(toggle,'flash-attention'),(await started(toggle,'flash-attention')).map(([what])=>what)],
    [{row:['',en.bvNotSwitch,'refused'],lost:[]},['said']],'F: a switch\'s wrong word is said in its row, and the start refuses it');
  // An empty value names nothing: no flag of it is asked of the machine's engine, and no card or name says a blank of it.
  one.flags={box:{'llama-server':{state:'read',flags:['--ctx-size']}}};
  const missing=(build)=>seen(step(build).querySelector('[data-t="machine-build-flags"]')??null);
  assert.ok(missing(one).includes('--parallel'),'the condition of this pin: a value of 3 asks the machine for --parallel');
  type(one,'parallel','');
  assert.ok(!missing(one).includes('--parallel'),'F: an emptied value asks the machine for no flag');
  assert.deepStrictEqual(LaunchCards.rows({key:'draft',source:'draft',values:{parallel:''}},one).map(row=>[row.value,row.why]),[[decides,'']],
    'F: a card says an emptied value in the engine\'s word');
  assert.ok(!LaunchSetNames.of({key:'cell:c1',source:'cell',runner:'llama-server',fields:{},values:{parallel:''}},one).includes(named('parallel')),
    'F: no name is made of an emptied value');
  // Border 2: a set's value the engine ID takes no word of is named as not going, with why; the row of its setting is empty, and takes another.
  const odd=builder([{id:'s-odd',name:'Odd',source:'owner',values:{'kv-cache':'q5_1',parallel:4}}]);
  assert.deepStrictEqual(drawn(odd,'kv-cache'),{row:['(—)',brief('kv-cache'),'empty'],lost:[`${named('kv-cache')} q5_1 ${en.bvNotChoice}`]},
    'the set\'s word is named with its reason, and its row is empty');
  assert.deepStrictEqual([whose(odd).parallel,sent(odd,'kv-cache').value],['set',null],'the value beside it goes; negative: the word refused goes nowhere');
  type(odd,'kv-cache','f16');
  assert.deepStrictEqual([drawn(odd,'kv-cache'),sent(odd,'kv-cache').value],[{row:['f16','was q5_1','changed'],lost:[]},'f16'],'F: another word said, the value stands in its row and goes');
}
console.log('launch next OK: draft isolation/reload/none, storage failures, names, engine IDs and the block, explicit model binding and save retry');
console.log('launch settings OK: whose each value is, retained unsupported edits, four maker states, roles, the command, the ceiling, the flags, what the model takes');
'''
        probe = ROOT / 'scripts/.probe_launch_settings.tmp.mjs'
        probe.write_text(source)
        try:
            env = {**os.environ, 'JS_ROOT': str(ROOT / 'static/js'), 'JS_STUBS': 'dialogs'}
            result = subprocess.run(probe_args(find_node(), ROOT / 'scripts/_js_harness.mjs', probe), cwd=ROOT, env=env, text=True, capture_output=True, timeout=30)
        finally:
            probe.unlink(missing_ok=True)
        print(result.stdout or result.stderr)
        return result.returncode


if __name__ == '__main__':
    raise SystemExit(LaunchSettingsPins().run())
