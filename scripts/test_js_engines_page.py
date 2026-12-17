#!/usr/bin/env python3
"""The engines page (issue #74), laid out as variant А «Список и карточка» (issue #227, the owner's choice of 2026-11-21): the list
and the card on /engines, the one EngineCatalogPage under both, the parameters on /params. What the page reads before it draws (the
catalog, the dictionary, who looks, the controller's runners) and what it says when one of them did not come; the list and the card
drawn together, the ?engine= query choosing the card; the machines' picture arriving and moving the list's counts and the card's band
and nothing else; the search, the jobs and the tabs drawn in their places; the comments of the engine the card shows (part 2 of the issue)
read when the card comes to it, drawn in their places — the tab's figure, the pinned, the feed — and reached by a press, a sent form and
typed words. Value cases on the real module with a disposable fake DOM; the parts themselves are test_js_engines_layout.py's, the feed
test_js_comment_feed.py's."""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class EnginesPagePins:
    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const en=(await import('../static/js/i18n/en.js')).default;
const {translate}=await import('../static/js/i18n-data.js');
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>translate('en',key,vars),
 'dialogs.appConfirm':async()=>true
};
const {EnginesPage}=await import('../static/js/engines-page.js');
const {InstallSteps}=await import('../static/js/engine-install-log.js');
const {InstallLogWindow}=await import('../static/js/engine-install-log-window.js');
const {EngineGroups}=await import('../static/js/engine-groups.js');
const st=await import('../static/js/state.js');

const RUNNERS=[{id:'llama-server',labelKey:'runnerLlama',icon:'🦙'},{id:'ollama',engineCell:true,labelKey:'runnerOllama',icon:'🟠'}];
st.setState({config:{},runners:RUNNERS,artifacts:[],models:[],paths:{}});
const rows=[{id:'llama-server',name:null,labelKey:'runnerLlama',icon:'🦙',registered:true},
 {id:'ollama',name:null,labelKey:'runnerOllama',icon:'🟠',registered:true},
 {id:'vortex',name:'Vortex',registered:false}];
const root={innerHTML:'',querySelectorAll:()=>[]};
const nav=[];
const location={search:'?engine=vortex',set href(v){nav.push(v);}};
const doc={getElementById:(id)=>id==='enginesRoot'?root:null,defaultView:{location}};
const page=new EnginesPage(doc,async()=>({}));
page.data={meanings:[],entries:[]};page.engines=rows;page.state='read';page.role='admin';
page.paint();
assert.ok(root.innerHTML.includes('data-t="engine-catalog"'),'the catalog is drawn on its own page');
assert.ok(root.innerHTML.includes('data-t="engines-list"')&&root.innerHTML.includes('data-t="engines-card"'),'variant А: the list and the card, side by side');
assert.ok(root.innerHTML.indexOf('data-t="engines-list"')<root.innerHTML.indexOf('data-t="engines-card"'),'the list first, at the left');
assert.ok(root.innerHTML.includes('data-engine-row="vortex"'),'the engines are listed');
assert.ok(root.innerHTML.includes('data-t="engines-group" data-t-id="foreign"'),'Ollama in the group of the engines the user installs, by the controller\'s runners');
assert.ok(!root.innerHTML.includes('data-params-page'),'no parameters switch: the catalog is the whole page (issue #74)');
assert.equal(page.enginePage.selected,'vortex','the ?engine= query selects the row');
assert.ok(root.innerHTML.includes('data-t="engines-card" data-t-id="vortex"'),'and the card shows it');
assert.ok(root.innerHTML.includes('data-engine-row="vortex" data-engine-shelf="group" draggable="true" data-t="engine-catalog-row" data-t-id="vortex" data-t-state="selected"'),
  'the chosen row says it is chosen');
// The machines' engines are the card's first tab now; the incidents still stand above, none on a bare page.
assert.ok(page.machines,'the machines\' block is the card\'s tab: there is always one');
assert.equal(page.incidents,null,'a page whose shell has no incidents section draws no incidents block');
// The parameters go to /params, keeping the engine.
page.enginePage.parameters('vortex');
assert.deepEqual(nav,['/params?engine=vortex']);
page.enginePage.clicked({closest:(s)=>s==='[data-engine-parameters]'?{dataset:{engineParameters:'ollama'}}:null});
assert.equal(nav.at(-1),'/params?engine=ollama','the card\'s Parameters tab goes there by its button');
// The hrefs route the two pages.
assert.equal(EngineGroups.href('engines'),'/engines');
assert.equal(EngineGroups.href('engines','vortex'),'/engines?engine=vortex');
assert.equal(EngineGroups.href('parameters'),'/params');
assert.equal(EngineGroups.href('parameters','vortex'),'/params?engine=vortex');
// The engine chosen is named in the page's address (#499): a reload or a link sent on comes back to it. The address is replaced, not
// pushed — a choice in the list is not a page of the history —, and a page with no history to write (a bare document) chooses all the same.
{
  const written=[];
  doc.defaultView.history={state:{kept:1},replaceState:(state,title,url)=>written.push([state,url]),pushState:()=>written.push(['pushed'])};
  page.enginePage.select('ollama');
  assert.deepEqual(written,[[{kept:1},'/engines?engine=ollama']],'the address names the engine chosen, the history\'s own state kept');
  assert.ok(root.innerHTML.includes('data-t="engines-card" data-t-id="ollama"'),'and the card shows it');
  page.enginePage.select('my engine&co');
  assert.equal(written.at(-1)[1],'/engines?engine=my+engine%26co','by the one rule of the two pages\' addresses');
  assert.ok(!written.some((one)=>one[0]==='pushed'),'negative: no page is pushed onto the history');
  delete doc.defaultView.history;
  page.enginePage.select('vortex');
  assert.equal(page.enginePage.selected,'vortex','negative: no history to write — the engine is chosen all the same');
}
// A name with a space and an ampersand stays one value on both pages.
assert.equal(EngineGroups.href('engines','my engine&co'),'/engines?engine=my+engine%26co');
page.enginePage.parameters('my engine&co');
assert.equal(nav.at(-1),'/params?engine=my%20engine%26co');

// The machines' picture arrives: the list's counts and the card's band follow it.
page.enginePage.selected='llama-server';page.paint();
assert.ok(root.innerHTML.includes('data-t="engines-card-band" data-t-state="reading"'),'before the picture the band says it reads the machines');
assert.ok(!root.innerHTML.includes('ui-row-value'),'and no row draws a figure');
st.setTopology({nodes:[{id:'h1',name:'Box A',llamaBinaryVersion:'b8000',engines:[]},{id:'h2',name:'Box B',engines:[{kind:'ollama',port:11434,state:'ok'}]}],
                proxies:[],clients:[],routers:[],assignments:{},time:1700000000,stateVersion:'v1'});
page.machines.state='read';page.follow();
assert.ok(root.innerHTML.includes('<span class="ui-row-value" title="on 1 of 2 machines\nStands on: Box A\nNot on: Box B">⟦active⟧⟦missing⟧ 1/2</span>'),
  'the rows mark and count the machines each stands on, and the hover says it in words and names them (#255, #499)');
assert.ok(root.innerHTML.includes('>⟦missing⟧⟦active⟧ 1/2</span>'),'Ollama marks the one machine that reports it, in the same place of the row');
assert.ok(root.innerHTML.includes('data-t="engines-card-band" data-t-state="stands"')&&root.innerHTML.includes('Machines with the engine: 1 of 2'));
assert.ok(root.innerHTML.includes('data-t="engines-machine" data-t-id="h1" data-t-state="stands"'),'the machines\' tab draws each machine for this engine');
assert.ok(root.innerHTML.includes('data-t="node-caravan"'),'llama.cpp by the caravan\'s strip, the board\'s own');
assert.ok(root.innerHTML.includes('data-t="engines-machine" data-t-id="h2" data-t-state="absent"')&&root.innerHTML.includes(en.enginesMachineNoBuild),
  'a machine with no build says so, not an empty box');
// follow() with nothing moved draws nothing.
let writesOf=0;const box={set innerHTML(v){writesOf++;},get innerHTML(){return '';}};
const parts={'[data-engines-rows]':box};
const idle=new EnginesPage({getElementById:(id)=>id==='enginesRoot'?root:null,querySelector:(s)=>parts[s]||null,defaultView:{location:{search:''}}},async()=>({}));
idle.data={meanings:[],entries:[]};idle.engines=rows;idle.state='read';idle.role='viewer';idle.machines.state='read';
idle.paint();const drawn=writesOf;idle.follow();
assert.equal(writesOf,drawn,'negative: a beat that moved no count redraws no row');
st.setTopology({nodes:[{id:'h1',name:'Box A',llamaBinaryVersion:'b8000',engines:[{kind:'ollama',port:11434,state:'ok'}]}],proxies:[],clients:[],routers:[],assignments:{},time:1700000001,stateVersion:'v2'});
idle.follow();
assert.equal(writesOf,drawn+1,'a count that moved redraws the rows, in their place');

// The band follows the picture in its place: the card itself — and an editor open in it — is not drawn again.
{
  st.setTopology(null);
  let bandWrites=[],cardWrites=0;
  const band={set outerHTML(v){bandWrites.push(v);}};
  const card={set innerHTML(v){cardWrites++;},get innerHTML(){return '';}};
  const rowsBox={html:'',set innerHTML(v){this.html=v;},get innerHTML(){return this.html;}};
  const at={'[data-engines-card] [data-t="engines-card-band"]':band,'[data-engines-card]':card,'[data-engines-rows]':rowsBox};
  const p=new EnginesPage({getElementById:(id)=>id==='enginesRoot'?root:null,querySelector:(s)=>at[s]||null,defaultView:{location:{search:'?engine=ollama'}}},async()=>({}));
  p.data={meanings:[],entries:[]};p.engines=rows;p.state='read';p.role='admin';p.card.choose('about');p.paint();
  assert.ok(p.drawn.band.includes('data-t-state="reading"'));
  st.setTopology({nodes:[{id:'h1',name:'Box A',engines:[{kind:'ollama',port:11434,state:'ok'}]}],proxies:[],clients:[],routers:[],assignments:{},time:1700000002,stateVersion:'v3'});
  p.machines.state='read';p.follow();
  assert.equal(bandWrites.length,1,'the band is written where it stands');
  assert.ok(bandWrites[0].includes('data-t-state="stands"')&&bandWrites[0].includes('Machines with the engine: 1 of 1'));
  assert.equal(cardWrites,0,'negative: the card — the Description tab open in it — is not drawn again');
  p.follow();assert.equal(bandWrites.length,1,'negative: a band that says the same is not written again');
}

// What stands on a version of a machine comes from the page's own picture (#481): the engine's assemblies there, by their names — a
// reserved cell, which names no model, among them not —, and the card follows the picture while its tab of machines stands.
{
  st.setTopology(null);
  let cardWrites=[];
  const card={set innerHTML(v){cardWrites.push(v);},get innerHTML(){return cardWrites.at(-1)||'';}};
  const rowsBox={html:'',set innerHTML(v){this.html=v;},get innerHTML(){return this.html;}};
  const band={set outerHTML(v){}};
  const at={'[data-engines-card] [data-t="engines-card-band"]':band,'[data-engines-card]':card,'[data-engines-rows]':rowsBox};
  const own={innerHTML:'',querySelectorAll:()=>[]};
  const p=new EnginesPage({getElementById:(id)=>id==='enginesRoot'?own:null,querySelector:(s)=>at[s]||null,defaultView:{location:{search:'?engine=fast-engine'}}},async()=>({}));
  p.data={meanings:[],entries:[]};p.state='read';p.role='admin';
  p.engines=[{id:'fast-engine',registered:true,package:'link',version:'v1',added:{from:'link'},words:{name:{en:'Fast'}}}];
  p.installed.state='read';
  p.installed.list=[{hostId:'h1',name:'Box A',online:true,installed:[{engine:'fast-engine',version:'v1',state:'installed',error:''}],uses:{'fast-engine':{state:'pin',version:'v1',chosen:null}}}];
  const cell=(cellId,extra={})=>({cellId,phase:'stopped',model:'',slotConfig:{RUNNER:'fast-engine'},...extra});
  const picture=(servers,n)=>st.setTopology({nodes:[{id:'h1',name:'Box A',engines:[],servers}],proxies:[],clients:[],routers:[],assignments:{},time:1700000100+n,stateVersion:`w${n}`});
  p.paint();
  assert.ok(own.innerHTML.includes('data-t-state="asking"')&&!own.innerHTML.includes('engines-version-delete'),'before the picture: nothing is said of the assemblies, and nothing offered');
  picture([cell('c22001'),cell('c22002',{model:'Qwen3-8B-Q4_K_M.gguf'}),cell('c22009',{phase:'reserved'}),cell('c22003',{slotConfig:{RUNNER:'vllm'}})],1);
  p.machines.state='read';p.follow();
  assert.equal(cardWrites.length,1,'the picture came: the card is drawn by it');
  const held=cardWrites[0].match(/data-t-state="held">([^<]*)<\/p>/)?.[1]||'';
  assert.ok(held.includes('c22001')&&held.includes('Qwen3')&&!held.includes('c22002')&&!held.includes('c22009')&&!held.includes('c22003'),
    `the engine's assemblies of that machine are named as the board calls them — a model by its name, a cell of none by its id; not another engine's, not a reserved cell: ${held}`);
  assert.ok(!cardWrites[0].includes('engines-version-delete'),'and «Delete version» is not offered');
  p.follow();assert.equal(cardWrites.length,1,'negative: the same assemblies draw nothing');
  picture([cell('c22009',{phase:'reserved'})],2);p.follow();
  assert.equal(cardWrites.length,2,'its last assembly gone: drawn again');
  assert.ok(cardWrites[1].includes('data-t="engines-version-delete" data-t-id="h1:v1"')&&!cardWrites[1].includes('engines-version-note'),'and «Delete version» is offered');
  p.card.choose('about');picture([cell('c22001')],3);p.follow();
  assert.equal(cardWrites.length,2,'negative: another tab open in the card — it is not drawn again');
}

// The keyboard's control is found again after a drawing writes it anew; one drawn disabled is owed to the next drawing.
{
  const body={};let active=body;const focused=[];
  const control=(key,disabled=false)=>({closest:()=>({getAttribute:()=>key}),focus(){focused.push(key);if(!disabled)active=this;}});
  const live={get activeElement(){return active;},body,getElementById:(id)=>id==='enginesRoot'?root:null,defaultView:{location:{search:''}},
    querySelector:(s)=>{const m=s.match(/^\[data-engines-focus="([^"]+)"\]$/);return m?control(m[1],m[1]==='up:vllm'&&!ready):null;}};
  let ready=false;
  const p=new EnginesPage(live,async()=>({}));
  p.data={meanings:[],entries:[]};p.engines=rows;p.state='read';p.role='admin';
  active=control('row:ollama');p.paint();active=body;
  assert.equal(p.focus.take(),'','a control that is not the page\'s owes nothing');
  active=control('row:ollama');const key=p.focus.take();active=body;p.focus.give(key);
  assert.deepEqual(focused,['row:ollama'],'the row the keyboard was on is focused again');assert.equal(p.focus.owed,'');
  active=control('up:vllm');const up=p.focus.take();active=body;p.focus.give(up);
  assert.equal(p.focus.owed,'up:vllm','an arrow drawn disabled while its write goes is owed to the next drawing');
  ready=true;p.focus.give(p.focus.take());
  assert.equal(focused.at(-1),'up:vllm');assert.equal(p.focus.owed,'','and given back once it is drawn able');
  active=control('search');p.focus.give('search');assert.equal(focused.at(-1),'up:vllm','negative: a control that kept the focus is not focused again');
}

// The search and the jobs redraw the rows in their place; the tabs redraw the card.
{
  const places={};const mk=(name)=>({html:'',set innerHTML(v){this.html=v;places[name]=(places[name]||0)+1;},get innerHTML(){return this.html;}});
  const at={'[data-engines-rows]':mk('rows'),'[data-engines-jobs]':mk('jobs'),'[data-engines-card]':mk('card')};
  const listeners={};
  const live={getElementById:(id)=>id==='enginesRoot'?root:null,querySelector:(s)=>at[s]||null,defaultView:{location:{search:''}},
    addEventListener:(type,fn)=>{(listeners[type]||=[]).push(fn);}};
  const p=new EnginesPage(live,async()=>({}));
  p.data={meanings:[],entries:[]};p.engines=rows;p.state='read';p.role='admin';p.bind();
  const fire=(type,target)=>listeners[type].forEach((fn)=>fn({target}));
  const el=(attrs)=>({dataset:attrs,closest:(s)=>{const name=s.match(/^\[data-([a-z-]+)\]$/)?.[1];if(!name)return null;const key=name.replace(/-([a-z])/g,(_,c)=>c.toUpperCase());return key in attrs?{dataset:attrs}:null;},matches:()=>false});
  fire('input',{value:'olla',matches:(s)=>s==='[data-engines-search]'});
  assert.equal(p.list.query,'olla');assert.equal(places.rows,1,'the search redraws the rows only');
  assert.ok(at['[data-engines-rows]'].html.includes('data-engine-row="ollama"')&&!at['[data-engines-rows]'].html.includes('data-engine-row="vortex"'));
  fire('click',el({enginesJob:'llm'}));
  assert.equal(p.list.job,'llm');assert.deepEqual([places.jobs,places.rows],[1,2],'a job redraws its pills and the rows');
  fire('click',el({enginesJob:'llm'}));assert.equal(p.list.job,'','the job pressed again is taken off');
  fire('click',el({enginesTab:'params'}));
  assert.equal(p.card.tab,'params');assert.equal(places.card,1,'a tab redraws the card only');
  assert.ok(at['[data-engines-card]'].html.includes('data-t="engines-card-panel" data-t-id="params"'));
  fire('click',el({enginesTab:'bogus'}));assert.equal(places.card,1,'negative: a word that names no tab draws nothing');
}

// The comments of the engine the card shows (part 2 of issue #227): read when the card comes to it, drawn in their places — the tab's figure,
// the pinned over the machines, the feed in its tab — while the rest of the card stands; a press, a sent form and typed words reach the feed.
{
  const flush=()=>new Promise((r)=>{const t=setTimeout(r,5);t.ref?.();});
  st.setTopology({nodes:[{id:'h1',name:'Box A',llamaBinaryVersion:'b8000',engines:[]}],proxies:[],clients:[],routers:[],assignments:{},time:1700000003,stateVersion:'v4'});
  const asked=[];
  const feedOf=(subject,more=[])=>({ok:true,kind:'engine',subject,known:true,mayAdd:true,limits:{text:4000,label:80,comments:100},
    comments:subject==='ollama'?[{id:'cmt-0000000a',author:'owner',createdAt:1795262400,text:'Do not update <b>',pinned:true,mayChange:true,version:'0.12.1'},...more]:more});
  const answer=async(path,opts={})=>{
    asked.push([path,opts.method||'GET',opts.body??null]);
    if(path.startsWith('/api/comments?'))return feedOf(new URL(`http://page${path}`).searchParams.get('subject'));
    if(path==='/api/comments/add')return feedOf(opts.body.subject,[{id:'cmt-0000000b',author:'owner',createdAt:1795262500,text:opts.body.text,pinned:false,mayChange:true}]);
    return {};
  };
  const places={};
  const mk=(name)=>({html:'',set innerHTML(v){this.html=v;places[name]=(places[name]||0)+1;},get innerHTML(){return this.html;},
    set outerHTML(v){this.html=v;places[name]=(places[name]||0)+1;}});
  const at={'[data-engines-card] .ui-win-tabs':mk('tabs'),'[data-engines-pinned]':mk('pinned'),'[data-engines-comments]':mk('comments'),
    '[data-engines-card]':mk('card'),'[data-engines-rows]':mk('rows')};
  const box={innerHTML:'',textContent:'',querySelectorAll:()=>[]};
  const listeners={};
  const live={getElementById:(id)=>id==='enginesRoot'?box:null,querySelector:(s)=>at[s]||null,defaultView:{location:{search:'?engine=ollama'}},
    addEventListener:(type,fn)=>{(listeners[type]||=[]).push(fn);}};
  const p=new EnginesPage(live,answer);
  p.data={meanings:[],entries:[]};p.engines=rows;p.state='read';p.role='admin';p.bind();
  const feeds=()=>asked.filter((a)=>a[0].startsWith('/api/comments?')).map((a)=>new URL(`http://page${a[0]}`).searchParams.get('subject'));
  p.paint();
  assert.deepEqual(feeds(),['ollama'],'the card\'s engine: its feed is read');
  assert.ok(box.innerHTML.includes(`data-t-id="comments" aria-controls="engines-card-panel">${en.enginesTabComments}</button>`),'before it is read the tab says no figure');
  assert.ok(box.innerHTML.includes('<div class="engines-pinned" data-engines-pinned></div>'),'the pinned\'s place stands empty, to be filled where it is');
  await flush();
  assert.ok(at['[data-engines-card] .ui-win-tabs'].html.includes(`${en.enginesTabComments}<span class="ui-tab-count">1</span>`),'the feed came: the tab says how many');
  assert.ok(at['[data-engines-pinned]'].html.includes('data-t="comment-pinned" data-t-id="cmt-0000000a"')&&at['[data-engines-pinned]'].html.includes('Do not update &lt;b&gt;'),
    'the pinned stand over the machines');
  assert.equal(places.card||0,0,'negative: the card itself is not drawn again');
  p.paint();await flush();
  assert.deepEqual(feeds(),['ollama'],'negative: the same engine drawn again reads nothing');
  p.enginePage.select('llama-server');await flush();p.enginePage.select('ollama');await flush();
  assert.deepEqual(feeds(),['ollama','llama-server','ollama'],'coming back to an engine reads its feed again');
  const before=JSON.stringify(places);p.paintComments('vortex');
  assert.equal(JSON.stringify(places),before,'negative: the feed of an engine the card does not show draws nothing');
  // The feed's tab: a press opens an edit in place; typed words are kept; a sent form goes to the controller and is drawn answered.
  p.card.choose('comments');p.paint();await flush();
  assert.ok(box.innerHTML.includes('data-t="engines-card-panel" data-t-id="comments"')&&box.innerHTML.includes('data-t="comment-feed" data-t-id="engine:ollama"'));
  const inFeed=(attrs,extra={})=>({...extra,dataset:{...(extra.dataset||{}),...attrs},
    closest:(s)=>{if(s==='[data-comment-feed]')return {dataset:{commentFeed:'ollama'}};if(s==='[data-comment-form]'&&extra.form)return {dataset:extra.form};
      const name=s.match(/^\[data-([a-z-]+)\]$/)?.[1];const key=name?.replace(/-([a-z])/g,(_,c)=>c.toUpperCase());return key&&key in attrs?{dataset:attrs}:null;},
    matches:(s)=>s==='[data-comment-form]'&&!!extra.isForm});
  const fire=(type,target)=>{let stopped=0;listeners[type].forEach((fn)=>fn({target,preventDefault(){stopped++;}}));return stopped;};
  // The form of a new comment stands behind its button (issue #298): the tab of a feed is for what others wrote.
  assert.ok(at['[data-engines-comments]'].html.includes('data-t="comment-form-open"')
    &&!at['[data-engines-comments]'].html.includes('data-comment-form="add"'),'the way to write is a button: the form is not drawn before it is asked for');
  fire('click',inFeed({commentOpen:'1'}));
  assert.ok(at['[data-engines-comments]'].html.includes('data-comment-form="add"'),'the button opens the form');
  fire('click',inFeed({commentClose:'1'}));
  assert.ok(!at['[data-engines-comments]'].html.includes('data-comment-form="add"'),'the same press folds it away again');
  fire('click',inFeed({commentOpen:'1'}));
  const drawn=places.comments||0;
  fire('click',inFeed({commentEdit:'cmt-0000000a'}));
  assert.equal(places.comments,drawn+1,'a press opens the edit, drawn in the feed\'s place');
  assert.ok(at['[data-engines-comments]'].html.includes('data-t="comment-edit-form" data-t-id="cmt-0000000a"'));
  fire('click',inFeed({commentCancel:'cmt-0000000a'}));await flush();
  const rowsDrawn=places.rows||0;
  fire('input',inFeed({commentField:'text'},{value:'Works on 0.12.1',form:{commentForm:'add'}}));
  assert.equal(p.comments.view.drafts.get('engine:ollama').text,'Works on 0.12.1','typed words are kept for every drawing');
  assert.equal(places.rows||0,rowsDrawn,'negative: words typed in a comment search nothing');
  const sent=inFeed({commentForm:'add'},{isForm:true,querySelector:(s)=>({value:{text:'Works on 0.12.1',version:'0.12.1',machine:'h1'}[s.match(/name="(\w+)"/)[1]]})});
  asked.length=0;
  assert.equal(fire('submit',sent),1,'the form is sent by the page, not by a reload');
  await flush();
  assert.deepEqual(asked[0],['/api/comments/add','POST',{kind:'engine',subject:'ollama',text:'Works on 0.12.1',version:'0.12.1',machine:'h1'}]);
  assert.ok(at['[data-engines-comments]'].html.includes('data-t="comment-item" data-t-id="cmt-0000000b"')&&at['[data-engines-card] .ui-win-tabs'].html.includes('<span class="ui-tab-count">2</span>'),
    'the answer is drawn: the new comment and the figure');
  assert.equal(fire('submit',{matches:()=>false}),0,'negative: another form is none of the comments\'');
  // The machines a comment names follow the fleet: a machine renamed draws the comments again, a beat that moved none does not.
  const fleetDrawn=places.comments;
  p.machines.state='read';p.follow();assert.equal(places.comments,fleetDrawn,'negative: the same fleet draws nothing');
  st.setTopology({nodes:[{id:'h1',name:'Box A2',llamaBinaryVersion:'b8000',engines:[]}],proxies:[],clients:[],routers:[],assignments:{},time:1700000004,stateVersion:'v5'});
  p.follow();
  assert.equal(places.comments,fleetDrawn+1,'a machine renamed: the comments are drawn with its new name');
  fire('click',inFeed({commentOpen:'1'}));
  assert.ok(at['[data-engines-comments]'].html.includes('<option value="h1">Box A2</option>'),
    'the machines a comment may name are the fleet\'s, by the name it has now');
}

// What comes off the wire: one page per answer, each with a disposable root.
const loaded=async(answers,search='')=>{
  const box={innerHTML:'',textContent:'',querySelectorAll:()=>[]};
  const at={getElementById:(id)=>id==='enginesRoot'?box:null,defaultView:{location:{search}}};
  const one=new EnginesPage(at,async(path)=>{const said=answers[path];if(said instanceof Error)throw said;return said;});
  await one.load();
  return {one,box};
};
const me={enabled:true,authenticated:true,role:'viewer',user:'v'};
const controller={config:{},runners:RUNNERS,artifacts:[],models:[],paths:{}};
const all=(over={})=>({'/api/auth/me':me,'/api/engine-catalog':{engines:rows},'/api/state':controller,...over});
{
  const {one,box}=await loaded(all());
  assert.equal(one.state,'read');assert.equal(one.role,'viewer');
  assert.ok(box.innerHTML.includes('data-engine-row="llama-server"'),'a read catalog is drawn');
  assert.equal(one.enginePage.current().id,'llama-server','no ?engine=: the first row stands');
  assert.ok(box.innerHTML.includes('data-engine-row="llama-server" data-engine-shelf="added" draggable="false" data-t="engine-catalog-row" data-t-id="llama-server" data-t-state="selected"'));
  assert.ok(!box.innerHTML.includes('data-engine-move'),'a viewer has no arrows');
}
{
  const {one,box}=await loaded(all({'/api/engine-catalog':{}}));
  assert.equal(one.state,'failed');
  assert.equal(box.textContent,en.enginesPageUnread,'a catalog with no engines says the catalog, not the sets');
  assert.equal(box.innerHTML,'','nothing of a catalog is drawn');
}
{
  // #651 step 5.4c: the page reads no dictionary — the card counts the commands of the aliases on the engine's IDs (GET /api/engine-ids),
  // and the removal of a group names no count — so it never asks for the launch sets, and a dictionary that cannot be read stops nothing.
  const asked=[];
  const box={innerHTML:'',textContent:'',querySelectorAll:()=>[]};
  const answers=all({'/api/launch-sets':new Error('HTTP 500')});
  const one=new EnginesPage({getElementById:(id)=>id==='enginesRoot'?box:null,defaultView:{location:{search:''}}},
    async(path)=>{asked.push(path);const said=answers[path];if(said instanceof Error)throw said;return said;});
  await one.load();
  assert.equal(one.state,'read','a dictionary that cannot be read stops nothing');
  assert.ok(box.innerHTML.includes('data-engine-row="llama-server"'),'the catalog is drawn');
  assert.ok(!asked.includes('/api/launch-sets'),'negative: the page does not ask for the launch sets');
}
{
  const {one,box}=await loaded(all({'/api/state':{config:{}}}));
  assert.equal(one.state,'failed','with no runners an engine of the user\'s would stand among the caravan\'s own: the page says so instead');
  assert.equal(box.textContent,en.enginesRunnersUnread);
}
{
  const {one,box}=await loaded(all({'/api/engine-catalog':new Error('HTTP 502')}));
  assert.equal(one.state,'failed');assert.equal(box.textContent,'HTTP 502','a refused request keeps its own words');
}
{
  const box={innerHTML:'',textContent:'',querySelectorAll:()=>[]};
  const asking=new EnginesPage({getElementById:()=>box,defaultView:{location:{search:''}}},async()=>({}));
  asking.paint();
  assert.equal(box.textContent,en.enginesPageReading,'while it reads, the page says it reads the catalog');
}
{
  // Taking an engine out of the caravan (issue #224): asked first, then POST /api/engines/remove, and the page read again; a viewer takes
  // nothing out.
  const sent=[];const box={innerHTML:'',textContent:'',querySelectorAll:()=>[]};
  const taking=new EnginesPage({getElementById:()=>box,defaultView:{location:{search:''}}},async(path,opts={})=>{sent.push([path,opts.body??null]);return {};});
  let reads=0;taking.load=async()=>{reads++;};
  taking.engines=[{id:'fast-engine',registered:false,package:'link',added:{from:'link'},words:{name:{en:'Fast'}}}];taking.role='viewer';
  await taking.remove('fast-engine');assert.deepEqual(sent,[],'negative: a viewer takes nothing out');
  taking.role='admin';await taking.remove('fast-engine');
  assert.deepEqual(sent,[['/api/engines/remove',{engine:'fast-engine'}]]);assert.equal(reads,1,'the rows read again');
  await taking.remove('no-such');assert.equal(sent.length,1,'negative: an engine not in the list is not asked for');
}
// A redraw replaces the log's DOM node. Like a browser, the new node starts at zero and clamps writes to its scroll range.
{
  class LogBox {
    constructor(hook) { this.hook=hook; this.dataset={enginesInstallLog:'h1'}; }
    set innerHTML(html) {
      this.html=html;
      const pre=new RegExp('<pre[^>]*data-t="'+this.hook+'"[^>]*>([\\s\\S]*?)</pre>').exec(html);
      const text=pre?.[1];
      this.logText=text;
      this.viewport=pre?.[0].includes(' data-engines-install-log-lines');
      this.follow=html.includes('data-t="engines-install-log-end"')
        ? {checked:html.includes('data-t="engines-install-log-end" checked'),dataset:{enginesInstallLogAct:'end',enginesInstallLogHost:'h1'}}
        : null;
      this.lines=text===undefined?null:{
        top:0,clientHeight:100,scrollHeight:Math.max(100,text.split('\n').length*20),
        get scrollTop(){return this.top;},
        set scrollTop(top){this.top=Math.min(top,this.scrollHeight-this.clientHeight);},
        matches:(s)=>s===`[data-t="${this.hook}"]` || s==='[data-engines-install-log-lines]'&&this.viewport,
        closest:(s)=>s==='[data-engines-install-log]'?this:null
      };
    }
    querySelector(s) {
      if (s.includes('log-end')||s.includes('log-act')) return this.follow;
      if (s==='[data-engines-install-log-lines]') return this.viewport ? this.lines : null;
      return s===`[data-t="${this.hook}"]` ? this.lines : null;
    }
  }
  const addBox=new LogBox('engine-add-log'), updateBox=new LogBox('engine-update-log'), logBox=new LogBox('engines-install-log-lines');
  const overlays={
    engineAddOverlay:{querySelector:(s)=>s==='[data-engine-add-box]'?addBox:null},
    engineUpdateOverlay:{querySelector:(s)=>s==='[data-engine-update-box]'?updateBox:null}
  };
  const events=new Map();
  const cardBox={set innerHTML(html){logBox.innerHTML=html;}};
  const rootBox={set innerHTML(html){logBox.innerHTML=html;}};
  const p=new EnginesPage({
    getElementById:(id)=>id==='enginesRoot'?rootBox:overlays[id],
    querySelector:(s)=>({
      '[data-engines-card]':cardBox,
      '[data-engines-install-log="h1"]':logBox
    })[s]||null,
    addEventListener:(type,fn,capture)=>{if (type!=='scroll'||capture) events.set(type,fn);},
    defaultView:{location:{search:'?engine=vortex'}}
  },async()=>({}));
  const failures=[];
  let pins=0;
  const pin=(name,actual,want)=>{
    pins++;
    if (actual!==want) failures.push(`${name}: got ${actual}, want ${want}`);
  };
  const lines=()=>Array.from({length:20},(_,i)=>`line ${i+1}`);
  const longOutput=(name,job,box,paint)=>{
    const earlier=box.logText.split('\n').slice(0,4).join('\n');
    box.lines.scrollTop=60;
    job.lines.push(...Array.from({length:5000},(_,i)=>`bulk output ${i+1}`));paint();
    pin(`${name}: a long burst leaves a bounded reading window`,box.logText.split('\n').length,400);
    pin(`${name}: the reading window retains the preceding lines`,box.logText.startsWith(earlier),true);
    pin(`${name}: a long burst holds the reading offset`,box.lines.scrollTop,60);
    job.lines.push('newest after the burst');paint();
    pin(`${name}: another poll leaves the window at its limit`,box.logText.split('\n').length,400);
    pin(`${name}: the newest output still appears below the reading window`,box.html.includes('newest after the burst</pre>'),true);
    box.lines.scrollTop=box.lines.scrollHeight;
    events.get('scroll')?.({target:box.lines});
    pin(`${name}: scrolling to the end shows the latest 200 lines immediately`,box.logText.split('\n').length,200);
    pin(`${name}: the reading window has reached the true last line`,box.logText.endsWith('newest after the burst'),true);
  };
  p.bind();
  for (const [name,model,job,box,paint] of [
    ['add',p.add,p.add.installJob,addBox,()=>p.paintAdd()],
    ['update',p.update,p.update.job,updateBox,()=>p.paintUpdate()]
  ]) {
    Object.assign(model,{open:true,step:'install',row:rows[2],hostId:'h1',installHost:'h1',chosen:'v1'});
    job.job={running:true};
    job.lines=lines();paint();
    job.lines.push('new output');paint();
    pin(`${name}: a new chunk follows the tail`,box.lines.scrollTop,320);
    box.lines.scrollTop=60;
    job.lines.push('more output');paint();
    pin(`${name}: new output leaves earlier lines in place`,box.lines.scrollTop,60);
    model.guideOpen=true;paint();
    job.lines.push('output while the guide is shown');paint();
    model.guideOpen=false;paint();
    pin(`${name}: the guide leaves the log at the same line`,box.lines.scrollTop,60);
    box.lines.scrollTop=box.lines.scrollHeight;
    job.lines.push('output after returning to the end');paint();
    pin(`${name}: returning to the end resumes following`,box.lines.scrollTop,380);
    longOutput(name,job,box,paint);
  }

  const fleet=[{hostId:'h1',machine:'Box A',said:true,versions:[{version:'v1',state:'installing'}],job:{tag:'vortex@v1',running:true}}];
  Object.assign(p,{data:{meanings:[],entries:[]},engines:[{...rows[2],package:'link'}],state:'read',role:'admin'});
  p.installed.state='read';p.installed.fleet=()=>fleet;
  p.installLog.clock={setInterval:()=>1,clearInterval:()=>{}};
  p.installLog.follow('vortex',fleet);
  const follower=p.installLog.of('vortex','h1','v1');
  follower.job.lines=lines();
  p.paint();
  follower.job.lines.push('new output');p.paintInstallLog('h1');
  pin('card: a new chunk follows the tail',logBox.lines.scrollTop,320);
  logBox.lines.scrollTop=60;
  events.get('scroll')?.({target:logBox.lines});
  pin('card: scrolling up clears follow-the-end',logBox.follow.checked,false);
  follower.job.lines.push('more output');p.paintInstallLog('h1');
  pin('card: new output leaves earlier lines in place',logBox.lines.scrollTop,60);
  p.paintCard();
  pin('card: a full card redraw preserves the line',logBox.lines.scrollTop,60);
  p.paint();
  pin('card: a full page redraw preserves the line',logBox.lines.scrollTop,60);
  fleet.push({...fleet[0],hostId:'h2',machine:'Box B'});
  p.paintCard();
  pin('card: a second install does not reset the first reading position',logBox.lines.scrollTop,60);
  const fold={dataset:{enginesInstallLogHost:'h1'},closest:(s)=>s==='[data-engines-install-log-act="fold"]'?fold:null};
  events.get('click')({target:fold});
  follower.job.lines.push('latest folded line');p.paintInstallLog('h1');
  pin('card: the folded journal shows the latest line',logBox.html.includes('latest folded line</pre>'),true);
  events.get('click')({target:fold});
  pin('card: unfolding restores the reading position',logBox.lines.scrollTop,60);
  logBox.follow.checked=true;events.get('change')({target:logBox.follow});
  pin('card: follow-the-end goes to the tail immediately',logBox.lines.scrollTop,360);
  events.get('click')({target:fold});
  follower.job.lines.push('more folded output');p.paintInstallLog('h1');
  events.get('click')({target:fold});
  pin('card: unfolding while following goes to the new tail',logBox.lines.scrollTop,380);
  logBox.follow.checked=false;events.get('change')({target:logBox.follow});
  follower.job.lines.push('output after pausing');p.paintInstallLog('h1');
  events.get('scroll')?.({target:logBox.lines});
  pin('card: unchecking follow holds the same offset even at the previous tail',logBox.lines.scrollTop,380);
  pin('card: restoring the position does not turn follow back on',logBox.follow.checked,false);
  logBox.lines.scrollTop=400;events.get('scroll')?.({target:logBox.lines});
  pin('card: scrolling to the end checks follow-the-end',logBox.follow.checked,true);
  follower.job.lines.push(...Array.from({length:200},(_,i)=>`tail ${i+1}`));p.paintInstallLog('h1');
  pin('card: after returning to the end the next chunk follows the tail',logBox.lines.scrollTop,3900);
  logBox.lines.scrollTop=60;
  follower.job.lines.push('output past the 200-line limit');p.paintInstallLog('h1');
  pin('card: new output retains the lines being read even at the tail limit',logBox.html.includes('>tail 1\ntail 2'),true);
  pin('card: a poll before the scroll event still preserves the manual offset',logBox.lines.scrollTop,60);
  longOutput('card',follower.job,logBox,()=>p.paintInstallLog('h1'));
  assert.deepEqual(failures,[],'install log scroll pins');
  console.log(`install logs: ${pins} wizard and card scroll pins OK`);

  // Drive the real polling path. Direct pushes above exercise redraws without going through retention.
  const {SHOWN}=InstallLogWindow;
  const tailSize=3*SHOWN;
  const initial=Array.from({length:tailSize},(_,i)=>`initial output ${i+1}`);
  initial[0]='# Build the package';
  initial[1]='$ sh -c build';
  const output=Array.from({length:5000},(_,i)=>`bulk output ${i+1}`);
  const reading=initial.slice(-SHOWN).concat(output.slice(0,SHOWN)).join('\n');
  const steps=new InstallSteps(initial.slice(0,2));
  p.installLog.steps.set('vortex',steps);
  p.installLog.follow('');
  fleet.pop();
  const card=()=>p.installLog.of('vortex','h1','v1');
  for (const [name,poller,box,start] of [
    ['add',p.add.installJob,addBox,()=>p.add.installJob.start('h1',{running:true})],
    ['update',p.update.job,updateBox,()=>p.update.job.start('h1',{running:true})],
    ['card',p.installLog,logBox,()=>{p.installLog.follow('vortex',fleet);p.paintCard();}]
  ]) {
    let chunk=initial,next=initial.length,beat,lastPath;
    poller.call=async(path)=>{lastPath=path;return {running:true,lines:chunk,next};};
    poller.clock={setInterval:(poll)=>{beat=poll;return 1;},clearInterval:()=>{}};
    start();
    await Promise.resolve();
    const job=name==='card'?card().job:poller;
    pin(`${name}: initial tail starts at the right line`,box.logText.split('\n')[0],initial.at(-SHOWN));
    if (name==='card') pin('card: the first poll reaches the build step',card().at,2);
    // The user's scroll event may still be pending when the first eviction arrives.
    box.lines.scrollTop=60;
    for (let i=0;i<output.length;i+=500) {
      chunk=output.slice(i,i+500);
      const previous=next;
      next+=chunk.length;
      await beat();
      if (i===0 || next===initial.length+output.length) {
        pin(`${name}: since follows the server cursor after ${i+500} new lines`,lastPath.endsWith(`&since=${previous}`),true);
        pin(`${name}: retention after ${i+500} new lines`,job.lines.length,tailSize);
        pin(`${name}: same reading window after ${i+500} new lines`,box.logText===reading,true);
        pin(`${name}: same scroll offset after ${i+500} new lines`,box.lines?.scrollTop,60);
        pin(`${name}: newest line below the window after ${i+500} new lines`,box.html.includes(`[…]\n${chunk.at(-1)}</pre>`),true);
      }
    }
    if (name==='card') {
      pin('card: evicted build command no longer appears in the scan',steps.reached(job.lines),1);
      pin('card: evicting the build command holds the reached step',card().at,2);
      pin('card: evicting the build words preserves the current step label',box.html.includes('<q>Build the package</q>'),true);
      console.log(`install retention: ${job.lines.length} lines, ${job.lines.reduce((size,line)=>size+line.length,0)} UTF-16 code units, ${job.lines.length} lines per reached scan`);
    }
    if (box.lines) {
      box.lines.scrollTop=box.lines.scrollHeight;
      events.get('scroll')({target:box.lines});
    }
    pin(`${name}: following again shows the true tail`,box.logText===output.slice(-SHOWN).join('\n'),true);
    job.stop();
  }
  if (failures.length) console.log(failures.join('\n'));
  assert.deepEqual(failures,[],'install log retention pins');
  console.log(`install logs: ${pins} pins including retention OK`);
}
console.log('engines page: the list and the card on /engines, parameters on /params, one EngineCatalogPage OK');
'''
        probe = ROOT / "scripts/.probe_engines_page.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"}, capture_output=True, text=True, timeout=60)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(EnginesPagePins().run())
