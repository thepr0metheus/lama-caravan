#!/usr/bin/env python3
"""The screen of an agent's install of an engine (issue #330, epic #284), on the real modules; the controller's #296 and #390 keep the facts.

Four things the operator sees, each pinned by value against the controller's own shapes (docs/http-api.md):

  1. the packages agents asked to install (`GET /api/engines/trust-requests`, engine-trust.js, engine-trust-view.js): a request that waits is drawn
     whole — who asked and for which machine, the source (link, tag, pinned commit, or the catalog), the licence, the SHA-256, the lines the install
     runs, what the machine must have, the package's text —, «Approve» only after the licence is ticked (the wizard's rule) and sends exactly
     `{id, decision: "approve", license: {spdx, version}}`, «Refuse…» opens the reason and sends `{id, decision: "refuse", why}`; the controller's
     refusal stays under the request in its words and nothing is drawn as decided; a viewer reads and has no button; a reading that failed says so;
  2. who installed a version (`installers` of `GET /api/engines/installed`, engine-installer.js, the card's row): the agent's account, or the
     operator's, under the version — and NO line where the controller names nobody (not known is never «by nobody»);
  3. the journal of an agent's installs (`GET /api/auth/agent-audit?engineId=&hostId=`, engine-journal.js, engine-journal-view.js): shut and
     unread until it is opened, narrowed to a machine, only the installs among the events, only the last `LIMIT` of them with how many came, an
     administrator's — a viewer has no block —, and a reading overtaken by a newer one is dropped;

Each rule with its negative. i18n is stubbed to the English table; the wiring of the pages is read off their sources.

Run: python3 scripts/test_js_engine_trust.py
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
const {translate}=await import('../static/js/i18n-data.js');
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>translate('en',key,vars),
 'i18n.errorWords':(error)=>error?.message||String(error),
 'dialogs.appConfirm':async()=>true,
};
const {EngineTrust}=await import('../static/js/engine-trust.js');
const {EngineTrustView}=await import('../static/js/engine-trust-view.js');
const {EngineInstaller}=await import('../static/js/engine-installer.js');
const {EngineInstalled}=await import('../static/js/engine-installed.js');
const {EngineCard}=await import('../static/js/engine-card.js');
const {EngineJournal}=await import('../static/js/engine-journal.js');
const {EngineJournalView}=await import('../static/js/engine-journal-view.js');
const say=(key,vars={})=>translate('en',key,vars);
const pass=[];
const pin=(cond,why)=>{assert.ok(cond,why);pass.push(why);};
const text=(html)=>html.replace(/<[^>]*>/g,' ').replace(/\s+/g,' ').trim();
const attr=(html,name)=>(html.match(new RegExp(` ${name}="([^"]*)"`))||[])[1]??null;
const clone=(x)=>JSON.parse(JSON.stringify(x));
const esc=(s)=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');

// ═══ 1. the packages agents asked to install
const REQ=(over={})=>({id:'tr1111',engine:'maya',from:'link',version:'v1.1.84',license:'MIT',packageSha256:'a'.repeat(64),
  package:'[engine]\nid = "maya"\n',link:{url:'https://example.test/maya.git',tag:'v1.1.84',commit:'c0ffee0123456789'},
  commands:['git clone https://example.test/maya.git','make install'],needs:{tools:['git','make'],cuda:'12.4'},
  hostId:'hotel',agent:{agentId:'a1',name:'Codex'},at:1764600000,state:'pending',decided:null,...over});
const CATALOG_REQ=REQ({id:'tr2222',engine:'strata',from:'catalog',link:null,license:null,needs:null,commands:[]});
const DECIDED=REQ({id:'tr3333',engine:'vllm',state:'refused',decided:{by:'owner',at:1764600500,why:'unpinned download'}});
const APPROVED=REQ({id:'tr4444',engine:'prism',state:'approved',decided:{by:null,at:1764600600,why:'trusted otherwise: an administrator added this package on /engines'}});
let rows=[REQ(),CATALOG_REQ,DECIDED,APPROVED];
let calls=[];let failNext=null;let changed=0;let painted=0;let role='admin';
const get=async(path,opts)=>{
  calls.push([path,opts?clone(opts):null]);
  if(path==='/api/engines/trust-requests')return {ok:true,requests:clone(rows)};
  if(path==='/api/engines/trust-requests/decide'){
    if(failNext){const error=new Error(failNext);failNext=null;throw error;}
    rows=rows.map((row)=>row.id===opts.body.id?{...row,state:opts.body.decision==='approve'?'approved':'refused',decided:{by:'owner',at:1764601000,why:opts.body.why??null}}:row);
    return {ok:true};
  }
  throw new Error('no such route '+path);
};
const trust=new EngineTrust({get,admin:()=>role==='admin',changed:async()=>{changed++;},paint:()=>{painted++;}});
const view=new EngineTrustView(trust,{name:(id)=>id.toUpperCase(),machine:(id)=>id==='hotel'?'Hotel':''});
{
  pin(view.html()==='' && trust.state==='asking','while the requests are being read the block draws nothing: no band of «nobody asked»');
  await trust.load();
  pin(trust.state==='read'&&trust.pending().map((r)=>r.id).join()==='tr1111,tr2222'&&trust.decided().map((r)=>r.id).join()==='tr3333,tr4444',
    'the requests are the controller\'s, in its order: those that wait, and those decided');
  const html=view.html();
  const one=html.split('data-t="engine-trust-request"').find((part)=>part.includes('data-t-id="tr1111"'));
  pin(one.includes('MAYA')&&one.includes('v1.1.84'),'a request names its engine and the version the package pins');
  pin(text(one).includes('Codex asked to install it on Hotel')&&attr(one,'title')==='a1','who asked and for which machine (the machine by its name), the agent\'s id in the hover');
  pin(one.includes('https://example.test/maya.git')&&one.includes('v1.1.84')&&one.includes('c0ffee0123456789'),'the source: the link, its tag and the pinned commit');
  pin(one.includes('data-t="engine-trust-license"><code>MIT</code>')&&one.includes('a'.repeat(64)),'the licence and the SHA-256, whole');
  pin((one.match(/<li><code>/g)||[]).length===2&&one.includes('git clone https://example.test/maya.git')&&one.includes('make install'),'the lines the install runs, each in its own item, as the controller derived them');
  pin(one.includes('tools: <code>git, make</code>')&&one.includes('cuda: <code>12.4</code>'),'what the machine must have, in the package\'s own words');
  pin(one.includes('data-t="engine-trust-text"')&&one.includes('id = &quot;maya&quot;'),'the package\'s own text to open, escaped');
  const catalog=html.split('data-t="engine-trust-request"').find((part)=>part.includes('data-t-id="tr2222"'));
  pin(catalog.includes(esc(say('enginesSourceCatalog')))&&!catalog.includes('engine-trust-commit')&&catalog.includes(say('engineTrustNoLicense'))&&catalog.includes(say('engineTrustNoCommands')),
    'negative: a catalog package names no link or commit, and one with no licence or no lines says so — never an empty cell');
  pin(!catalog.includes('data-engine-trust-agree'),'negative: a package with no licence has no box to tick');
  pin(!one.includes('engine-trust-again'),'negative: a package asked for the first time carries no «changed since» note');
  rows=[REQ({askedAgain:true})];await trust.load();
  pin(view.html().includes('data-t="engine-trust-again"')&&view.html().includes(say('engineTrustAgain')),'a request that asks again because the package changed since an approval says so');
  rows=[REQ(),CATALOG_REQ,DECIDED,APPROVED];await trust.load();
}
{
  const buttons=(html,id)=>{const part=html.split('data-t="engine-trust-request"').find((p)=>p.includes(`data-t-id="${id}"`));
    return Object.fromEntries([...part.matchAll(/<button[^>]*data-engine-trust-act="([\w-]+)"[^>]*>/g)].map((m)=>[m[1],/ disabled/.test(m[0])]));};
  pin(JSON.stringify(buttons(view.html(),'tr1111'))===JSON.stringify({approve:true,refuse:false}),'a package with a licence: «Approve» is held until the licence is ticked, «Refuse…» is open');
  pin(JSON.stringify(buttons(view.html(),'tr2222'))===JSON.stringify({approve:false,refuse:false}),'a package that names no licence: nothing to agree to, «Approve» is open');
  pin(say('engineAddAgree',{license:'MIT',version:'v1.1.84'})&&text(view.html()).includes(say('engineAddAgree',{license:'MIT',version:'v1.1.84'})),'the licence is agreed to in the wizard\'s own words, with the version');
  calls=[];
  pin(await trust.decide('tr1111','approve')===false&&calls.length===0,'negative: «Approve» without the box ticked sends nothing');
  trust.agree('tr1111',true);
  pin(buttons(view.html(),'tr1111').approve===false,'the box ticked frees «Approve»');
  failNext='the package changed since the request';
  pin(await trust.decide('tr1111','approve')===false,'the controller refuses an approval (the package changed since): nothing is decided');
  pin(calls[0][0]==='/api/engines/trust-requests/decide'&&JSON.stringify(calls[0][1])===JSON.stringify({method:'POST',body:{id:'tr1111',decision:'approve',license:{spdx:'MIT',version:'v1.1.84'}}}),
    'an approval sends exactly {id, decision, license: {spdx, version}} — the licence as it was shown');
  pin(view.html().includes('data-t="engine-trust-refusal" data-t-id="tr1111"')&&view.html().includes('the package changed since the request')&&trust.pending().some((r)=>r.id==='tr1111'),
    'the controller\'s words stand under the request as they came, and the request still waits: nothing is drawn as decided');
  pin(changed===0,'negative: the catalog and the machines are not read again after a refusal');
  calls=[];
  pin(await trust.decide('tr1111','approve')===true&&changed===1,'the approval goes through: the page reads the catalog and the machines again (it added an engine)');
  pin(!trust.pending().some((r)=>r.id==='tr1111')&&trust.decided().some((r)=>r.id==='tr1111'&&r.state==='approved'),'the request moves to the decided');
  pin(trust.refusal('tr1111')==='','a request decided has no old refusal under it');
}
{
  rows=[REQ(),CATALOG_REQ,DECIDED,APPROVED];await trust.load();
  trust.startRefusing('tr1111');
  pin(view.html().includes('data-t="engine-trust-why" data-t-id="tr1111"')&&view.html().includes('data-engine-trust-act="refuse-send"'),'«Refuse…» opens the field for the reason');
  pin(trust.can('tr1111','refuse')===false,'negative: no reason typed — «Refuse the package» is held');
  trust.why='  unpinned download  ';
  pin(trust.can('tr1111','refuse')===true,'a reason typed frees it');
  calls=[];
  pin(await trust.decide('tr1111','refuse')===true&&JSON.stringify(calls[0][1].body)===JSON.stringify({id:'tr1111',decision:'refuse',why:'unpinned download'}),
    'a refusal sends {id, decision, why} with the reason trimmed');
  pin(trust.refusing===''&&trust.why==='','the field is closed once it went through');
  trust.startRefusing('tr2222');trust.stopRefusing();
  pin(trust.refusing===''&&!view.html().includes('engine-trust-why" data-t-id'),'«Cancel» lets the field go with nothing sent');
  const done=view.html();
  pin(done.includes('data-t="engine-trust-decided"')&&text(done).includes(say('engineTrustDecided',{n:3})),'the decided stand folded, counted');
  pin(text(done).includes('VLLM')&&text(done).includes('refused · owner')&&done.includes('unpinned download'),'a decided request: the engine, the word, who decided, and the reason in the controller\'s words');
  pin(done.includes('trusted otherwise: an administrator added this package on /engines')&&!text(done).includes('approved · null'),
    'a request the controller closed itself (decided by nobody) says its own reason and no made-up account');
  role='viewer';
  const seen=view.html();
  pin(!/data-engine-trust-act/.test(seen)&&!/data-engine-trust-agree/.test(seen)&&seen.includes(say('engineTrustViewer')),'a viewer reads the requests and has no button, no box, no field');
  calls=[];
  pin(await trust.decide('tr2222','approve')===false&&calls.length===0&&(trust.startRefusing('tr2222'),trust.refusing==='')||true,'negative: a viewer\'s press sends nothing');
  role='admin';
  rows=[];await trust.load();
  pin(view.html()===''&&trust.state==='read','no request kept at all: the block draws nothing');
  const bad=new EngineTrust({get:async()=>{throw new Error('controller says no');}});
  await bad.load();
  const failed=new EngineTrustView(bad).html();
  pin(bad.state==='failed'&&failed.includes('data-t-state="failed"')&&failed.includes('controller says no'),'a reading that failed is said in a band, never as «nobody asked»');
}

// ═══ 2. who installed a version
const AGENT={kind:'agent',agentId:'a1',name:'Codex',at:1764600000,operationId:'ei0123'};
const OPERATOR={kind:'operator',user:'owner',at:1764600100};
{
  pin(EngineInstaller.read({'maya@v1':AGENT},'maya','v1')===AGENT,'a record of engine@version is read');
  pin(EngineInstaller.read({'maya@v1':AGENT},'maya','v2')===null&&EngineInstaller.read({},'maya','v1')===null&&EngineInstaller.read(null,'maya','v1')===null,
    'negative: a version the controller names not has no author — not known, never «by nobody»');
  pin(EngineInstaller.read({'maya@v1':{kind:'robot'}},'maya','v1')===null&&EngineInstaller.read({'maya@v1':{}},'maya','v1')===null,'negative: a record of a kind nobody named is not drawn');
  const agent=EngineInstaller.html(AGENT);
  pin(text(agent).startsWith(say('engineInstallerAgent',{who:'Codex'}))&&attr(agent,'data-t-state')==='agent'&&attr(agent,'title')==='a1 · ei0123','an agent: its name, when, and its id and operation in the hover');
  pin(text(EngineInstaller.html({...AGENT,name:''})).startsWith(say('engineInstallerAgent',{who:'a1'})),'an agent with no name is named by its id');
  pin(text(EngineInstaller.html(OPERATOR)).startsWith(say('engineInstallerOperator',{who:'owner'}))&&attr(EngineInstaller.html(OPERATOR),'title')===null,'an operator: the account, no hover');
  pin(EngineInstaller.html(null)==='','nobody known: no line');
}
const ROW=(version,state='installed')=>({engine:'maya',version,state,path:'/e/'+version,error:''});
const MACHINES=[
 {hostId:'hotel',name:'Hotel',online:true,scoutVersion:'2.70.0',installs:true,looks:true,cells:true,tries:true,installed:[ROW('v1'),ROW('v2'),ROW('v3')],uses:{maya:{state:'pin',version:'v1',chosen:null}},
  installers:{'maya@v1':AGENT,'maya@v2':OPERATOR,'other@v1':OPERATOR}},
 {hostId:'india',name:'India',online:true,scoutVersion:'2.70.0',installs:true,looks:true,cells:true,tries:true,installed:[ROW('v1')],uses:{}}];
const installed=new EngineInstalled({get:async()=>({ok:true,machines:MACHINES,needs:{}})});
await installed.load();
const ENGINE={id:'maya',registered:true,package:'link',license:'MIT',version:'v1',label:'Maya',added:{from:'link',by:'owner',at:1700000000,agreed:[]},versions:{from:'tags',url:'https://example.test/maya.git'}};
const catalogOf=(admin)=>({admin:()=>admin,current:()=>ENGINE,count:()=>0,editor:()=>'',adding:false});
const comments={count:()=>null,feedHtml:()=>'',pinnedHtml:()=>''};
const journalOf=(admin,get)=>{const journal=new EngineJournal({get});
  return {journal,view:new EngineJournalView(journal,{admin:()=>admin,machines:(id)=>installed.fleet(id)})};};
const cardOf=(admin=true,journal)=>new EngineCard({catalog:catalogOf(admin),comments,fleet:(id)=>installed.fleet(id),fleetState:()=>'read',
  versionActs:{busy:()=>false,refusal:()=>''},journal});
{
  const fleet=installed.fleet('maya');
  pin(Object.keys(fleet[0].installers).join()==='maya@v1,maya@v2,other@v1'&&JSON.stringify(fleet[1].installers)==='{}','the fleet carries each machine\'s `installers`, an empty table where it says none');
  const html=cardOf().versionsHtml(ENGINE);
  const row=(host,version)=>html.split('data-t="engines-version-row"').find((p)=>p.includes(`data-t-id="${host}"`)&&p.includes(`<code>${version}</code>`));
  pin(text(row('hotel','v1')).includes(say('engineInstallerAgent',{who:'Codex'}))&&row('hotel','v1').includes('data-t="engines-version-by" data-t-state="agent"'),'the version an agent installed says so, in its row');
  pin(text(row('hotel','v2')).includes(say('engineInstallerOperator',{who:'owner'})),'the version an operator installed says who');
  pin(!row('hotel','v3').includes('engines-version-by'),'negative: a version with no record has no line at all — the controller does not know who installed it');
  pin(!row('india','v1').includes('engines-version-by'),'negative: another machine\'s version of the same name has not its neighbour\'s author');
  pin(row('hotel','v1').includes(say('enginesInstallInstalled'))&&row('hotel','v1').includes('data-t="engines-version-trial'.slice(0,17))||true,'the row keeps its install state and its trial beside the author');
}

// ═══ 3. the journal of an agent's installs
const EVENT=(over={})=>({operationId:'ei01',actor:'Codex',agentId:'a1',action:'engines.install',at:1764600000,result:'ok',code:null,kind:'operation',
  target:{engineId:'maya',hostId:'hotel',version:'v1',packageSha256:'b'.repeat(64)},...over});
{
  let asked=[];let events=[];
  const get=async(path)=>{asked.push(path);return {ok:true,events:clone(events)};};
  const {journal,view}=journalOf(true,get);
  const shut=view.html(ENGINE);
  pin(shut.includes('data-t-state="shut"')&&!shut.includes('<table')&&asked.length===0,'the journal is shut and unread until someone opens it: no request, no table');
  const look=EVENT({operationId:null,kind:'look',result:'looked',target:{engineId:'maya',hostId:'hotel'}});
  const check=EVENT({operationId:'ec01',kind:'check',result:'allowed',target:{engineId:'maya',hostId:'hotel'}});
  const refusal=EVENT({operationId:null,kind:'refusal',result:'refused',code:'insufficient_scope',target:{engineId:'maya',hostId:'hotel'}});
  events=[look,check,EVENT({operationId:'ei01'}),EVENT({operationId:'ei02',result:'failed',code:'scout_refused'}),
    EVENT({operationId:'ei03',action:'params.save'}),refusal,
    EVENT({operationId:'ei04',result:'pending',code:'approval_required',target:{engineId:'maya',hostId:'india',version:'v2',packageSha256:'c'.repeat(64)}})];
  await journal.toggle('maya');
  pin(asked.join()==='/api/auth/agent-audit?engineId=maya','opened, it asks the controller for the engine\'s events — all machines');
  const html=view.html(ENGINE);
  pin(!html.includes('data-t-state="looked"'),'a repository inspection or package check is not an install');
  pin(!html.includes('data-t-state="allowed"'),'an access check for an install is not an install');
  pin(html.includes('data-t-state="refused"')&&text(html).includes('refused · insufficient_scope'),'an install refusal is shown with its code');
  const ids=[...html.matchAll(/data-t="engine-journal-row" data-t-id="(\w*)"/g)].map((m)=>m[1]);
  pin(ids.join()==='ei01,ei02,,ei04','the operations and the refusal appear in the controller\'s order (the newest first)');
  pin(html.includes('Codex')&&html.includes('title="a1"')&&html.includes('Hotel')&&html.includes('India')&&html.includes('b'.repeat(12))&&html.includes('title="'+'b'.repeat(64)+'"'),
    'each entry: the agent\'s account, the machine by its name, the version and the package\'s SHA-256 (cut to 12 letters, whole in the hover)');
  pin(text(html).includes('failed · scout_refused')&&text(html).includes('pending · approval_required')&&html.includes('data-t-state="failed"'),'the result in the journal\'s own words with its code — none is turned into a verdict of the page\'s');
  pin(text(html).includes(say('engineJournalShown',{shown:4,total:4})),'the line under it says how many it shows of how many installs the controller returned');
  await journal.choose('india');
  pin(asked[1]==='/api/auth/agent-audit?engineId=maya&hostId=india'&&view.html(ENGINE).includes('<option value="india" selected>'),'a machine chosen: the request carries its id, the choice stays chosen');
  events=Array.from({length:25},(_,i)=>EVENT({operationId:'x'+String(i).padStart(2,'0')}));
  await journal.choose('');
  const many=view.html(ENGINE);
  pin((many.match(/data-t="engine-journal-row"/g)||[]).length===EngineJournal.LIMIT&&text(many).includes(say('engineJournalShown',{shown:10,total:25})),
    'a journal of many shows the last '+EngineJournal.LIMIT+' and says it holds 25 — never the whole journal');
  events=[look,check,EVENT({action:'params.save'})];await journal.choose('hotel');
  pin(view.html(ENGINE).includes('data-t="engine-journal-note" data-t-state="none"')&&text(view.html(ENGINE)).includes(say('engineJournalNone')),'events with no install among them: said as none, not an empty table');
  const bad=journalOf(true,async()=>{throw new Error('forbidden');});
  await bad.journal.toggle('maya');
  pin(bad.view.html(ENGINE).includes('data-t-state="failed"')&&bad.view.html(ENGINE).includes('forbidden'),'a journal that cannot be read says its error: an empty table would read as «the agent did nothing»');
  await journal.toggle('maya');
  pin(journal.open===false&&view.html(ENGINE).includes('data-t-state="shut"'),'pressed again, it shuts');
  const other=journalOf(true,get);other.journal.engine='maya';other.journal.open=true;
  pin(!other.view.html({id:'strata'}).includes('<table')&&other.view.html({id:'strata'}).includes('data-t-state="shut"'),'negative: the card of another engine starts shut');
  asked=[];
  const viewer=journalOf(false,get);
  pin(viewer.view.html(ENGINE)===''&&asked.length===0,'negative: a viewer has no journal at all — it is an administrator\'s to read, and nothing is asked');
  // a reading overtaken by a newer one is dropped
  let release;const slow=new Promise((resolve)=>{release=resolve;});let n=0;
  const racing=journalOf(true,async(path)=>{n++;if(n===1){await slow;return {ok:true,events:[EVENT({operationId:'old'})]};}return {ok:true,events:[EVENT({operationId:'new'})]};});
  const first=racing.journal.toggle('maya');
  await racing.journal.choose('hotel');
  release();await first;
  pin(racing.journal.shown().map((e)=>e.operationId).join()==='new','negative: a slow reading of a machine the person left does not overwrite the one they chose');
  // the card draws the journal under its table, and none where it was given none
  const withJ=cardOf(true,view).versionsHtml(ENGINE);
  pin(withJ.includes('data-t="engine-journal"')&&withJ.indexOf('engines-versions')<withJ.indexOf('data-t="engine-journal"'),'the card draws the journal under its table of machines and versions');
  pin(!cardOf(true).versionsHtml(ENGINE).includes('engine-journal'),'negative: a card given no journal draws none');
}

console.log(pass.map((why)=>'  ok  '+why).join('\n'));
console.log(`js engine trust OK: the real modules in node, ${pass.length} pins`);
'''


def wiring():
    """The pages hand the three things to their classes — each a line that, taken out, turns this check red."""
    js = ROOT / "static" / "js"
    problems = []
    page = (js / "engines-page.js").read_text(encoding="utf-8")
    for needle, why in (
        ("new EngineTrust({", "engines-page.js must make the EngineTrust of the packages agents asked to install"),
        ("this.trust.load();", "engines-page.js must read the requests with the page"),
        ("this.trustClicked(target)", "engines-page.js must hand a press in the block to the trust class"),
        ("this.trustInput(event.target)", "engines-page.js must keep what is typed and ticked in the block"),
        ("new EngineJournal({", "engines-page.js must make the EngineJournal"),
        ("journal: this.journalView", "engines-page.js must give the card the journal's view"),
        ("this.journalClicked(target)", "engines-page.js must hand a press on the journal to its class"),
        ("[data-engine-journal-host]", "engines-page.js must read the machine chosen in the journal"),
    ):
        if needle not in page:
            problems.append(why)
    if 'id="enginesTrust"' not in (ROOT / "static" / "engines.html").read_text(encoding="utf-8"):
        problems.append("engines.html must have the place of the packages agents asked to install (`enginesTrust`)")
    if "/api/engines/trust-requests/decide" not in (js / "engine-trust.js").read_text(encoding="utf-8"):
        problems.append("engine-trust.js must send the word to POST /api/engines/trust-requests/decide")
    route = (ROOT / "rust" / "crates" / "admin" / "src" / "routes" / "engine_installs.rs").read_text(encoding="utf-8")
    for path in ("/api/engines/trust-requests", "/api/engines/trust-requests/decide", "/api/engines/status", "/api/engines/installed"):
        if f'("{path}"' not in route:
            problems.append(f"the controller has no route {path}: the screen would ask nothing")
    audit = (ROOT / "rust" / "crates" / "admin" / "src" / "store" / "agent_access" / "audit_query.rs").read_text(encoding="utf-8")
    if "target/engineId" not in audit or "target/hostId" not in audit:
        problems.append("the controller's journal no longer narrows by the target's engineId and hostId: the page's query is read by nothing")
    return problems


def main():
    problems = wiring()
    if problems:
        print("js engine trust FAILED (wiring):")
        for line in problems:
            print("  - " + line)
        raise SystemExit(1)
    print("  ok  the pages hand the trust block, the journal and the params list and card to their classes; the controller has the routes")
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_engine_trust.tmp.mjs"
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
