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
  models:{a:1,c:1}, sources:{outside:{numbers:{a:23,c:23}}},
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
console.log("Nominations: filters, ties, pairs, one external reading per model OK");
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
"""
if __name__ == "__main__":
    node = find_node()
    if not node:
        raise SystemExit("Node.js is required for the nomination page test")
    subprocess.run(node_args(node, "--input-type=module"), input=CASES, text=True, cwd=ROOT, check=True)
