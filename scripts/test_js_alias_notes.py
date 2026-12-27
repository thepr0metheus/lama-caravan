#!/usr/bin/env python3
"""The notes beside the values of an alias, on the pages (issue #692, step 3): /params writes them, the build form shows them.
The real modules with a disposable fake DOM, and the same words the controller says (step 2, `valueNotes`).

What is pinned:
  1. the draft: it keeps the rows of `valueNotes` as the controller sends them and sends them whole at every save — a save of another field
     of the alias leaves the notes of the owner where they are (the controller clears what a save omits); a note belongs to a value, so a
     list's note is shared by the engine IDs, a renamed variant takes its note along, a variant taken out leaves its note in the draft;
     a value written twice, and words with no value, stop «Save» before the controller is asked;
  2. the editor of /params: a list has rows in the tab of its engine ID in place of the comma field, a switch has its two constant rows, a
     number, file or text has the block of hints; the lock of a row the role needs;
  3. the build form's list (`ValueCombo`): its rows, its keys — arrows, Enter, Escape, Tab —, its roles for a screen reader, the note of the
     value chosen under the field;
  4. the words: every key the pages say is in all six languages.
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class AliasNotesPins:
    """Run the real modules with explicit answers and a small fake DOM."""

    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
const en=(await import('../static/js/i18n/en.js')).default;
const say=(key,vars={})=>String(en[key]??key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`);
globalThis.__stubReturns={'i18n.t':say,'i18n.errorWords':(error)=>String(error?.message||error),'dialogs.appConfirm':async()=>true};
const {AliasDraft}=await import('../static/js/alias-draft.js');
const {AliasCommandText}=await import('../static/js/alias-command-text.js');

// ═══ 1. the draft
const listRow=()=>({id:'u-split',name:'Split',comment:'How to split',group:'g',place:1,role:null,template:{type:'list'},
  commands:{E2:{words:['--split-mode','{v}'],choices:['none','layer','row']},E3:{words:['--split-mode','{v}'],choices:['layer','row','tensor']}},
  valueNotes:[{value:'layer',note:'by layers'},{value:'row',note:'by rows'},{value:'gone',note:'a variant nobody names now'}]});
{
  const d=AliasDraft.of(listRow());
  assert.equal(d.dirty,false,'the notes read from the alias are not a change');
  assert.deepEqual(d.payload().valueNotes,[{value:'layer',note:'by layers'},{value:'row',note:'by rows'},{value:'gone',note:'a variant nobody names now'}],
    'a save of any field sends the notes whole, those of a variant nobody names now too: the controller clears what a save omits');
  d.name='Split mode';assert.equal(d.payload().valueNotes.length,3,'a change of another field keeps the notes in the payload');
  assert.equal(d.noteOf('layer'),'by layers');assert.equal(d.noteOf('none'),'');
  d.setNote('layer','by layers, fast');assert.equal(d.dirty,true);assert.equal(d.noteOf('layer'),'by layers, fast');
  d.setNote('none','one card');assert.deepEqual(d.payload().valueNotes.at(-1),{value:'none',note:'one card'},'a note for a variant that had none');
  d.setNote('none','  ');assert.equal(d.notes.some((r)=>r.value==='none'),false,'words cleared: the row goes');
  // a note is the alias\'s: the tab of another engine ID says the same words
  assert.equal(d.noteOf('row'),'by rows','one note for E2 and E3');
  // taking a variant out of the last engine ID that names it leaves its note in the draft (the owner\'s decision 1)
  d.removeChoice('E3',2);assert.deepEqual(d.typed.E3.choices,['layer','row']);
  d.removeChoice('E2',0);d.removeChoice('E2',1);
  assert.equal(d.noteOf('gone'),'a variant nobody names now','negative: a note is not dropped with its row');
  assert.ok(d.payload().valueNotes.some((r)=>r.value==='gone'),'and goes on being sent');
  // a rename takes the note along where nobody else names the old word, and copies it where another engine ID does
  const r=AliasDraft.of(listRow());
  r.renameChoice('E2',1,'layers');assert.equal(r.noteOf('layers'),'by layers','E3 still names «layer»: the note is copied');assert.equal(r.noteOf('layer'),'by layers');
  r.renameChoice('E3',2,'tensors');assert.equal(r.noteOf('tensors'),'','a variant with no note takes none');
  const q=AliasDraft.of(listRow());q.removeTab('E3');q.renameChoice('E2',2,'rows');assert.equal(q.noteOf('rows'),'by rows');assert.equal(q.noteOf('row'),'','no engine ID names «row» now: the note moved');
  // a blank row is no variant, and is not sent
  const b=AliasDraft.of(listRow());b.addChoice('E2');assert.deepEqual(b.typed.E2.choices.at(-1),'');
  assert.deepEqual(AliasCommandText.store('list',b.typed.E2).choices,['none','layer','row'],'a blank variant is not stored');
  // the same word twice in one engine ID stops the save
  const t=AliasDraft.of(listRow());t.addChoice('E2');t.renameChoice('E2',3,'layer');assert.deepEqual(t.noteProblem,{key:'paramsNotesTwice',value:'layer'});
  t.removeChoice('E2',3);assert.equal(t.noteProblem,null);
}
{
  const d=AliasDraft.of({id:'u-ctx',name:'Window',comment:'c',group:'g',template:{type:'number',integer:true,min:512,max:131072},commands:{E1:{words:['--ctx-size','{v}']}},valueNotes:[{value:'8192',note:'chat'}]});
  assert.equal(d.dirty,false);
  d.addHint();assert.deepEqual(d.notes.at(-1),{value:'',note:''});assert.equal(d.dirty,false,'a blank row is no change: nothing is sent for it');
  assert.equal(d.payload().valueNotes.length,1);
  d.setHint(1,'note','words with no value');assert.deepEqual(d.noteProblem,{key:'paramsNotesNoValue',value:''},'words with no value stop «Save»');
  d.setHint(1,'value','8192');assert.deepEqual(d.noteProblem,{key:'paramsNotesTwice',value:'8192'},'a value twice stops «Save»');
  d.setHint(1,'value','65536');assert.equal(d.noteProblem,null);assert.deepEqual(d.payload().valueNotes,[{value:'8192',note:'chat'},{value:'65536',note:'words with no value'}],'the rows keep their order');
  d.removeHint(0);assert.deepEqual(d.payload().valueNotes.map((r)=>r.value),['65536']);
  d.setHint(0,'note','');assert.equal(d.payload().valueNotes.length,1,'a hint with no words stays a hint: a number, file or text row says its value');
  const none=AliasDraft.of({id:'u-x',name:'x',comment:'c',group:'g',template:{type:'text'},commands:{E1:{words:['--p','{v}']}}});
  assert.deepEqual(none.payload().valueNotes,[],'an alias with no note says so: the field is there, empty — a save with no field keeps what the alias had');
  d.removeHint(0);assert.deepEqual(d.payload().valueNotes,[],'the notes all taken out are an explicit empty list: that is what clears them');
  d.setType('text');assert.deepEqual(d.notes,[],'another type: the notes of the old one are not read as its own');
}
{
  const d=AliasDraft.of({id:'u-fa',name:'Flash',comment:'c',group:'g',template:{type:'boolean'},commands:{E1:{on:['--flash-attn','on'],off:['--flash-attn','off']}},valueNotes:[{value:'on',note:'needs a quantised V cache'}]});
  assert.equal(d.noteOf('on'),'needs a quantised V cache');assert.equal(d.noteOf('off'),'');
  d.setNote('off','a quantised V cache fails to start');assert.deepEqual(d.payload().valueNotes,[{value:'on',note:'needs a quantised V cache'},{value:'off',note:'a quantised V cache fails to start'}]);
  d.setNote('on','');assert.deepEqual(d.payload().valueNotes,[{value:'off',note:'a quantised V cache fails to start'}],'a switch row with no words is not sent');
}
{
  // what the controller would refuse with English words, the page does not let through (M4 of the review of step 2)
  assert.equal(AliasDraft.line('a\tb\nc\u0007d',80),'a b c d','a control character is a space: the controller refuses it');
  assert.equal(AliasDraft.line('x'.repeat(500),400).length,400,'a note is cut at the 400 characters the controller takes');
  assert.equal(AliasDraft.line('  kept  ',80),'  kept  ','spaces are the person\'s while typing: the controller trims them');
  const d=AliasDraft.of({id:'u-ctx',name:'Window',comment:'c',group:'g',template:{type:'number',integer:true},commands:{E1:{words:['--ctx-size','{v}']}}});
  for(let i=0;i<64;i++)d.addHint();
  assert.equal(d.hintsFull,true,'64 rows is the end: no «+» after it');
  d.notes.forEach((row,i)=>{row.value=String(1000+i);});assert.equal(d.noteProblem,null,'64 rows is allowed');
  d.addHint();d.setHint(64,'value','5000');assert.equal(d.noteProblem?.key,'paramsNotesTooMany','65 rows say so in words, not 400');
}
console.log('alias notes: the draft OK');

// ═══ 2. the editor of /params
const {AliasCatalog}=await import('../static/js/alias-catalog.js');
const {AliasEditor}=await import('../static/js/alias-editor.js');
const engineIds=[
 {number:'E2',name:'',engine:'llama-server',version:{kind:'package'},resolvedVersion:'v1.1.0',place:1,assemblies:1,commands:3,missingMachines:[],reservedFlags:[]},
 {number:'E3',name:'',engine:'llama-server',version:{kind:'package'},resolvedVersion:'v1.0.0',place:2,assemblies:0,commands:3,missingMachines:[],reservedFlags:[]}];
const groups=[{id:'g',label:'Group'}];
const aliasRows=()=>[{...listRow(),role:'gpu-split-mode'},
  {id:'u-ctx',name:'Window',comment:'tokens',group:'g',place:2,role:null,template:{type:'number',integer:true,min:512,max:131072},commands:{E2:{words:['--ctx-size','{v}']}},valueNotes:[{value:'8192',note:'enough for chat'},{value:'65536',note:'slower'}]},
  {id:'u-fa',name:'Flash',comment:'fa',group:'g',place:3,role:null,template:{type:'boolean'},commands:{E2:{on:['--flash-attn','on'],off:['--flash-attn','off']}},valueNotes:[{value:'on',note:'needs a quantised V cache'}]},
  {id:'u-bare',name:'Bare',comment:'b',group:'g',place:4,role:null,template:{type:'text'},commands:{E2:{words:['--p','{v}']}}}];
const roles=[{id:'gpu-split-mode',holder:'u-split',template:{type:'list',requiredChoices:['layer']}}];
const catalog=new AliasCatalog({ok:true,groups,aliases:aliasRows(),roles,engineIds,unread:0});
const editor=(id,admin=true)=>{const e=new AliasEditor({catalog,engines:[{id:'llama-server',registered:true,name:'llama.cpp'}],admin});e.open(AliasDraft.of(catalog.alias(id)));return e;};
const count=(html,needle)=>(html.match(needle)||[]).length;
{
  const e=editor('u-split'), html=e.html();
  assert.ok(!html.includes('data-alias-command="choices"')&&!html.includes(say('paramsChoices')),'negative: the comma field is gone — rows take its place');
  assert.ok(html.includes('data-t="alias-values-list"'),'a list has its rows in the tab of the engine ID');
  assert.equal(count(html,/data-alias-notes-field="choice"/g),3,'E2 has three variants: three rows');
  assert.equal(count(html,/data-alias-notes-field="choice-note"/g),3);
  assert.ok(html.includes('value="by layers"')&&html.includes('value="by rows"'),'each row says the note of its value');
  assert.ok(!html.includes('a variant nobody names now'),'negative: a note of a variant no engine ID names is not shown (it stays in the draft)');
  assert.ok(html.includes('data-t="alias-note-shared"')&&html.includes(say('paramsNotesShared')),'the comment column says «shared»: one note for every engine ID');
  assert.ok(html.includes('data-alias-notes-act="choice-add"'),'«+ add a row»');
  assert.equal(count(html,/data-alias-notes-act="choice-remove"/g),2,'the variant the role needs has no remove button');
  assert.ok(html.includes('data-t="alias-note-lock"')&&html.includes(say('paramsNotesLocked',{role:say('aliasRoles.gpu-split-mode.name')})),'and a lock in its place, with the reason');
  assert.ok(/data-alias-notes-field="choice"[^>]*value="layer"[^>]*readonly|data-alias-notes-field="choice"[^>]*readonly[^>]*value="layer"/.test(html),'the word of the locked row cannot be changed');
  e.tab='E3';assert.ok(e.html().includes('value="tensor"')&&e.html().includes('value="by layers"'),'the tab of E3 shows the same note for «layer»');
  const v=editor('u-split',false).html();
  assert.ok(!v.includes('data-alias-notes-act')&&/data-alias-notes-field="choice"[^>]* disabled/.test(v),'negative: a viewer has no «+», no remove, and the rows are off');
  const draft=e.draft;draft.addChoice('E2');e.tab='E2';
  assert.ok(/data-alias-notes-field="choice-note"[^>]* disabled/.test(e.html()),'the note of a blank row waits for its word');
  e.draft.renameChoice('E2',3,'layer');assert.ok(e.problemHtml().includes(say('paramsNotesTwice',{value:'layer'})),'a word twice is said under the rows');
  assert.ok(/data-alias-save=""[^>]*disabled/.test(e.footHtml()),'and «Save» waits');
}
{
  const e=editor('u-ctx'), html=e.html();
  assert.ok(html.includes('data-t="alias-values-hints"')&&html.includes(say('paramsHintsHead')),'a number: the block «Hints for the assembly form»');
  assert.equal(count(html,/data-alias-notes-field="hint"/g),2);assert.ok(html.includes('value="8192"')&&html.includes('value="enough for chat"'));
  assert.ok(html.indexOf('data-t="alias-values-hints"')<html.indexOf('data-t="alias-commands"'),'the block stands above the tabs of the engine IDs (the notes are the alias\'s, not the tab\'s)');
  assert.ok(html.includes('data-alias-notes-act="hint-add"')&&count(html,/data-alias-notes-act="hint-remove"/g)===2);
  assert.ok(!html.includes('data-t="alias-note-shared"'),'negative: the block of the alias needs no «shared» mark');
  for(const type of ['file','text']){const d=AliasDraft.of({...catalog.alias('u-bare')});d.setType(type);const f=new AliasEditor({catalog,engines:[],admin:true});f.open(d);assert.ok(f.html().includes('data-t="alias-values-hints"'),`${type}: the same block`);}
  const bare=editor('u-bare').html();assert.ok(bare.includes('data-t="alias-values-hints"')&&count(bare,/data-alias-notes-field="hint"/g)===0,'an alias with none: the block and its «+»');
}
{
  const e=editor('u-fa'), html=e.html();
  assert.ok(html.includes('data-t="alias-values-switch"'),'a switch: two constant rows');
  assert.equal(count(html,/data-alias-notes-field="switch"/g),2);assert.ok(html.includes('data-alias-notes-at="on"')&&html.includes('data-alias-notes-at="off"'));
  assert.ok(html.includes(say('bvOn'))&&html.includes(say('bvOff')),'the rows are «on» and «off», said in words');
  assert.ok(!html.includes('data-alias-notes-act'),'negative: no «+» and no remove: there are no other values');
  assert.ok(html.includes('value="needs a quantised V cache"'));
}
// typing into the rows writes the draft; a rename moves the note under its row; a press adds and removes
{
  const e=editor('u-split'), d=e.draft;
  const noteInput={value:'',disabled:false};
  const row={querySelector:(s)=>s.includes('choice-note')?noteInput:null};
  const el=(field,at,value)=>({dataset:{aliasNotesField:field,aliasNotesAt:at},value,closest:()=>row});
  e.notesInput(el('choice-note','1','by layers, fast'));assert.equal(d.noteOf('layer'),'by layers, fast');
  e.notesInput(el('choice','2','rows'));assert.equal(d.typed.E2.choices[2],'rows');assert.equal(noteInput.value,'by rows','the note of the old word goes with the row: the box under it says it');
  e.notesInput(el('choice','0','zero'));assert.equal(noteInput.value,'','a variant with no note: an empty box, enabled');assert.equal(noteInput.disabled,false);
  e.notesInput(el('choice','0',''));assert.equal(noteInput.disabled,true,'a blank word: the box waits');
  e.notesPress({dataset:{aliasNotesAct:'choice-add'}});assert.equal(d.typed.E2.choices.length,4);
  e.notesPress({dataset:{aliasNotesAct:'choice-remove',aliasNotesAt:'3'}});assert.equal(d.typed.E2.choices.length,3);
  const h=editor('u-ctx');
  h.notesPress({dataset:{aliasNotesAct:'hint-add'}});assert.equal(h.draft.notes.length,3);
  h.notesInput(el('hint','2','1024'));h.notesInput(el('hint-note','2','tiny'));assert.deepEqual(h.draft.notes[2],{value:'1024',note:'tiny'});
  h.notesPress({dataset:{aliasNotesAct:'hint-remove',aliasNotesAt:'0'}});assert.deepEqual(h.draft.notes.map((r)=>r.value),['65536','1024']);
  const s=editor('u-fa');s.notesInput(el('switch','off','fails to start'));assert.equal(s.draft.noteOf('off'),'fails to start');
}
{
  // the boxes hold the limits of the controller, and a paste of a control character is a space
  const e=editor('u-split'), html=e.html(), h=editor('u-ctx').html();
  assert.ok(/data-alias-notes-field="choice-note"[^>]*maxlength="400"/.test(html)&&/data-alias-notes-field="choice"[^>]*maxlength="80"/.test(html),'a list row: 80 for the word, 400 for the note');
  assert.ok(/data-alias-notes-field="hint-note"[^>]*maxlength="400"/.test(h),'a hint: 400 for the note');
  const el={dataset:{aliasNotesField:'switch',aliasNotesAt:'on'},value:'a\tb',closest:()=>null};
  const s=editor('u-fa');s.notesInput(el);assert.equal(el.value,'a b','what was pasted comes back clean into the box');assert.equal(s.draft.noteOf('on'),'a b');
  const full=editor('u-ctx');for(let i=0;i<62;i++)full.draft.addHint();
  assert.ok(/data-alias-notes-act="hint-add"[^>]*disabled/.test(full.html()),'64 rows: «+» is off');
  assert.ok(!/data-alias-notes-act="hint-add"[^>]*disabled/.test(h),'negative: with room it is on');
  const many=editor('u-ctx');many.draft.notes=Array.from({length:65},(_,i)=>({value:String(1000+i),note:''}));
  assert.ok(many.problemHtml().includes(say('paramsNotesTooMany')),'65 rows are said in words under the rows');
}
console.log('alias notes: the editor OK');

// ═══ 3. the build form's list and hints: ValueCombo
const {ValueCombo}=await import('../static/js/value-combo.js');
const opts=[{value:'8192',note:'enough for chat'},{value:'65536',note:'slower'},{value:'32768',note:'a long document; KV takes more memory'}];
const spec={id:'u-ctx',kind:'free',word:'8192',options:opts,label:'Window',own:say('bvComboOwn')};
{
  const html=ValueCombo.html(spec);
  assert.ok(html.includes('role="combobox"')&&html.includes('aria-expanded="false"')&&html.includes('aria-controls="vc-list-u-ctx"')&&html.includes('aria-haspopup="listbox"'),'the field is a combobox that says what it opens');
  assert.ok(html.includes('role="listbox"')&&html.includes('id="vc-list-u-ctx"')&&count(html,/role="option"/g)===3,'the list is a listbox of options');
  assert.ok(/role="option"[^>]*aria-selected="true"[^>]*data-vc-value="8192"/.test(html)&&count(html,/aria-selected="true"/g)===1,'the value now is the selected option');
  assert.ok(/data-vc-value="8192"><span class="vc-val">8192<\/span><span class="vc-hint">enough for chat<\/span>/.test(html),'each option of the list stands with its note');
  assert.equal(count(html,/enough for chat/g),1,'negative: no line under the field says it again: the row is one line (#752)');
  assert.ok(html.includes(say('bvComboOwn')),'a free value is offered: «or type your own»');
  assert.ok(!html.includes('readonly'),'negative: a number, file or text is typed into the field');
  const closed=/class="vc-pop"[^>]*hidden/.test(html);assert.ok(closed,'the list is closed at first');
  const list=ValueCombo.html({id:'u-split',kind:'list',word:'layer',options:[{value:'',note:'',unset:true},{value:'none',note:''},{value:'layer',note:'by layers'}],label:'Split'});
  assert.ok(list.includes('readonly')&&!list.includes(say('bvComboOwn')),'a list is chosen, not typed: no «type your own»');
  assert.ok(list.includes(say('bvUnset')),'a list has its «not set»');
}
// keys, with a small fake of the parts the combo touches
const fake=(selected)=>{
  const made=[];const mk=(id)=>({id,dataset:{},attrs:{},cls:new Set(),hidden:true,setAttribute(k,v){this.attrs[k]=String(v);},removeAttribute(k){delete this.attrs[k];},
    classList:{toggle:(c,on)=>{on?made[0]&&0:0;}},scrollIntoView(){}});
  const options=opts.map((o,i)=>{const e=mk(`vc-opt-u-ctx-${i}`);e.dataset.vcValue=o.value;e.dataset.vcIndex=String(i);e.cls=new Set();e.classList={toggle:(c,on)=>{on?e.cls.add(c):e.cls.delete(c);},contains:(c)=>e.cls.has(c)};return e;});
  const input=mk('bv-u-ctx');input.value=selected;input.events=[];input.dispatchEvent=(ev)=>{input.events.push(ev.type);return true;};
  input.matches=(sel)=>sel==='.vc-input';
  const pop=mk('pop');const root={dataset:{valueCombo:'u-ctx',vcKind:'free'},cls:new Set(),
    classList:{toggle:(c,on)=>{on?root.cls.add(c):root.cls.delete(c);}},
    querySelector:(sel)=>sel==='.vc-input'?input:sel==='.vc-pop'?pop:null,querySelectorAll:(sel)=>sel==='[role="option"]'?options:[]};
  input.closest=(sel)=>sel==='[data-value-combo]'?root:null;root.closest=(sel)=>sel==='[data-value-combo]'?root:null;
  const doc={querySelector:(sel)=>sel==='[data-value-combo="u-ctx"]'?root:null,querySelectorAll:(sel)=>sel==='[data-value-combo]'?[root]:[]};
  const key=(k,extra={})=>{const ev={key:k,target:input,prevented:false,stopped:false,preventDefault(){this.prevented=true;},stopPropagation(){this.stopped=true;},stopImmediatePropagation(){this.stopped=true;},...extra};const handled=ValueCombo.onKey(ev,doc);return {ev,handled};};
  return {root,input,pop,options,doc,key};
};
{
  ValueCombo.state={id:'',active:-1};
  const f=fake('65536');
  let r=f.key('ArrowDown');assert.ok(r.handled&&r.ev.prevented,'ArrowDown opens the list');
  assert.equal(f.pop.hidden,false);assert.equal(f.input.attrs['aria-expanded'],'true');assert.equal(ValueCombo.state.active,1,'on the value now');
  assert.equal(f.input.attrs['aria-activedescendant'],'vc-opt-u-ctx-1','a screen reader is told which option is active');
  assert.ok(f.options[1].cls.has('is-active')&&!f.options[0].cls.has('is-active'),'the active option is marked, for the eye (a visible focus)');
  f.key('ArrowDown');assert.equal(ValueCombo.state.active,2);f.key('ArrowDown');assert.equal(ValueCombo.state.active,2,'at the last one it stops');
  f.key('ArrowUp');assert.equal(ValueCombo.state.active,1);f.key('Home');assert.equal(ValueCombo.state.active,0);f.key('End');assert.equal(ValueCombo.state.active,2);
  r=f.key('Enter');assert.ok(r.handled&&r.ev.prevented);assert.equal(f.input.value,'32768','Enter takes the active option');
  assert.deepEqual(f.input.events,['input'],'and the field says «input», the way a typed value does');
  assert.equal(f.pop.hidden,true);assert.equal(ValueCombo.state.id,'','and the list is closed');
  // Escape closes the list and stays in it; with no list open it is not the combo's
  f.key('ArrowDown');r=f.key('Escape');assert.ok(r.handled&&r.ev.prevented&&r.ev.stopped,'Escape closes the list and goes no further: the window stays');
  assert.equal(f.pop.hidden,true);assert.equal(f.input.value,'32768','and takes nothing');
  r=f.key('Escape');assert.ok(!r.handled&&!r.ev.stopped,'negative: with the list shut, Escape is the window\'s');
  // Tab leaves: it closes the list and moves on
  f.key('ArrowDown');r=f.key('Tab');assert.ok(!r.ev.prevented,'negative: Tab is not held back');assert.equal(f.pop.hidden,true);assert.equal(ValueCombo.state.id,'');
  // Enter with nothing active only closes: what was typed stays
  f.key('ArrowDown');ValueCombo.state.active=-1;f.input.value='4096';r=f.key('Enter');assert.equal(f.input.value,'4096','a typed value stays');assert.equal(f.input.events.length,1,'negative: no second «input» for a value nobody chose');
  // negative: another key is the field's own
  r=f.key('a');assert.ok(!r.handled);
  // a click: on an option chooses it, outside closes
  f.key('ArrowDown');ValueCombo.pick(f.doc,f.options[0]);assert.equal(f.input.value,'8192');assert.equal(ValueCombo.state.id,'');
  f.key('ArrowDown');ValueCombo.onClick({target:{closest:()=>null}},f.doc);assert.equal(f.pop.hidden,true,'a click outside closes it');
  f.key('ArrowDown');ValueCombo.onClick({target:{closest:(s)=>s==='[data-value-combo]'?f.root:null}},f.doc);assert.equal(f.pop.hidden,false,'negative: a click inside does not close it');
  // an open list survives the drawing again: the state is the class's, the html reads it
  ValueCombo.state={id:'u-ctx',active:1};const again=ValueCombo.html(spec);
  assert.ok(again.includes('aria-expanded="true"')&&!/class="vc-pop"[^>]*hidden/.test(again)&&/id="vc-opt-u-ctx-1"[^>]*class="[^"]*is-active|class="[^"]*is-active[^"]*"[^>]*id="vc-opt-u-ctx-1"/.test(again),'drawn open and with the active option, after a repaint');
  ValueCombo.state={id:'',active:-1};
}
console.log('alias notes: the combo OK');
// ═══ 5. the table of a launch (#752): a row is one line, so the note of a value stands in the tip of its box or of its button — the description a
// screen reader says of it, and what the mouse shows
{
  const {SettingField}=await import('../static/js/settings-field.js'),{SettingRow}=await import('../static/js/settings-model.js');
  const hooks={control:(id)=>`id="bv-${id}"`,word:(id,word)=>`data-w="${word}"`};
  const field=(alias,command,value,meaning=null)=>new SettingField(new SettingRow({alias,command,value,editable:true}),{meaning,hooks}).html();
  const tipOf=(html,part)=>new RegExp(`${part}[^>]*title="([^"]*)"`).exec(html)?.[1]??null;
  const flash={id:'u-fa',name:'Flash',comment:'',template:{type:'boolean'},valueNotes:[{value:'on',note:'needs a quantised V cache'}]};
  const sw=field(flash,{on:['--flash-attn','on'],off:['--flash-attn','off']},true);
  assert.equal(tipOf(sw,'data-w="1"'),'needs a quantised V cache','a switch: the note of a word is the tip of its button');
  assert.equal(tipOf(sw,'data-w="0"'),null,'negative: a word with no note has no tip');
  assert.equal(tipOf(field({...flash,valueNotes:[]},{on:[],off:[]},true),'data-w="1"'),null,'negative: an alias with no notes shows none');
  const ctx={id:'u-ctx',name:'Window',comment:'',template:{type:'number',integer:true,min:512,max:131072},valueNotes:opts},words={words:['--ctx-size','{v}']};
  assert.equal(tipOf(field(ctx,words,'8192'),'id="bv-u-ctx"'),'8192 — enough for chat','a number: the note of the value it has, with the value');
  assert.ok(!tipOf(field(ctx,words,'1234'),'id="bv-u-ctx"').includes('—'),'negative: a value with no hint has no note: the tip says the bounds');
  const kv={id:'u-kv',name:'Cache',comment:'',template:{type:'list'},valueNotes:[{value:'f16',note:'full precision'}]},variants={words:['-ctk','{v}'],choices:['f16','q8_0']};
  assert.equal(tipOf(field(kv,variants,'f16'),'id="bv-u-kv"'),'f16 — full precision','a list: the note of the variant chosen');
  assert.equal(tipOf(field(kv,variants,'q8_0','cache'),'data-w="f16"'),'full precision','a list as buttons: each variant has its own note, chosen or not');
}
console.log('alias notes: the build window OK');

// ═══ 4. the words: every key the pages say is in all six languages, and the page's own refusals say their value
{
  const keys=['paramsValuesHead','paramsHintsHead','paramsSwitchHead','paramsNotesValue','paramsNotesNote','paramsNotesShared','paramsNotesSharedTip','paramsNotesAdd','paramsNotesRemove','paramsNotesLocked','paramsNotesHelpList','paramsNotesHelpSwitch','paramsNotesHelpHints','paramsNotesTwice','paramsNotesNoValue','paramsNotesTooMany','bvComboOwn','bvComboOpen'];
  for(const lang of ['en','ru','zh','es','de','ar']){
    const words=(await import(`../static/js/i18n/${lang}.js`)).default;
    for(const key of keys) assert.ok(typeof words[key]==='string'&&words[key].trim()!=='',`${lang}: ${key}`);
    assert.ok(words.paramsNotesTwice.includes('{value}')&&words.paramsNotesLocked.includes('{role}')&&words.bvComboOpen.includes('{name}'),`${lang}: the words keep their holes`);
    assert.equal('paramsChoices' in words,false,`${lang}: negative: the comma field's label went with the field`);
  }
}
console.log('alias notes: the words OK');
'''
        probe = ROOT / "scripts/.probe_alias_notes.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"}, capture_output=True, text=True, timeout=60)
            print(result.stdout + result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(AliasNotesPins().run())
