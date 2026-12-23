#!/usr/bin/env python3
"""Engine catalog and the panels of a saved assembly in the launch block, without touching fleet processes."""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class CatalogWorkspacePins:
    """Run real renderers and controllers with disposable state and explicit IO answers."""

    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const en=(await import('../static/js/i18n/en.js')).default;
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>String(en[key]||key).replace(/\{(\w+)\}/g,(_,key)=>vars[key]??`{${key}}`),
 'dialogs.appConfirm':async()=>false
};
const {EngineCatalogPage}=await import('../static/js/engine-catalog-page.js');
const {SetOnEngine}=await import('../static/js/launch-sets.js');
const {CellDetails}=await import('../static/js/cell-details.js');
const {CellDetailsControl}=await import('../static/js/cell-details-control.js');
const {MachineBuild}=await import('../static/js/machine-build.js');
const {LaunchSettingsPanel}=await import('../static/js/launch-settings.js');
const rows=[{id:'llama-server',name:null,labelKey:'runnerLlama',registered:true,arguments:true},
 {id:'vortex',name:'Vortex <test>',note:'Owner <note>',registered:false,arguments:false},
 {id:'strata',name:'Strata',registered:true,arguments:true}];
let writes=[], paints=0, reloaded=0;
const catalog=new EngineCatalogPage({doc:{},rows:()=>rows,admin:()=>true,
 write:async(path,body)=>{writes.push([path,body]);},reload:async()=>reloaded++,paint:()=>paints++,parameters:()=>{}});
// What the catalog draws on /engines (issue #227): its rows, which the list puts in their groups, the editor of the card's Description
// tab, and the ＋ of a new group. The way out of a group the caravan made stands apart from the fields, in the card's danger zone
// (issue #298), so it is drawn here as the card draws it.
const draw=(c)=>c.rows().map((r)=>c.rowHtml(r)).join('')+c.editor(c.adding?null:c.current())+c.deleteHtml(c.adding?null:c.current())+c.addHtml();
let html=draw(catalog);
assert.ok(html.includes('data-engine-select="vortex"')&&html.includes('Vortex &lt;test&gt;'));
assert.ok(!html.includes('data-engine-delete="llama-server"'),'registry identity is protected');
// The removal is not a field of the form: a hand that reaches for the name or the note does not pass it on the way.
html=draw(catalog);
assert.ok(html.indexOf('data-engine-delete')===-1,'negative: while no group is chosen there is nothing to remove');
catalog.select('vortex');
html=draw(catalog);
assert.ok(html.includes('data-engine-delete="vortex"')&&html.indexOf('data-engine-delete')>html.indexOf('engine-catalog-save'),
  'a group the caravan made is taken away below the fields, not among them');
// issue #52: the row's hover says the name and the owner's note; an engine without a note says its name alone, as before.
assert.ok(html.includes('title="Vortex &lt;test&gt;\nOwner &lt;note&gt;"'),'the catalog row hover carries the note');
assert.ok(html.includes('title="llama.cpp"')&&!html.includes('title="llama.cpp\n'),'no note is the name alone, never an empty line');
catalog.select('vortex');assert.ok(draw(catalog).includes('data-engine-delete="vortex"'));
// The note stands in the editor's textarea, travels with the draft, and saves with the engine.
assert.ok(draw(catalog).includes('data-t="engine-catalog-note"')&&draw(catalog).includes('maxlength="1000"'),'the note field stands in the editor, bounded as every owner note');
assert.ok(draw(catalog).includes('>Owner &lt;note&gt;</textarea>'),'the saved note stands in the textarea when the engine is selected');
const noteForm=(name,id,note)=>{const fields={name:{value:name},id:{value:id},note:{value:note}};return{querySelector:s=>fields[s.match(/name="(\w+)"/)[1]],reportValidity:()=>true};};
const edited=noteForm('Vortex <test>','vortex','Owner <note> changed');
catalog.input({dataset:{engineField:'note'},closest:()=>edited});
assert.equal(catalog.draft.note,'Owner <note> changed','the draft carries the note');
await catalog.save(edited);
assert.deepEqual(writes[writes.length-1],['/api/engine-catalog/put',{id:'vortex',name:'Vortex <test>',note:'Owner <note> changed'}],'the note saves with the engine');
// A new engine starts with an empty note: absence, not a drawn placeholder text.
catalog.clicked({closest:s=>s==='[data-engine-add]'?{dataset:{}}:null});
assert.ok(catalog.adding&&draw(catalog).includes('></textarea>'),'a new engine\'s note is empty');
assert.ok(draw(catalog).includes(`placeholder="${en.engineGroupNotePlaceholder}"`),'negative (issue #143): a new engine has no description of its own to show');
catalog.clicked({closest:s=>s==='[data-engine-cancel]'?{dataset:{}}:null});
// issue #143: an engine whose runner describes itself says that description where the owner's note stands until he writes one: in the
// catalog's hover and as the empty note field's placeholder (what the pages say meanwhile); the field itself stays his, empty.
const esc=(s)=>s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
const inferssd={id:'inferssd',name:null,labelKey:'runnerInferssd',noteKey:'runnerInferssdNote',registered:true,arguments:false};
const described=new EngineCatalogPage({doc:{},rows:()=>[inferssd],admin:()=>true,write:async()=>{},reload:async()=>{},paint:()=>{},parameters:()=>{}});
described.select('inferssd');
assert.ok(draw(described).includes(`title="InferSSD\n${esc(en.runnerInferssdNote)}"`),'issue #143: the catalog row hover says the engine\'s own description');
assert.ok(draw(described).includes(`placeholder="${esc(en.runnerInferssdNote)}"`)&&draw(described).includes('data-t="engine-catalog-note" rows="3" maxlength="1000" placeholder='),'issue #143: the empty note field shows it as its placeholder');
assert.ok(draw(described).includes('></textarea>'),'issue #143 negative: the description is not written into the owner\'s note');
const owned=new EngineCatalogPage({doc:{},rows:()=>[{...inferssd,note:'Mine'}],admin:()=>true,write:async()=>{},reload:async()=>{},paint:()=>{},parameters:()=>{}});
owned.select('inferssd');
assert.ok(draw(owned).includes('title="InferSSD\nMine"')&&!draw(owned).includes(`title="InferSSD\n${esc(en.runnerInferssdNote)}"`),'issue #143 negative: the owner\'s note, once written, replaces it in the hover');
writes=[];reloaded=0;
await catalog.move('strata',0);
assert.deepEqual(writes[0],['/api/engine-catalog/order',{order:['strata','llama-server','vortex']}]);
assert.equal(reloaded,1);assert.equal(catalog.busy,false);
catalog.write=async()=>{throw Error('offline')};await catalog.move('strata',0);
assert.equal(catalog.busy,false);assert.equal(catalog.message,'offline');
catalog.admin=()=>false;assert.ok(!draw(catalog).includes('data-engine-delete'));
const before=writes.length;await catalog.move('strata',0);await catalog.remove('vortex');assert.equal(writes.length,before);
{
  // #651 step 5.4c: the removal asks without a count of bindings — the commands of the aliases live on engine IDs and the removal does not
  // touch them; the page reads no dictionary for a figure (a stale meaning that names the group is not counted).
  const asked=[];globalThis.__stubReturns['dialogs.appConfirm']=async(words)=>{asked.push(words);return true;};
  const removing=new EngineCatalogPage({doc:{},rows:()=>rows,dictionary:()=>[{id:'ctx',carriers:{vortex:{}}}],admin:()=>true,
    write:async(path,body)=>{writes.push([path,body]);},reload:async()=>{},paint:()=>{},parameters:()=>{}});
  writes=[];await removing.remove('vortex');
  globalThis.__stubReturns['dialogs.appConfirm']=async()=>false;
  assert.deepEqual([asked,writes],[[en.engineGroupDeleteConfirm.replace('{name}','Vortex <test>')],[['/api/engine-catalog/remove',{id:'vortex'}]]],
    'the removal is asked by the engine\'s name alone, then written');
  assert.ok(!/\{n\}|\d/.test(asked[0]),'negative: no count stands in the question, nor a hole left for one');
}
const meaning={id:'context',group:'tabContext',labelKey:'launchContext',kind:{type:'integer'},carriers:{vortex:{args:['--context','{v}'],documentedOnly:true}}};
assert.equal(SetOnEngine.apply({values:{context:8192}},'vortex',[meaning]).applied.length,0);
// A saved assembly's panels (issue #104, stage 2): the stage draws them a node at a time — no window, no tab strip of their own.
const details=new CellDetails({key:'c-test',name:'Selected <model>',
 overview:{facts:[{id:'gpu',word:'VRAM',text:'22.3G'}],slots:'SLOTS'},
 settings:{editor:'EXISTING EDITOR',command:'ACTUAL COMMAND'},footSlot:true,foot:'PENDING APPLY',
 logTail:'ACTUAL LOG',chat:'OWN CHAT',talk:'VOICE LIVE PAGE',
 menu:{boot:{attrs:'data-boot="c-test"',supported:true,on:true},del:'',delTitle:'Only stopped'}});
html=CellDetails.PANELS.map((id)=>details.panel(id)).join('')+details.footHtml()+details.moreHtml();
assert.ok(!html.includes('role="dialog"')&&!html.includes('backdrop')&&!html.includes('panel="memory"')&&!html.includes('role="tab"'));
assert.equal(details.title,'Selected <model>');assert.equal(details.talkable,true);
for(const fact of ['ACTUAL COMMAND','ACTUAL LOG','OWN CHAT','VOICE LIVE PAGE','PENDING APPLY','data-boot="c-test"','Only stopped','EXISTING EDITOR']) assert.ok(html.includes(fact),fact);
assert.ok(!new CellDetails({key:'c2'}).talkable,'no invented talk capability');
// The Settings node (issue #652): its head and the settings stand in the list that scrolls; the bar of what is not applied under it, not in it.
const {CellStage}=await import('../static/js/launch-cell-stage.js');
// Its Power node (issue #676): the figures over what scrolls, who has its slots in it, the talk on the card and the log a press away.
const power={state:'running',short:'runs',lamp:'on'},atTab=(tab)=>CellStage.html({shown:'power',key:'c-test',title:'Selected <model>',details,power,phase:{says:''},facts:{},running:true,tab});
const [figures,known]=atTab('talk').split('data-stage-list');
assert.ok(figures.includes('22.3G')&&!figures.includes('SLOTS')&&known.includes('SLOTS')&&!known.includes('22.3G'),'the figures stand over what scrolls, the slots in it');
assert.deepEqual(['OWN CHAT','ACTUAL LOG'].map((fact)=>[atTab('talk').includes(fact),atTab('log').includes(fact)]),[[true,false],[false,true]],'the talk and the log take turns on one card');
const [scrolls,...bar]=CellStage.html({shown:'params',details}).split('<div class="cw-foot"');
assert.ok(scrolls.startsWith('<div class="launch-stage-list" data-stage-list>')&&scrolls.includes('launch-stage-head')&&scrolls.includes('EXISTING EDITOR'),'the head and the settings are in what scrolls');
assert.deepEqual([(scrolls.match(/<div\b/g)||[]).length-(scrolls.match(/<\/div>/g)||[]).length,bar],[0,[' data-cell-window-foot="c-test" data-running="" tabindex="-1" role="group" aria-label="Settings">PENDING APPLY</div>']],
  'the bar stands after what scrolls, never inside it; it has a name and can hold the keyboard of a button gone from it (#750)');
assert.ok(!CellStage.html({shown:'params',details:new CellDetails({key:'c3',settings:{rows:[]}})}).includes('cw-foot'),'negative: settings that may not be edited have no bar');
// A link's ?tab= by the old window's words opens the node that holds that panel now; a node's own name opens it; `params` keeps its old
// meaning, the model's parameters (the Model node), and the settings are `settings`.
const control=new CellDetailsControl();
assert.deepEqual(['overview','log','description','params','comment','engine','settings','talk','quant','place','power','model','nope','',null].map((tab)=>CellDetailsControl.nodeOf(tab)),
  ['power','power','model','model','model','engine','params','power','quant','place','power','model','','','']);
// The Power node holds two of the old panels, each a tab of it now (issue #676): a link that named one opens that one.
assert.deepEqual(['talk','log','overview','power','settings','model','nope','constructor','',null].map((tab)=>CellDetailsControl.tabOf(tab)),['talk','log','','','','','','','','']);
let shown=null;const builder={inspect:(id,node)=>{shown=[id,node];}};const machine={id:'h',name:'Box',online:true};
for(const [tab,node,open] of [['talk','power','talk'],['log','power','log'],['overview','power',''],['power','power',''],['place','place','']]) {
 let asked=null;
 new CellDetailsControl().arrive(machine,new Map([['a',{}]]),{inspect:(id,at,_cells,part)=>{asked=[id,at,part];}},`http://local/machine?host=h&cell=a&tab=${tab}`);
 assert.deepEqual(asked,['a',node,open],`a link with ?tab=${tab}`);
}
assert.equal(control.arrive(machine,new Map([['a',{}]]),builder,'http://local/machine?host=h&cell=a&tab=description'),true);
assert.deepEqual(shown,['a','model'],'the old Description tab opens the Model node');
assert.equal(control.arrive(machine,new Map([['a',{}]]),builder,'http://local/machine?host=h&cell=a&tab=log'),false,'once a page');
const fresh=new CellDetailsControl();shown=null;
assert.equal(fresh.arrive(machine,new Map([['a',{}]]),builder,'http://local/machine?host=h&cell=a'),true);
assert.deepEqual(shown,['a',''],'no tab: the assembly opens on its usual node');
// A link to an assembly the machine does not have (issue #652). A page on it, drawn reading after reading: what the builder is told is not here,
// and what is opened. `has` — the assemblies the board tells of; `silent` — the machine is not on the line; `picks` — something is picked before it.
const page=(link)=>{const c=new CellDetailsControl();const b={everPicked:false,absent:null,inspect:(id,node)=>{b.opened=[id,node];}};
 return (has,{silent=false,picks=false,node={}}={})=>{b.everPicked||=picks;b.opened=null;
  c.arrive({...machine,online:!silent,...node},new Map(has.map((id)=>[id,{}])),b,`http://local/machine?${link}`);return b.opened??b.absent;};};
const gone={cell:'cdead0001',host:'Box'};
let at=page('host=h&cell=cdead0001&tab=power');
assert.deepEqual([at(['a']),at(['a'])],[gone,gone],'the machine answers and has no such assembly: said, drawing after drawing');
assert.deepEqual(at([],{node:{name:''}}),{cell:'cdead0001',host:'h'},'a machine with no name of its own is said by its id');
assert.deepEqual([at(['a'],{silent:true}),at(['a'])],[null,gone],'negative: of a silent machine the page does not know it, and says nothing until it answers again');
assert.deepEqual([at(['a','cdead0001']),at(['a'])],[['cdead0001','power'],null],'the assembly comes later, nothing was picked: it opens, once');
at=page('host=h&cell=cdead0001');
assert.deepEqual([at(['a']),at(['a'],{picks:true}),at(['a']),at(['a','cdead0001'])],[gone,null,null,null],'something was picked: the words do not come back, and the assembly come later opens over nothing');
at=page('host=h&cell=cdead0001');
assert.deepEqual([at(['a']),at(['a','cdead0001'],{picks:true})],[gone,null],'picked by the drawing that brings the assembly: what was picked stays');
at=page('host=h&cell=cdead0001');
assert.deepEqual([at([],{silent:true}),at([],{silent:true,picks:true}),at([]),at(['cdead0001'])],[null,null,null,null],'picked while the machine was silent: the same');
at=page('host=h&cell=cdead0001');
assert.deepEqual(at(['cdead0001'],{picks:true}),['cdead0001',''],'a model put back from /params before the first drawing is no answer to the link: an assembly that is here opens, as before');
for(const [link,why] of [['host=other&cell=cdead0001','a link to another machine'],['host=h','a page with no link to an assembly'],['host=h&cell=','a link that names none']])
 assert.equal(page(link)([]),null,`negative: ${why} says nothing is missing`);
const steps=[];
new CellDetailsControl().open('a','h',{inspect:(id,node)=>{steps.push([id,node]);},redraw:()=>{steps.push('drawn');},bringPath:()=>{steps.push('its path in the window');}},'http://local/machine?host=h');
assert.deepEqual(steps,[['a','params'],'drawn','its path in the window'],'the settings asked for on this machine\'s page: its Settings node, drawn, then its path in the window');
const registry=JSON.parse(readFileSync('./contract/controller.json','utf8')).runners;
const build=new MachineBuild();build.preferences.attach('test',()=>({getItem:()=>null,setItem(){}}));
// A model's line as the list hands it: its builds read by the list's rule (MachineModels.build), which the quant cards read, and its files.
const {MachineModels}=await import('../static/js/machine-models.js');
const built=[MachineModels.build({path:'M/a/Q4/m.gguf',sizeGb:2})];
// The engine IDs the page has read (GET /api/aliases): the contract's, which the build window picks from (issue #720).
const {AliasCatalogReader}=await import('../static/js/build-values.js');
const BV=JSON.parse(readFileSync('./contract/build_values.json','utf8'));
AliasCatalogReader.PAGE.data={groups:BV.groups,aliases:BV.aliases,unread:0,roles:[],engineIds:BV.engineIds};
build.read='read';build.warnings={};build.drawn={line:{name:'M',builds:built,files:built.map(b=>b.file),sizes:built.map(b=>b.gb)},cells:new Map(),
 runners:{rows:registry,gate:()=>({ok:true})}};
build.follow(build.drawn.line,'h');build.pick('engine','E1');build.pick('quant','M/a/Q4/m.gguf');
build.edit('context',5000);build.step='params';build.rememberReturn();
const returning=new MachineBuild();returning.preferences=build.preferences;returning.read='read';returning.warnings={};
returning.meanings=build.meanings;let picked='';assert.equal(returning.resume({picked:'',pick:n=>picked=n},'h'),true);assert.equal(picked,'M');
returning.drawn=build.drawn;returning.follow(build.drawn.line,'h');returning.restore();
assert.equal(returning.picked.engine,'E1');assert.equal(returning.picked.quant,'M/a/Q4/m.gguf');
// A return kept before issue #720 names its engine by the runner: the engine is not put back — no ID of that number —, the quant is.
const stale=new MachineBuild();stale.read='read';stale.warnings={};
stale.preferences.attach('old',()=>({getItem:()=>JSON.stringify({version:1,order:[],groups:{},drafts:{},names:{},
  returns:{h:{model:'M',picked:{engine:'llama-server',quant:'M/a/Q4/m.gguf',params:''},step:'quant'}}}),setItem(){}}));
assert.equal(stale.resume({picked:'',pick:()=>{}},'h'),true);
stale.drawn=build.drawn;stale.follow(build.drawn.line,'h');stale.restore();
assert.deepEqual([stale.picked.engine,stale.picked.quant],['','M/a/Q4/m.gguf'],'a return of the runner\'s name puts no engine back, and its quant');
// The engine IDs being asked: the return waits for them, and is put back once they are read.
const waiting=new MachineBuild();waiting.preferences=build.preferences;build.rememberReturn();waiting.read='read';waiting.warnings={};
assert.equal(waiting.resume({picked:'',pick:()=>{}},'h'),true);
const ids=AliasCatalogReader.PAGE.data;AliasCatalogReader.PAGE.data=null;AliasCatalogReader.PAGE.asking=new Promise(()=>{});
waiting.drawn=build.drawn;waiting.follow(build.drawn.line,'h');waiting.restore();
assert.deepEqual([waiting.picked.engine,waiting.picked.quant,!!waiting.returning],['','',true],'while the engine IDs are asked, the return waits');
AliasCatalogReader.PAGE.data=ids;AliasCatalogReader.PAGE.asking=null;waiting.restore();
assert.deepEqual([waiting.picked.engine,waiting.picked.quant,waiting.returning],['E1','M/a/Q4/m.gguf',null],'read, the return is put back whole');
// Nothing to put back: a drawing asks the controller no engine IDs. The page reads them when a view needs them (the engine step, a build,
// a return): read at the first drawing, a reading that failed there would leave the window deaf to the one a view asks later.
const quiet=new MachineBuild();quiet.read='read';quiet.warnings={};quiet.bound=true;quiet.drawn=build.drawn;quiet.follow(build.drawn.line,'h');
const keptIds=AliasCatalogReader.PAGE.data,keptCall=AliasCatalogReader.PAGE.call;let idsCalls=0;
AliasCatalogReader.PAGE.data=null;AliasCatalogReader.PAGE.call=()=>{idsCalls+=1;return new Promise(()=>{});};
quiet.restore();
assert.deepEqual([idsCalls,quiet.idsAsked],[0,null],'negative: a drawing with no return to put back asks no engine IDs');
AliasCatalogReader.PAGE.data=keptIds;AliasCatalogReader.PAGE.call=keptCall;AliasCatalogReader.PAGE.asking=null;
assert.equal(returning.application().values.context,5000);assert.equal(returning.step,'params');
const dict=[{id:'context',kind:{type:'integer'},carriers:{'llama-server':{fields:['CTX_SIZE'],main:true}}}];
build.meanings=dict;const values=JSON.stringify(build.application());
const panel=new LaunchSettingsPanel(build);await panel.confirmRemove('context');
assert.equal(JSON.stringify(build.application()),values,'cancel leaves parameter, draft and command inputs untouched');
const css=readFileSync('./static/css/launch-settings.css','utf8');
assert.match(css,/\.launch-parameter-picker[^}]*height:/);
console.log('catalog workspace: shared order, roles, bindings, the panels of a saved assembly, the nodes a link opens, cancel and launch return OK');
'''
        probe = ROOT / "scripts/.probe_catalog_workspace.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"}, capture_output=True, text=True, timeout=30)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == "__main__":
    raise SystemExit(CatalogWorkspacePins().run())
