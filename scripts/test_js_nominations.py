#!/usr/bin/env python3
"""Projection of the server's scores and editing on /benchmarks (#777)."""
from pathlib import Path
import subprocess
from _node import find_node, node_args

ROOT = Path(__file__).resolve().parents[1]
CASES = r"""
import assert from "node:assert/strict";
import { NominationList } from "./static/js/nomination-list.js";
const data = {
  nominations: { code:{id:"code", order:2}, hidden:{id:"hidden",order:4,hidden:true}, all:{id:"all", order:0}, front:{id:"front",order:3,source:"outside"} },
  participants: {a:{id:"a",name:"Blue",passes:0},b:{id:"b",name:"Blue",passes:3},c:{id:"c",name:"Blue II",passes:0},d:{id:"d",hidden:true},e:{id:"e",builtIn:true,passes:null},f:{id:"f",passes:null}},
  models:{a:1,c:1}, sources:{outside:{numbers:{a:23,c:23},order:["a"]}},
  scores:{}, tasks:{}, results:{}
};
const row={total:17,need:4,fresh:1,scores:[{participant:"b",solved:6,state:"yes"},{participant:"a",solved:6,state:"yes"},{participant:"c",solved:3,state:"no"},{participant:"e",solved:0,state:"none"}],pairs:[{plain:"a",repeated:"b",delta:-1,common:3}]};
data.scores={code:row,all:row,front:{...row, scores:[], total:0, fresh:0}};
const list = mode => new NominationList(data,mode);
const all=list("all");
assert.deepEqual(all.rows.map(r=>r.id),["all","code","front"]);
assert.equal(all.row("code").best.participant,"b");
assert.equal(all.row("code").same,1);
assert.equal(all.row("code").passed,2);
assert.equal(all.row("front").external.length,1);
// The controller says which build stands for a model and in what order they go (#792). The page leaves out only whom its filter leaves out.
const site={numbers:{a:36,b:40,c:36},ratings:{a:1412},order:["b","c","a"]};
assert.deepEqual(all.external(site),[{id:"b",number:40,rating:undefined},{id:"c",number:36,rating:undefined},{id:"a",number:36,rating:1412}]);
assert.deepEqual(list("plain").external(site).map(one=>one.id),["c","a"]);
assert.deepEqual([all.external(undefined),all.external({numbers:{},order:[]})],[[],[]]);
assert.equal(all.people.length,5);
assert.deepEqual(list("plain").people.map(p=>p.id),["a","c"]);
assert.deepEqual(list("repeat").people.map(p=>p.id),["b","e"]);
assert.equal(list("plain").row("code").best.participant,"a");
assert.equal(list("plain").row("code").same,0);
assert.deepEqual(list("pairs").rows.map(r=>r.id),["all","code"]);
assert.equal(list("pairs").row("code").pairs[0].delta,-1);
assert.equal(list("repeat").row("code").passed,1);
assert.equal(list("repeat").row("code").untested.length,1);
const base={file:"Blue/weight",engine:"river",thinking:false};
const manual=new NominationList({...data,participants:{
  builtin:{...base,id:"builtin",cell:"first",passes:2,builtIn:true},
  thought:{...base,id:"thought",cell:"second",passes:3,builtIn:true,reasoning:"short"},
  hidden:{...base,id:"hidden",hidden:true}
},builds:{
  first:{...base,id:"unset",cell:"first",passes:null},
  second:{...base,id:"three",cell:"second",passes:3},
  third:{...base,id:"plain",cell:"third",passes:0},
  fourth:{...base,id:"hidden",cell:"fourth"},
  fifth:{...base,id:"auto",cell:"fifth",auto:true}
}},"repeat");
assert.deepEqual(manual.available().map(b=>b.cell),["second","third"]);
console.log("Nominations: filters, ties, pairs, the order of the external readings OK");
import { NominationEdit } from "./static/js/nomination-edit.js";
const calls=[];
const write=async (op,b)=>{
  calls.push([op,b]);
  if (calls.length===2) throw Object.assign(new Error("changed"),{status:409});
  return {revision:b.revision+1,change:{categories:["c"]}};
};
let reads=0;
const edit=new NominationEdit(3,{},write,async()=>{reads++;return 7;});
const values={name:"Green",meaning:null,threshold:null}, questions={add:[{text:"Three?",answer:"3"}]};
await assert.rejects(edit.save(values,questions),{status:409});
assert.equal(edit.saved,true);
assert.equal(reads,1);
assert.equal(calls.length,2);
await edit.save(values,questions);
assert.deepEqual(calls,[["save",{revision:3,name:"Green"}],["tasks",{revision:4,nomination:"c",...questions}],["tasks",{revision:7,nomination:"c",...questions}]]);
await edit.save({...values,threshold:2},{});
assert.deepEqual(calls.at(-1),["save",{revision:8,id:"c",threshold:2}]);
console.log("Partial save, manual retry and stale revision OK");
import { PasswordMemory } from "./static/js/password-memory.js";
{
  const MINUTE=60000;
  let now=1000*MINUTE, gone=0;
  const memory=new PasswordMemory(()=>gone++,()=>now);
  // The timers of the page, pulled by hand: the computer slept, and a timer comes late, or early by the clock.
  const timers=[];
  globalThis.setTimeout=(run,after)=>{timers.push({run,after});return timers.length-1;};
  globalThis.clearTimeout=at=>{if(timers[at])timers[at].run=()=>{};};
  assert.equal(memory.password,"");
  memory.keep("the right words");
  assert.equal(timers.at(-1).after,15*MINUTE);
  now+=14.9*MINUTE;
  timers.at(-1).run();
  assert.equal(memory.password,"the right words","a timer that came early lets nothing go");
  assert.equal(gone,0);
  assert.ok(Math.abs(timers.at(-1).after-0.1*MINUTE)<1);
  now+=0.2*MINUTE;
  assert.equal(memory.password,"","by the clock, with no timer at all");
  memory.keep("again");
  now-=1;
  assert.equal(memory.password,"","a clock set back does not make the time longer");
  memory.keep("and again");
  now+=15*MINUTE;
  timers.at(-1).run();
  assert.equal(gone,1,"the page is told to paint itself without the texts");
  memory.keep("once more");
  const late=timers.at(-1);
  memory.forget();
  late.run();
  assert.equal(gone,1,"a password forgotten leaves no timer behind");
}
console.log("The password is remembered by the clock OK");
globalThis.window = globalThis.document = { addEventListener(){} };
// Importing the dialog also loads the board. No periodic canvas updates in this document.
globalThis.setInterval = () => 1;
globalThis.MutationObserver = class { observe(){} };
globalThis.localStorage = { getItem:()=>null };
const {NominationAnswers} = await import("./static/js/nomination-answers.js");
const {NominationCheck} = await import("./static/js/nomination-check.js");
const {NominationWindow} = await import("./static/js/nomination-window.js");
const {t} = await import("./static/js/i18n.js");
{
  const a = Object.create(NominationAnswers.prototype); a.opened = new Map();
  const book = {revision:2, answers:{lock:"fixture",kept:{p:["a"]}},results:{p:{a:{mark:"yes"}}}};
  a.read(book);
  a.opened.set("p/a",{text:"Pine"});
  a.read({...book,answers:{lock:"fixture",kept:{p:["a","b"]}},results:{p:{...book.results.p,b:{mark:"yes"}}}});
  assert(a.opened.has("p/a"),"another mark should not close an open answer");
  a.read({...book,results:{p:{a:{mark:"no"}}}});
  assert(!a.opened.has("p/a"),"a second attempt replaced this mark");
  a.opened.set("p/a",{text:"Cedar"});
  a.read({...book,answers:{lock:null,kept:{}}});
  assert.equal(a.opened.size,0);
}
{
  // What the bar says in each state of a check: test_js_nomination_check.py.
  const data = {participants:{p:{id:"p"}},nominations:{},check:{state:"failed",done:9,total:11,skipped:2,offers:{p:{missed:{model:2}}}}};
  const check = new NominationCheck({data,page:{admin:false},words:{person:()=>"Elm"}});
  assert.equal(check.minutes(190*60),"3\u00a0h 10\u00a0min");
  assert.equal(check.minutes(180.0000001),"3\u00a0min","a tail of the sum is not a minute");
  assert.match(t("nomEstimate",{n:1,k:1,time:"3 min"}),/^1 participant × 1 task,/);
  assert.match(check.reasonsFor("p").join(" "), /2 tasks/);
  const told = new Set(["hand","changed","over","book","worker"].map(error => {
    data.check.error = error;
    return check.bar();
  }));
  assert.equal(told.size,5,"each error has words of its own");
  const completed={post:async()=>{throw {status:409}},page:{data,load:async()=>{}},box:{close(){}}};
  await NominationWindow.prototype.checkCommand.call(completed,{action:"stop"});
}
console.log("Independent check progress and answer display OK");
const {NominationPeople} = await import("./static/js/nomination-people.js");
const {NominationRows} = await import("./static/js/nomination-rows.js");
{
  // A hidden participant has no row among the scores and no marks on the page: it says itself what it keeps (#793, `Scores::kept`).
  const person=(id,more)=>({id,name:id,engine:"river",file:`${id}/${id}/Q4`,passes:0,version:"b2",...more});
  const kept=(more)=>({hidden:true,kept:{solved:1,asked:2,waiting:0,stale:false,old:[],tasks:["t1"],...more}});
  const data={revision:1,changes:[],sources:{},builds:{},models:{},judging:{},nominations:{all:{id:"all",order:0},code:{id:"code",order:1,name:"Code"}},
    tasks:{t1:{id:"t1",nomination:"code",text:"One?"},t2:{id:"t2",nomination:"code",text:"Two?",removed:true},t3:{id:"t3",nomination:"code",text:"Three?"}},
    participants:{alder:person("alder"),birch:person("birch",kept({stale:true,old:["b1"]})),cedar:person("cedar",kept({solved:0,asked:0,waiting:1,tasks:["t2"]})),dune:person("dune",{hidden:true}),elm:person("elm")},
    results:{alder:{t1:{mark:"yes"},t2:{mark:"skip"}}}};
  const row={total:1,fresh:1,need:1,scored:["t1"],pairs:[],scores:[{participant:"alder",solved:1,asked:1,waiting:0,stale:false,state:"yes"},{participant:"elm",solved:0,asked:0,waiting:0,stale:false,state:"none"}]};
  data.scores={all:row,code:row};
  const page={data,admin:true,user:"Tester",engines:[],mode:"all",open:"",part:"results",task:"",mark:"",answers:{any:()=>false}};
  page.rows=new NominationRows(page);
  const editor={page,rows:page.rows,words:page.rows.words,button:(...args)=>page.rows.button(...args)};
  const people=new NominationPeople(editor), strip=html=>html.replace(/<[^>]*>/g," ").replace(/\s+/g," ").trim();
  const said=id=>{const [,text]=people.line(data.participants[id],"",null).match(/.*<small>([^]*?)<\/small>/s);return strip(text);};
  assert.deepEqual(["alder","birch","cedar","dune","elm"].map(said),["1 of 1","1 of 2 · outdated","waiting for judges","Not tested yet","Not tested yet"]);
  assert.match(people.line(data.participants.birch,"",null),/title="[^"]*b1[^"]*b2|title="[^"]*b2[^"]*b1/,"the hint of an old result names the version it is of");
  const loss=(id,task)=>{let body="";const window=Object.assign(Object.create(NominationWindow.prototype),{page,id,show:(_,html)=>{body=html;}});window.confirm(task);return strip(body);};
  assert.match(loss("code"),/^This will delete 3 tasks and the results of 3 participants\./,"the results of the two hidden ones go too");
  assert.match(loss("t2",data.tasks.t2),/^This will delete 1 task and the results of 1 participant\./,"a hidden one alone has a mark in it, and a task passed over is no result");
  assert.match(loss("t3",data.tasks.t3),/^This will delete 1 task and the results of 0 participants\./);
}
console.log("What a hidden participant keeps, in the two windows OK");
"""
if __name__ == "__main__":
    node = find_node()
    if not node:
        raise SystemExit("Node.js is required for the nomination page test")
    subprocess.run(node_args(node, "--input-type=module"), input=CASES, text=True, cwd=ROOT, check=True)
