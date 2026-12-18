#!/usr/bin/env python3
"""The block «Weight endings» on /engines (issue #722, step 3), on the real modules with the answers the controller gives.

What is pinned:
  1. the list (`WeightEndings`): read from `GET /api/weight-endings`; an answer that is no list is a reading that failed, never an empty
     list; the words, their warnings, the endings the rule counts by now and the author of the last save are kept as they came; `add()` and
     `remove()` write the WHOLE list and keep what the ANSWER says, not what was typed; a viewer writes nothing; a second write while one is
     on its way writes nothing; a refusal leaves the typed word in the field and the saved list on the screen; an older reading that ends
     last does not overwrite the newer;
  2. the block (`WeightEndingsView`): reading, failed and empty are three pictures, never one empty box; a word is a tag with its dot and
     its own «×», and a viewer has no «×», no field and no «Add»; the hint says the shape of a word; a warned word is marked and its reason
     is said under the list, as a warning and not as the red refusal (the write went through); a refusal is red and says the word; the foot
     says what the rule counts by now and who saved the list last, and names no author where none saved; the block folds; a list that did not
     come offers «Read again»;
  3. the presses: the arrow folds, «Add» of the head opens a folded block and puts the keyboard in the field, «×» takes a word back, Enter in
     the field is the same press as its button, «Read again» does the reading the page did when it opened and disables itself while the answer
     is away, a press or a field that is not the block's is nobody's;
  4. the words: every key the block says is in all six languages; the controller's refusal of a word is said by `weightEndingsWord`, with
     the word in it, its refusal of too many words by `weightEndingsMost`, with the limit and the number sent in it; and an answer the
     page cannot read is said by the block's own words for a list that did not come, never by the page's English.

Run: python3 scripts/test_js_weight_endings.py
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class WeightEndingsPins:
    """Run the real classes with explicit IO answers and a small fake DOM."""

    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
const en=(await import('../static/js/i18n/en.js')).default;
const say=(key,vars={})=>String(en[key]??key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`);
// What the screen shows: the view escapes its words, so a check on them is a check on the unescaped line.
const plain=(h)=>String(h).replace(/&#39;/g,"'").replace(/&quot;/g,'"').replace(/&lt;/g,"<").replace(/&gt;/g,">").replace(/&amp;/g,"&");
globalThis.__stubReturns={'i18n.t':say,'i18n.errorWords':(error)=>String(error?.message||error)};
globalThis.__stubValues={'i18n.lang':'en'};
const {WeightEndings}=await import('../static/js/weight-endings.js');
const {WeightEndingsView}=await import('../static/js/weight-endings-view.js');
const settle=async(until)=>{for(let i=0;i<200&&!until();i++)await new Promise(r=>setImmediate(r));assert.ok(until(),'settled');};
const read=async(body,admin=true)=>{const e=new WeightEndings({get:async()=>body,admin:()=>admin,paint:()=>{}});await e.load();return e;};

// ── what the controller answers: the same body for a reading and for a save (#722)
const ANSWER={ok:true,endings:['wts','msgpack'],warnings:[{word:'msgpack',code:'beside',says:'every model\'s folder keeps files of this ending beside its weights'}],
  changed:{kind:'operator',user:'owner',at:1700000000},formats:['.gguf','.wts','.msgpack']};
const calls=[];let answer=ANSWER,saveError=null,readError=null;
const get=async(path,opts={})=>{
  calls.push([path,opts.body,opts.method||'GET']);
  if(path==='/api/weight-endings'){if(readError)throw readError;return answer;}
  if(path==='/api/weight-endings/save'){if(saveError)throw saveError;return answer;}
  throw new Error(`unexpected ${path}`);
};
let admin=true,painted=0;
const ends=new WeightEndings({get,admin:()=>admin,paint:()=>painted++});

// ═══ 1. the list
assert.equal(ends.state,'asking');assert.equal(ends.known,false,'negative: before the reading nothing is known');
await ends.load();
assert.equal(ends.state,'read');assert.deepEqual(ends.words,['wts','msgpack']);
assert.deepEqual(ends.formats,['.gguf','.wts','.msgpack'],'the endings the rule counts by now, as the controller says them');
assert.equal(ends.warning('msgpack').code,'beside');assert.equal(ends.warning('wts'),null,'a word the caravan had no reason to know carries no warning');
assert.equal(ends.changedBy.user,'owner');assert.ok(painted>=1,'drawn anew');
readError=new Error('the controller is not answering');const unread=new WeightEndings({get});await unread.load();readError=null;
assert.equal(unread.state,'failed');assert.ok(unread.error.includes('not answering'),'a reading that failed is said, not hidden');
answer=Object.assign({},ANSWER,{endings:undefined});const odd=new WeightEndings({get});await odd.load();answer=ANSWER;
assert.equal(odd.state,'failed','negative: an answer with no list is a reading that failed, never an empty list');
assert.equal(odd.error,say('weightEndingsUnread'),"and it is said by the block's own words: a person is never shown the page's English");

calls.length=0;await ends.add();
assert.equal(calls.length,0,'negative: an empty field writes nothing');
ends.draft='  .wts2  ';calls.length=0;await ends.add();
assert.deepEqual(calls[0],['/api/weight-endings/save',{endings:['wts','msgpack','  .wts2  ']},'POST'],
  'the field is sent as the person left it: the controller, not the page, reads the word');
answer=Object.assign({},ANSWER,{endings:['wts','msgpack','wts2']});
ends.draft='tile';await ends.add();await settle(()=>!ends.busy);
assert.deepEqual(ends.words,['wts','msgpack','wts2'],'what stands is what the answer says, not what was typed');
assert.equal(ends.draft,'','the field is empty once the word was written');
answer=ANSWER;calls.length=0;await ends.remove('wts');
assert.deepEqual(calls[0][1],{endings:['msgpack','wts2']},'a word taken back is the whole list written without it');

calls.length=0;admin=false;
assert.equal(ends.add(),false);assert.equal(ends.remove('msgpack'),false);
assert.equal(calls.length,0,'negative: a viewer writes nothing');admin=true;
assert.equal(ends.remove(''),false,'negative: no word, no write');

saveError=Object.assign(new Error('an ending is one word of lower-case letters and digits'),{data:{key:'weightEndingsWord',params:{ending:'..x'}}});
ends.draft='..x';
const gone=await ends.save([...ends.words,'..x']);
assert.equal(gone.done,false);assert.ok(ends.refused,'the refusal is kept for the block to say');
assert.equal(ends.draft,'..x','the word stays in the field');
assert.deepEqual(ends.words,['wts','msgpack'],'the list under a refusal is the saved one, not what the person typed');
saveError=null;ends.draft='';
calls.length=0;answer=Object.assign({},ANSWER,{endings:undefined});
const blind=await ends.save([...ends.words,'tile']);answer=ANSWER;
assert.equal(calls[0][2],'POST','a save whose answer cannot be read was a real write');
assert.equal(blind.done,false,'negative: it is not done: the block cannot say what stands now');
assert.equal(blind.error.message,say('weightEndingsUnread'),"and it says why in the screen's words");
assert.deepEqual(ends.words,['wts','msgpack'],'the list under it stays the one the block had');

let hold,busyGets=0;const busy=new WeightEndings({get:()=>{busyGets++;return new Promise((r)=>{hold=r;});},admin:()=>true,paint:()=>{}});
const first=busy.save(['a']);
await busy.save(['b']);
assert.equal(busyGets,1,'negative: a second write while one is on its way sends nothing');
hold(ANSWER);await first;
const order=[];const racing=new WeightEndings({get:()=>new Promise((r)=>order.push(r)),admin:()=>true,paint:()=>{}});
const one=racing.load(),two=racing.load();
order[1]({endings:['new']});await two;order[0]({endings:['old','older']});await one;
assert.deepEqual(racing.words,['new'],'negative: an older reading that ends last does not overwrite the newer');

// ═══ 2. the block
await ends.load();
const view=new WeightEndingsView(ends,{});
const html=view.html(), text=plain(html);
assert.ok(html.includes('id="weight-endings"')&&html.includes('data-t="weight-endings"')&&html.includes('data-t-state="read"'));
assert.ok(text.includes(say('weightEndingsTitle'))&&text.includes(say('weightEndingsNote')),'the title and the one phrase of what the list is for');
assert.ok(html.includes('<small>2</small>'),'the counter beside the title');
assert.ok(text.includes(say('weightEndingsHint')),'the shape of a word is said under the field');
assert.ok(html.includes('data-t="weight-endings-word" data-t-id="msgpack"')&&text.includes('>.msgpack<'),'each word a tag of its own, with its dot');
assert.ok(html.includes('data-t-warn="none"'),'a word the rule has no note about says that out loud');
assert.equal((html.match(/data-t="weight-endings-remove"/g)||[]).length,2,'each word has its «×»');
assert.ok(html.includes('data-weight-endings-form')&&html.includes('data-weight-endings-field="word"'),'the field and its button');
assert.ok(/<input[^>]*value=""/.test(html),'the field stands empty');
admin=false;const seen=view.html(), seenText=plain(seen);
assert.ok(!seen.includes('data-weight-endings-remove')&&!seen.includes('data-weight-endings-form')&&!seen.includes('data-weight-endings-act="add"'),
  'negative: a viewer sees the words and the counter and writes none');
assert.ok(seenText.includes('>.msgpack<')&&seenText.includes(say('weightEndingsTitle')),'and sees the list itself');
admin=true;
ends.folded=true;assert.ok(!view.html().includes('data-t="weight-endings-words"')&&view.html().includes('data-t-fold="folded"'),'folded: the head only');
ends.folded=false;

assert.ok(new WeightEndingsView(new WeightEndings({get})).html().includes('data-t-state="reading"'),'a list not read yet says it is being read');
const failedHtml=new WeightEndingsView(unread).html();
assert.ok(failedHtml.includes('data-t-state="failed"')&&plain(failedHtml).includes('not answering'),'a list that failed says why, not an empty box');
const pressOf=(act)=>({closest:(s)=>s==='[data-weight-endings-act]'?{dataset:{weightEndingsAct:act}}:null});
assert.ok(failedHtml.includes('data-t="weight-endings-retry"')&&plain(failedHtml).includes(say('weightEndingsRetry')),
  'a list that did not come offers to read it again, in the screen\'s words, and a viewer is offered it too');
assert.ok(!failedHtml.includes('disabled'),'and the offer stands free while no answer is away');
const failedView=new WeightEndingsView(unread,{});calls.length=0;
assert.equal(failedView.clicked(pressOf('retry')),true,'«Read again» is the block\'s own press');
assert.deepEqual(calls[0],['/api/weight-endings',undefined,'GET'],'and it asks the same reading the page asked when it opened');
await settle(()=>unread.state==='read');
let slowReads=0;let holdSlow;const slow=new WeightEndings({get:()=>{slowReads++;return new Promise((r)=>{holdSlow=r;});},admin:()=>true,paint:()=>{}});
const slowFirst=slow.load();holdSlow({ok:true});await slowFirst;
assert.equal(slow.reading,false,'the block knows the answer came, even an answer it cannot read');
const slowView=new WeightEndingsView(slow,{});
assert.ok(!slowView.html().includes('disabled'),'negative: no answer away, so nothing is greyed');
slowView.clicked(pressOf('retry'));
assert.ok(slowView.html().includes('data-t="weight-endings-retry" disabled'),'«Read again» is disabled while the answer is away');
slowView.clicked(pressOf('retry'));
assert.equal(slowReads,2,'negative: a second press while the reading is on its way sends nothing');
holdSlow({endings:[]});await settle(()=>!slow.reading);
const emptyHtml=new WeightEndingsView(await read({ok:true,endings:[],warnings:[],formats:[]})).html();
assert.ok(emptyHtml.includes('data-t-state="empty"')&&plain(emptyHtml).includes(say('weightEndingsEmpty')),"an empty list says the caravan takes only the engines' formats");
assert.ok(!emptyHtml.includes('data-t="weight-endings-words"'),'negative: and draws no list of words');
assert.ok(emptyHtml.includes('data-weight-endings-form'),'an empty list still offers the field: that is where the first word comes from');
assert.ok(!emptyHtml.includes('weight-ends-foot'),'negative: nothing to count and no author, so no foot');

const warned=view.html(), warnedText=plain(warned);
assert.ok(warned.includes('data-t-warn="beside"')&&warned.includes('is-warned'),'the warned word is marked');
assert.ok(warnedText.includes(say('weightEndingsWarnBeside',{ending:'.msgpack'}))&&warnedText.includes(say('weightEndingsWarnUndo')),
  "its reason is said in the screen's words, and so is that the same field takes the word back");
assert.equal((warned.match(/data-t="weight-endings-warn"/g)||[]).length,1,'one line per warned word');
const oddWarn=new WeightEndingsView(await read(Object.assign({},ANSWER,{warnings:[{word:'msgpack',code:'tidy',says:'the controller found a reason this page has no words for'}]})));
const oddHtml=plain(oddWarn.html());
assert.ok(oddHtml.includes(say('weightEndingsWarnOther',{ending:'.msgpack'})),'a code the page has no words for is said by the general line, not by silence');
assert.ok(!oddHtml.includes("the controller found a reason"),"and the controller's own words are not put on the screen in its language");
assert.ok(warned.includes('class="weight-ends-warn"')&&!warned.includes('weight-ends-refused'),'a warning is not a refusal: the write went through');
ends.refused=new Error('an ending is one word of lower-case letters and digits, with no dot and no slash: ..x');
const refused=view.html();
assert.ok(refused.includes('class="weight-ends-refused"')&&plain(refused).includes('..x'),'a refusal is red and names the word');
ends.refused=null;
assert.ok(warnedText.includes(say('weightEndingsCounts',{endings:'.gguf, .wts, .msgpack'})),'the endings the rule counts by now');
assert.ok(warned.includes('data-t="weight-endings-saved" data-t-kind="operator"'),'who saved the list last, in the shape the controller writes an author');
const blank=new WeightEndingsView(await read(Object.assign({},ANSWER,{changed:null}))).html();
assert.ok(!blank.includes('weight-ends-saved'),'negative: a caravan that never saved the list names no one');
const agentSaved=new WeightEndingsView(await read(Object.assign({},ANSWER,{changed:{kind:'agent',agentId:'a1',name:'Codex',at:1700000000}}))).html();
assert.ok(agentSaved.includes('data-t="weight-endings-saved" data-t-kind="agent"')&&plain(agentSaved).includes('Codex'),'an agent saved it: said as an agent, by the name the administrator gave it');

// ═══ 3. the presses
const focused=[];
const doc={getElementById:()=>null,querySelector:(sel)=>sel===WeightEndingsView.FIELD?{focus:()=>focused.push(sel)}:null};
const v2=new WeightEndingsView(ends,{doc});
const press=(act,word)=>({closest:(s)=>s==='[data-weight-endings-act]'?{dataset:{weightEndingsAct:act,weightEndingsWord:word}}:null});
assert.equal(v2.clicked(press('fold')),true);assert.equal(ends.folded,true,'the arrow folds the block');
assert.equal(v2.clicked(press('fold')),true);assert.equal(ends.folded,false,'and opens it');
calls.length=0;assert.equal(v2.clicked(press('remove','msgpack')),true);
assert.deepEqual(calls[0][1],{endings:['wts']},'«×» writes the list without the word');
await settle(()=>!ends.busy);
assert.equal(v2.clicked({closest:()=>null}),false,'negative: a press that is not the block\'s is nobody\'s');
calls.length=0;v2.clicked({closest:()=>null});assert.equal(calls.length,0,'and writes nothing');
ends.folded=true;focused.length=0;v2.clicked(press('add'));
assert.equal(ends.folded,false,'«Add» of the head opens a folded block');
assert.deepEqual(focused,[WeightEndingsView.FIELD],'and puts the keyboard in the field');
ends.folded=false;
assert.equal(v2.input({matches:(s)=>s===WeightEndingsView.FIELD,value:'.wts'}),true);assert.equal(ends.draft,'.wts','typing is kept');
assert.equal(v2.input({matches:()=>false}),false,'negative: another field is not the block\'s');
ends.draft='wts3';calls.length=0;
assert.equal(v2.submitted({matches:(s)=>s===WeightEndingsView.FORM}),true);await settle(()=>!ends.busy);
assert.deepEqual(calls[0][1],{endings:['wts','msgpack','wts3']},'Enter in the field is the same press as its button');
calls.length=0;assert.equal(v2.submitted({matches:()=>false}),false);assert.equal(calls.length,0,'negative: another form is not the block\'s');

// ═══ 4. the words
const source=['weight-endings.js','weight-endings-view.js'].map((f)=>fs.readFileSync(`static/js/${f}`,'utf8')).join('\n');
const langs={};for(const l of ['en','ru','zh','es','de','ar']) langs[l]=(await import(`../static/js/i18n/${l}.js`)).default;
const used=new Set([...source.matchAll(/"((?:weightEndings)[A-Za-z0-9_]+)"/g)].map((m)=>m[1]));
for(const code of ['own','folder','package','framework','service','beside']) used.add('weightEndingsWarn'+code[0].toUpperCase()+code.slice(1));
assert.ok(used.size>=21,`the block says ${used.size} words, and all of them are checked`);
for(const key of used) for(const l of Object.keys(langs)) assert.ok(langs[l][key],`the key ${key} has no words in ${l}`);
assert.ok(langs.en.weightEndingsWord.includes('{ending}')&&langs.ru.weightEndingsWord.includes('{ending}'),'the refusal of a word carries the word in it');
for(const l of ['en','ru']) assert.ok(langs[l].weightEndingsMost.includes('{most}')&&langs[l].weightEndingsMost.includes('{count}'),
  `the refusal of too many words carries the limit and the number sent in ${l}: ${langs[l].weightEndingsMost}`);
assert.ok(!source.includes('warn.code')||source.includes('WARN'),'a warning the page has no words for is said by the general line, never by silence');

console.log('weight endings: the list, the block, its presses and the words OK');
'''
        probe = ROOT / "scripts/.probe_weight_endings.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n"}, capture_output=True, text=True, timeout=60)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(WeightEndingsPins().run())
