#!/usr/bin/env python3
"""The comment feed of a subject (issue #226) as a page reads, writes and draws it — an engine's card on /engines, part 2 of issue #227 —, by
value on the real modules: comment-feed.js (FeedComment: one comment read strictly; CommentFeed: the reading, the four writes, the rights and
the limits as the controller says them), comment-feed-view.js (CommentMoment: a moment in the page's language; CommentFeedView: the feed's tab,
the form, the acts, the pinned apart) and engine-comments.js (EngineComments: the engines' feeds on /engines). The page that puts them on the
card is test_js_engines_page.py.

Each rule has its negative: an unread feed has no figure (no «0»), a comment or an answer the page cannot read whole is refused in words and
nothing of it is drawn, a reading that fails draws nothing of the last answer as now, an older answer landing after a newer one says nothing, a
button the controller would refuse is not drawn (a viewer reads the feed with none), a deletion not confirmed sends nothing, a refused write
keeps what was typed, says the controller's words and reads the feed again.

Run: python3 scripts/test_js_comment_feed.py
"""
import os
import subprocess
from pathlib import Path
from _node import find_node, probe_args

ROOT = Path(__file__).resolve().parent.parent


class CommentFeedPins:
    def run(self):
        source = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
const {translate}=await import('../static/js/i18n-data.js');
const en=(await import('../static/js/i18n/en.js')).default;
let confirmed=true;const confirms=[];
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>translate('en',key,vars),
 'dialogs.appConfirm':async(message,opts)=>{confirms.push([message,opts]);return confirmed;}
};
const {FeedComment,CommentFeed}=await import('../static/js/comment-feed.js');
const {CommentFeedView,CommentMoment}=await import('../static/js/comment-feed-view.js');
const {EngineComments}=await import('../static/js/engine-comments.js');
const esc=(s)=>s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
// The harness unrefs timers so a poll cannot hold a snapshot alive; a flush must hold it, so its handle is re-ref'd.
const flush=()=>new Promise((r)=>{const t=setTimeout(r,5);t.ref?.();});
const at=(y,m,d,h=12)=>Date.UTC(y,m-1,d,h)/1000;

// The wire: every request is written down; an answer is a value, an Error (a refusal), or a function of the request.
const wire=[];const answers={};
const call=async(path,opts={})=>{
 wire.push([path,opts.method||'GET',opts.body??null]);
 const said=answers[path.split('?')[0]];
 const answer=typeof said==='function'?await said(opts,path):said;
 if(answer instanceof Error)throw answer;
 return answer;
};
const C=(o={})=>({id:'cmt-0000000a',author:'owner',createdAt:at(2026,11,21),text:'Fast on the 5090',pinned:false,mayChange:true,...o});
const A=(o={})=>({ok:true,kind:'engine',subject:'llama-server',known:true,mayAdd:true,limits:{text:4000,label:80,comments:100},comments:[],...o});
const subjectOf=(path)=>new URL(`http://page${path}`).searchParams.get('subject');
const refusal=(words,status)=>Object.assign(new Error(words),{status});

// ── FeedComment: one comment read strictly.
{
  const read=FeedComment.read(C({editedAt:at(2026,11,22),version:'b8000',machine:'h1'}));
  assert.deepEqual({...read},{id:'cmt-0000000a',author:'owner',createdAt:at(2026,11,21),editedAt:at(2026,11,22),text:'Fast on the 5090',version:'b8000',
    machine:'h1',pinned:false,mayChange:true});
  assert.equal(FeedComment.read(C()).editedAt,null,'a comment never edited says no edit — not a moment «0»');
  assert.deepEqual([FeedComment.read(C()).version,FeedComment.read(C()).machine],['',''],'a label not said is none');
  for(const [bad,why] of [[null,/no map/],[[C()],/no map/],[C({id:'c-1'}),/has no id/],[C({id:'cmt-0000000A'}),/has no id/],[C({author:''}),/no author/],
    [C({createdAt:'1795262400'}),/moment it was written/],[C({editedAt:'yesterday'}),/moment of its edit/],[C({text:''}),/no words/],
    [C({version:''}),/version as one line/],[C({machine:7}),/machine as one line/],[C({pinned:'yes'}),/pin of true or false/],
    [C({mayChange:undefined}),/may change it/]]) {
    assert.throws(()=>FeedComment.read(bad),why,`negative: ${JSON.stringify(bad)?.slice(0,60)} is refused, not drawn half`);
  }
}

// ── CommentFeed: the reading.
{
  assert.throws(()=>new CommentFeed({kind:'engine',call}),/kind and its subject/,'negative: a feed on nothing is refused');
  assert.throws(()=>new CommentFeed({kind:'engine',subject:'x'}),/request/,'negative: and one with no way to ask');
  const odd=new CommentFeed({kind:'engine',subject:'my engine&co',call});
  assert.equal(odd.path(),'/api/comments?kind=engine&subject=my%20engine%26co','the subject stays one value');
  assert.equal(odd.key,'engine:my engine&co');
  assert.deepEqual([odd.state,odd.count,odd.pinned().length,odd.why()],['asking',null,0,''],'an unread feed: no figure, no pins, no reason');

  answers['/api/comments']=A({comments:[C(),C({id:'cmt-0000000b',pinned:true,createdAt:at(2026,11,20)})]});
  const feed=new CommentFeed({kind:'engine',subject:'llama-server',call});
  wire.length=0;await feed.load();
  assert.deepEqual(wire,[['/api/comments?kind=engine&subject=llama-server','GET',null]]);
  assert.deepEqual([feed.state,feed.count,feed.known,feed.mayAdd,feed.limits],['read',2,true,true,{text:4000,label:80,comments:100}]);
  assert.deepEqual(feed.pinned().map((c)=>c.id),['cmt-0000000b'],'the pinned, as the feed keeps them');
  assert.equal(feed.find('cmt-0000000b').createdAt,at(2026,11,20));assert.equal(feed.find('cmt-ffffffff'),null);
  answers['/api/comments']=refusal('HTTP 504',504);await feed.load();
  assert.deepEqual([feed.state,feed.error,feed.count,feed.pinned().length],['failed','HTTP 504',null,0],
    'negative: a reading that fails draws nothing of the last answer as now, and keeps the refusal\'s words');
  for(const [bad,why] of [[{},/not a feed/],[A({ok:false}),/not a feed/],[A({subject:'vllm'}),/feed of engine:vllm/],[A({kind:'model'}),/feed of model/],
    [A({mayAdd:'yes'}),/may do/],[A({known:undefined}),/may do/],[A({limits:{text:4000,label:80}}),/limits/],[A({limits:{text:4000,label:0,comments:100}}),/limits/],
    [A({comments:null}),/no comments/],[A({comments:[C({author:''})]}),/no author/]]) {
    answers['/api/comments']=bad;const one=new CommentFeed({kind:'engine',subject:'llama-server',call});await one.load();
    assert.equal(one.state,'failed',`negative: ${JSON.stringify(bad).slice(0,70)} fails the feed`);assert.match(one.error,why);
  }
  const why=(o)=>{const one=new CommentFeed({kind:'engine',subject:'llama-server',call});one.take(A(o));return one.why();};
  assert.equal(why({}),'','a reader that may add has no reason');
  assert.equal(why({mayAdd:false}),'readonly','known, with room, and still not: the account reads only');
  assert.equal(why({mayAdd:false,known:false}),'unknown','the caravan no longer knows the subject');
  assert.equal(why({mayAdd:false,limits:{text:4000,label:80,comments:2},comments:[C(),C({id:'cmt-0000000b'})]}),'full','the feed holds the most it keeps');
}

// ── CommentFeed: the writes.
{
  answers['/api/comments']=A({comments:[C()]});
  const feed=new CommentFeed({kind:'engine',subject:'llama-server',call});await feed.load();
  answers['/api/comments/add']=(opts)=>A({comments:[C(),C({id:'cmt-0000000c',text:opts.body.text})],comment:'cmt-0000000c'});
  wire.length=0;assert.equal(await feed.add({text:'New one',version:' ',machine:'h1'}),true);
  assert.deepEqual(wire,[['/api/comments/add','POST',{kind:'engine',subject:'llama-server',text:'New one',machine:'h1'}]],'a label not said is not sent');
  assert.deepEqual([feed.count,feed.busy,feed.refusal],[2,false,null],'the answer is the feed: drawn as the controller keeps it');
  answers['/api/comments/edit']=A({comments:[C({text:'Changed'})]});
  wire.length=0;await feed.edit('cmt-0000000a',{text:'Changed',version:'',machine:''});
  assert.deepEqual(wire[0][2],{kind:'engine',subject:'llama-server',comment:'cmt-0000000a',text:'Changed',version:'',machine:''},
    'an edit says its labels whole: an empty one is taken away');
  answers['/api/comments/pin']=A({comments:[C({pinned:true})]});
  wire.length=0;await feed.pin('cmt-0000000a',1);
  assert.deepEqual(wire[0],['/api/comments/pin','POST',{kind:'engine',subject:'llama-server',comment:'cmt-0000000a',pinned:true}]);
  assert.deepEqual(feed.pinned().map((c)=>c.id),['cmt-0000000a']);
  answers['/api/comments/remove']=A({comments:[]});
  wire.length=0;await feed.remove('cmt-0000000a');
  assert.deepEqual(wire[0],['/api/comments/remove','POST',{kind:'engine',subject:'llama-server',comment:'cmt-0000000a'}]);
  assert.equal(feed.count,0,'the last one taken away: zero, a figure now that the feed is read');
  await assert.rejects(()=>feed.write('vote',{}),/no write "vote"/,'negative: a write the controller has not is refused, not guessed');
  // One write at a time.
  let release;answers['/api/comments/add']=()=>new Promise((r)=>{release=()=>r(A({comments:[C()]}));});
  wire.length=0;const first=feed.add({text:'one'});
  assert.equal(feed.busy,true,'held while it goes');
  assert.equal(await feed.add({text:'two'}),false,'negative: a second write while one goes is not sent');
  assert.equal(wire.length,1);
  release();assert.equal(await first,true);assert.equal(feed.busy,false,'let go when it is answered');
  // A refusal keeps its words and reads the feed again.
  answers['/api/comments/remove']=refusal('no comment cmt-0000000a on engine "llama-server"',404);answers['/api/comments']=A({comments:[]});
  wire.length=0;assert.equal(await feed.remove('cmt-0000000a'),false);
  assert.deepEqual(feed.refusal,{action:'remove',words:'no comment cmt-0000000a on engine "llama-server"'});
  assert.deepEqual(wire.map((w)=>w[1]),['POST','GET'],'a refused write reads the feed again: the comment taken away elsewhere is drawn gone');
  assert.deepEqual([feed.state,feed.count,feed.busy],['read',0,false]);
  await feed.refresh();assert.equal(feed.refusal,null,'a fresh look forgets an older refusal');
  // A write kept whose answer the page cannot read: kept all the same — no refusal is said —, and the feed fails in words, as a reading would.
  answers['/api/comments']=A({comments:[C()]});await feed.load();
  answers['/api/comments/pin']=A({comments:[C({author:''})]});
  assert.equal(await feed.pin('cmt-0000000a',true),true,'the controller kept it');
  assert.deepEqual([feed.refusal,feed.state,feed.busy],[null,'failed',false],'negative: not said refused — the answer that cannot be read fails the feed');
  assert.match(feed.error,/no author/);
  // A refused write whose second reading fails too says it, not the last feed.
  answers['/api/comments/add']=refusal('HTTP 502',502);answers['/api/comments']=refusal('HTTP 502',502);
  await feed.add({text:'x'});assert.deepEqual([feed.state,feed.count,feed.refusal.action],['failed',null,'add']);
  // Only the newest question lands: a reading answered after a newer write says nothing.
  answers['/api/comments']=A({comments:[C()]});await feed.load();
  let slow;answers['/api/comments']=()=>new Promise((r)=>{slow=()=>r(A({comments:[C({text:'old'})]}));});
  const reading=feed.load();
  answers['/api/comments/add']=A({comments:[C({text:'newest'})]});await feed.add({text:'newest'});
  slow();await reading;
  assert.equal(feed.comments[0].text,'newest','negative: an older answer landing later does not draw over a newer one');
  // An older reading that fails after a newer answer was taken says nothing either.
  let slowFail;answers['/api/comments']=()=>new Promise((_,reject)=>{slowFail=()=>reject(refusal('HTTP 504',504));});
  const failing=feed.load();
  answers['/api/comments/add']=A({comments:[C({text:'kept'})]});await feed.add({text:'kept'});
  slowFail();await failing;
  assert.deepEqual([feed.state,feed.comments[0].text],['read','kept'],'negative: an older reading failing later does not fail the newer feed');
  // The same for a write: its answer, landing after a newer reading was taken, says nothing — but the write was kept, and is let go.
  let late;answers['/api/comments/pin']=()=>new Promise((r)=>{late=()=>r(A({comments:[C({text:'from the write'})]}));});
  const writing=feed.pin('cmt-0000000a',true);
  answers['/api/comments']=A({comments:[C({text:'from the newer reading'})]});await feed.load();
  late();assert.equal(await writing,true,'the controller kept the write');
  assert.deepEqual([feed.comments[0].text,feed.busy],['from the newer reading',false],'negative: its older answer does not draw over the newer reading');
}

// ── CommentMoment: a moment in the page's language.
{
  const now=Date.UTC(2026,10,22);
  const moment=new CommentMoment(at(2026,11,21,14),{lang:'ru',now,timeZone:'UTC'});
  assert.equal(moment.short(),'21.11','this year: the day and the month');
  assert.equal(new CommentMoment(at(2025,3,2,9),{lang:'ru',now,timeZone:'UTC'}).short(),'02.03.2025','another year says its year');
  assert.equal(new CommentMoment(at(2026,11,21,14),{lang:'en',now,timeZone:'UTC'}).short(),'11/21','each language its own way');
  assert.ok(moment.whole().includes('2026')&&moment.whole().includes('14:00'),'whole: the year and the time');
  assert.ok(!/[٠-٩]/.test(new CommentMoment(at(2026,11,21,14),{lang:'ar',now,timeZone:'UTC'}).whole()),'Latin digits in every language');
  assert.equal(new CommentMoment(0,{lang:''}).lang,'en','a language nobody named reads as English');
  assert.equal(moment.iso(),'2026-11-21T14:00:00.000Z');
}

// ── CommentFeedView: the feed's tab.
const fleet=[{id:'h1',name:'Box A'},{id:'h2',name:'Box <B>'}];
const view=new CommentFeedView({machines:()=>fleet,lang:()=>'en',now:()=>Date.UTC(2026,10,22),timeZone:'UTC',focus:(key)=>`data-f="${key}"`});
const mk=async(o={})=>{answers['/api/comments']=A(o);const one=new CommentFeed({kind:'engine',subject:'llama-server',call});await one.load();return one;};
// One comment as drawn: from its <li> to its end.
const item=(h,id)=>{const start=h.indexOf(`<li class="comment-item`,h.indexOf(`data-t-id="${id}"`)-120);return h.slice(start,h.indexOf('</li>',start)+5);};
const target=(attrs)=>({closest:(s)=>{const name=s.match(/^\[data-([a-z-]+)\]$/)?.[1];if(!name)return null;
  const key=name.replace(/-([a-z])/g,(_,c)=>c.toUpperCase());return key in attrs?{dataset:attrs}:null;}});
const form=(kind,values,id='')=>({dataset:{commentForm:kind,...(id?{commentId:id}:{})},
  querySelector:(s)=>{const name=s.match(/name="(\w+)"/)?.[1];return name in values?{value:values[name]}:null;}});
const typed=(field,value,kind='add',id='')=>({value,dataset:{commentField:field},
  closest:(s)=>s==='[data-comment-form]'?{dataset:{commentForm:kind,...(id?{commentId:id}:{})}}:null});
{
  const unread=new CommentFeed({kind:'engine',subject:'llama-server',call});
  let h=view.html(unread);
  assert.ok(h.includes('data-comment-feed="llama-server" data-t="comment-feed" data-t-id="engine:llama-server" data-t-state="reading"')&&h.includes(esc(en.commentsReading)));
  assert.ok(!h.includes('<form'),'negative: no form over a feed not read — what the reader may do is not known yet');
  answers['/api/comments']=refusal('HTTP 502',502);await unread.load();h=view.html(unread);
  assert.ok(h.includes('data-t-state="failed"')&&h.includes('The comments could not be read: HTTP 502')&&!h.includes('<form'));
  const empty=await mk();h=view.html(empty);
  assert.ok(h.includes('data-t-state="empty"')&&h.includes('data-t="comment-none"')&&h.includes(`<p class="comment-none-words">${en.commentsNone}<`),'no comments: said so, in the place of the tab that is for them');
  assert.ok(!h.includes('<form')&&h.includes('data-t="comment-form-open"')&&h.includes(esc(en.commentsFormHint)),
    'the form of a new comment stands behind its button (issue #298), and the button says what it opens');
  assert.ok(view.clicked(target({commentOpen:'1'}),empty) instanceof Promise,'the press of the button is the feed\'s');
  assert.equal(view.next,'new:text','and the keyboard is owed to the words of the comment being written');
  view.next='';
  h=view.html(empty);
  assert.ok(h.includes('data-t="comment-form"')&&h.includes('maxlength="4000"')&&h.includes('maxlength="80"'),'the form, by the limits the controller said');
  assert.ok(h.includes('data-comment-close="1"'),'and a quiet way to fold it away again');
  assert.ok(h.includes(`<option value="" selected>${en.commentsMachineNone}</option><option value="h1">Box A</option><option value="h2">Box &lt;B&gt;</option>`),
    'the machines a comment may be about: none first, then the fleet by name');
  assert.ok(/<button type="submit" class="ui-btn ui-btn--main"[^>]*data-t="comment-submit"[^>]*>Add comment<\/button>/.test(h),'the button that sends the form');
  assert.ok(h.includes('data-f="new:text"'),'its fields are found again after a drawing');
  assert.ok(h.includes('data-t="comment-refusal"></p>'),'the refusal\'s line stands empty while there is none');
  assert.ok(view.clicked(target({commentClose:'1'}),empty) instanceof Promise&&view.next==='new:open','the quiet press folds it away, and the keyboard goes back to the button');
  view.next='';
  assert.ok(!view.html(empty).includes('data-comment-form="add"'),'and the tab is the feed again');
  // A viewer, a full feed, a subject gone.
  const viewer=await mk({mayAdd:false,comments:[C({mayChange:false})]});h=view.html(viewer);
  assert.ok(h.includes('Fast on the 5090'),'a viewer reads the feed');
  for(const control of ['<form','data-t="comment-closed"','data-comment-edit','data-comment-pin','data-comment-remove']) assert.ok(!h.includes(control),`negative: a viewer has no ${control}`);
  const full=await mk({mayAdd:false,limits:{text:4000,label:80,comments:1},comments:[C()]});h=view.html(full);
  assert.ok(h.includes('data-t="comment-closed" data-t-state="full"')&&h.includes('The feed holds 1 comment, the most it keeps')&&!h.includes('<form'));
  const gone=await mk({mayAdd:false,known:false,comments:[C()]});h=view.html(gone);
  assert.ok(h.includes('data-t="comment-closed" data-t-state="unknown"')&&h.includes(esc(en.commentsSubjectGone)));
  // The comments: the pinned first, then the newest; the head, the labels, the acts.
  const many=await mk({comments:[C({id:'cmt-00000001',createdAt:at(2026,11,10),text:'old'}),
    C({id:'cmt-00000002',createdAt:at(2026,11,12),text:'pinned old',pinned:true,version:'b8000',machine:'h1'}),
    C({id:'cmt-00000003',createdAt:at(2026,11,20),text:'new <b>x</b>',author:'eve<script>',editedAt:at(2026,11,21),mayChange:false,machine:'gone-host'}),
    C({id:'cmt-00000004',createdAt:at(2026,11,20),text:'same second, later'})]});
  h=view.html(many);
  assert.ok(h.indexOf('data-t="comment-item"')<h.indexOf('data-t="comment-form-open"')&&!h.includes('comment-none'),
    'the comments of a feed that has them come first, the way to write after them (issue #298, variant А «Лента первой, форма по кнопке»)');
  assert.deepEqual([...h.matchAll(/data-t="comment-item" data-t-id="(cmt-\w+)"/g)].map((m)=>m[1]),['cmt-00000002','cmt-00000004','cmt-00000003','cmt-00000001'],
    'the pinned first, then the newest first — of two in one second, the later written');
  assert.ok(h.includes('data-t-state="some"'));
  assert.ok(item(h,'cmt-00000002').includes('data-t-state="pinned"')&&item(h,'cmt-00000002').includes(`comment-tag--pin">${en.commentsPinnedLabel}<`));
  assert.ok(item(h,'cmt-00000002').includes('data-t="comment-label" data-t-id="version">about version b8000<')&&item(h,'cmt-00000002').includes('data-t-id="machine">about machine Box A<'),
    'its labels, the machine by its name');
  assert.ok(item(h,'cmt-00000003').includes('about machine gone-host'),'a machine the fleet no longer has: by the id the comment keeps');
  assert.ok(item(h,'cmt-00000003').includes('<strong class="comment-author">eve&lt;script&gt;</strong>')&&item(h,'cmt-00000003').includes('new &lt;b&gt;x&lt;/b&gt;')&&!h.includes('<script>'),
    'the author and the words escaped');
  assert.ok(item(h,'cmt-00000003').includes('>edited 11/21</span>'),'an edit says when');
  assert.ok(!item(h,'cmt-00000001').includes('comment-edited')&&!item(h,'cmt-00000001').includes('data-t="comment-label"'),'negative: never edited, no labels — nothing said of them');
  assert.ok(item(h,'cmt-00000001').includes('<time class="comment-when" datetime="2026-11-10T12:00:00.000Z" title="')&&item(h,'cmt-00000001').includes('>11/10</time>'));
  assert.ok(!item(h,'cmt-00000003').includes('data-comment-edit')&&!item(h,'cmt-00000003').includes('data-comment-remove'),'negative: no acts where the reader may not change it');
  assert.ok(item(h,'cmt-00000001').includes('data-comment-pin="cmt-00000001" data-comment-pinned="0" data-t="comment-pin"')&&item(h,'cmt-00000001').includes(`>${en.commentsPin}</button>`));
  assert.ok(item(h,'cmt-00000002').includes('data-comment-pinned="1"')&&item(h,'cmt-00000002').includes(`>${en.commentsUnpin}</button>`),'a pinned one is unpinned');
  assert.ok(item(h,'cmt-00000001').includes('data-comment-edit="cmt-00000001" data-t="comment-edit"')&&item(h,'cmt-00000001').includes('data-comment-remove="cmt-00000001" data-t="comment-remove"'));
  await view.clicked(target({commentEdit:'cmt-00000003'}),many);
  assert.ok(!view.edits.has(many.key)&&!view.html(many).includes('comment-edit-form')&&view.next==='',
    'negative: a press on Edit of a comment the reader may not change opens nothing (a stale page, a crafted press)');
  many.busy=true;view.clicked(target({commentOpen:'1'}),many);view.next='';h=view.html(many);
  assert.ok(/data-comment-edit="cmt-00000001"[^>]* disabled>/.test(h)&&/data-t="comment-submit"[^>]* disabled>/.test(h),'held while a write goes');
  many.busy=false;
  // A refusal said, in the controller's words.
  answers['/api/comments/add']=refusal('engine "llama-server" keeps 100 comments, the most a feed holds: take one away first',409);answers['/api/comments']=A({comments:[C()]});
  await many.add({text:'x'});
  assert.ok(view.html(many).includes('data-t="comment-refusal" data-t-state="said">The comment was not added: engine &quot;llama-server&quot; keeps 100 comments'));
}

// ── CommentFeedView: what a reader does.
{
  // An edit: opened with the comment's words and labels, kept through drawings, closed by Cancel, sent by Save.
  const feed=await mk({comments:[C({version:'b8000',machine:'gone-host'})]});
  assert.equal(view.clicked(target({}),feed),null,'a press on no control of the feed is none of its');
  await view.clicked(target({commentEdit:'cmt-0000000a'}),feed);
  let h=view.html(feed);
  assert.ok(h.includes('data-t="comment-edit-form" data-t-id="cmt-0000000a"')&&h.includes('>Fast on the 5090</textarea>')&&h.includes('value="b8000"'));
  assert.ok(h.includes('<option value="gone-host" selected>gone-host</option>'),'a machine the fleet no longer has stays chosen: an edit does not take it away unasked');
  assert.ok(!item(h,'cmt-0000000a').includes('data-comment-edit='),'the comment open for an edit shows its form, not its acts');
  assert.equal(view.next,'edit:cmt-0000000a:text','the keyboard goes to its words');
  view.input(typed('text','Typed','edit','cmt-0000000a'),feed);
  assert.ok(view.html(feed).includes('>Typed</textarea>'),'what is typed stands through a drawing');
  view.input(typed('text','Not mine','edit','cmt-ffffffff'),feed);
  assert.ok(view.html(feed).includes('>Typed</textarea>'),'negative: words of another comment\'s form do not land in this edit');
  await view.clicked(target({commentCancel:'cmt-0000000a'}),feed);
  assert.ok(!view.html(feed).includes('comment-edit-form'));assert.equal(view.next,'edit:cmt-0000000a','Cancel gives the keyboard back to Edit');
  await view.clicked(target({commentEdit:'cmt-0000000a'}),feed);
  answers['/api/comments/edit']=(opts)=>A({comments:[C({text:opts.body.text,version:opts.body.version,editedAt:at(2026,11,22)})]});
  wire.length=0;
  assert.equal(await view.submitted(form('edit',{text:'Better',version:' b8001 ',machine:''},'cmt-0000000a'),feed),true);
  assert.deepEqual(wire[0],['/api/comments/edit','POST',{kind:'engine',subject:'llama-server',comment:'cmt-0000000a',text:'Better',version:'b8001',machine:''}]);
  h=view.html(feed);
  assert.ok(!h.includes('comment-edit-form')&&h.includes('<p class="comment-text">Better</p>'),'a kept edit closes its form');
  // A new comment: what is typed stands; spaces are no comment; a refusal keeps the words; a kept one empties the form.
  const fresh=await mk();
  view.input(typed('text','Draft words'),fresh);view.input(typed('machine','h2'),fresh);
  h=view.html(fresh);
  assert.ok(h.includes('>Draft words</textarea>')&&h.includes('<option value="h2" selected>'),'the draft stands in the form at every drawing');
  answers['/api/comments/add']=refusal('a comment needs words: its text is empty',400);answers['/api/comments']=A();
  assert.equal(await view.submitted(form('add',{text:'   ',version:'',machine:''}),fresh),false);
  assert.ok(view.html(fresh).includes('The comment was not added: a comment needs words: its text is empty'),
    'words only of spaces: the controller\'s rule refuses them, in its words — no second copy of it here');
  view.input(typed('text','Draft words'),fresh);
  assert.equal(view.submitted({dataset:{}},fresh),null,'a form that is no comment\'s is none of the view\'s');
  answers['/api/comments/add']=refusal('HTTP 502',502);answers['/api/comments']=A();
  assert.equal(await view.submitted(form('add',{text:'Draft words',version:'',machine:'h2'}),fresh),false);
  h=view.html(fresh);
  assert.ok(h.includes('>Draft words</textarea>')&&h.includes('The comment was not added: HTTP 502'),'a refused comment keeps its words beside the refusal');
  answers['/api/comments/add']=(opts)=>A({comments:[C({text:opts.body.text,machine:opts.body.machine})]});
  wire.length=0;assert.equal(await view.submitted(form('add',{text:'Draft words',version:'',machine:'h2'}),fresh),true);
  assert.deepEqual(wire[0][2],{kind:'engine',subject:'llama-server',text:'Draft words',machine:'h2'});
  h=view.html(fresh);
  assert.ok(!h.includes('>Draft words</textarea>')&&!h.includes('data-comment-form="add"')&&h.includes('data-t="comment-form-open"'),
    'a kept comment lets go of what was typed and folds the form away: the tab is the feed again, its button where the writing was');
  // A deletion asks first; not confirmed, nothing goes.
  const doomed=await mk({comments:[C()]});
  doomed.busy=true;confirms.length=0;
  assert.equal(await view.clicked(target({commentRemove:'cmt-0000000a'}),doomed),false);
  assert.equal(confirms.length,0,'negative: while a write goes, Delete asks nothing');
  doomed.busy=false;
  confirmed=false;confirms.length=0;wire.length=0;
  assert.equal(await view.clicked(target({commentRemove:'cmt-0000000a'}),doomed),false);
  assert.equal(wire.length,0,'negative: not confirmed, nothing is sent');
  assert.ok(confirms[0][0].startsWith('Delete the comment of owner from November 21, 2026')&&confirms[0][1].danger===true,'it asks, naming whose and when, in red');
  confirmed=true;answers['/api/comments/remove']=A({comments:[]});
  assert.equal(await view.clicked(target({commentRemove:'cmt-0000000a'}),doomed),true);
  assert.deepEqual(wire.at(-1),['/api/comments/remove','POST',{kind:'engine',subject:'llama-server',comment:'cmt-0000000a'}]);
  assert.equal(await view.clicked(target({commentRemove:'cmt-0000000a'}),doomed),false,'negative: a comment that is gone is not deleted twice');
  // A pin, and its taking away.
  const pinning=await mk({comments:[C()]});answers['/api/comments/pin']=(opts)=>A({comments:[C({pinned:opts.body.pinned})]});
  wire.length=0;await view.clicked(target({commentPin:'cmt-0000000a',commentPinned:'0'}),pinning);
  await view.clicked(target({commentPin:'cmt-0000000a',commentPinned:'1'}),pinning);
  assert.deepEqual(wire.map((w)=>w[2].pinned),[true,false],'Pin pins, Unpin takes the pin away');
  // An edit open on a comment the feed no longer has is closed.
  await view.clicked(target({commentEdit:'cmt-0000000a'}),pinning);
  answers['/api/comments']=A({comments:[]});await pinning.load();view.settle(pinning);
  assert.equal(view.edits.has(pinning.key),false,'nothing stays typed against a comment that is gone');
}

// ── CommentFeedView: the pinned, apart.
{
  assert.equal(view.pinnedHtml(new CommentFeed({kind:'engine',subject:'x',call})),'','negative: a feed not read draws no box');
  assert.equal(view.pinnedHtml(await mk({comments:[C()]})),'','negative: none pinned, no box that says nothing');
  const pins=await mk({comments:[C({pinned:true,version:'0.2.13',text:'0.2.13: do not update, DeepSeek runs only on it.'}),
    C({id:'cmt-0000000b',pinned:true,machine:'h1',author:'ops',createdAt:at(2026,11,22)}),C({id:'cmt-0000000c',text:'not pinned'})]});
  const h=view.pinnedHtml(pins);
  assert.deepEqual([...h.matchAll(/data-t="comment-pinned" data-t-id="(cmt-\w+)"/g)].map((m)=>m[1]),['cmt-0000000a','cmt-0000000b'],'the pinned alone, oldest first');
  assert.ok(h.includes('data-t="comment-pinned-list"')&&h.includes(`<span class="comment-pinned-label">${en.commentsPinnedLabel}</span>`));
  assert.ok(h.includes('— owner · 11/21 · about version 0.2.13</span>')&&h.includes('— ops · 11/22 · about machine Box A</span>'),'as the variant draws it: author, day, label');
  assert.ok(h.includes('title="0.2.13: do not update, DeepSeek runs only on it."'),'the whole words in the hover, a long one being cut to its first lines');
}

// ── EngineComments: the engines' feeds on /engines.
{
  answers['/api/comments']=(opts,path)=>A({subject:subjectOf(path),comments:subjectOf(path)==='ollama'?[C()]:[]});
  const moved=[];
  const comments=new EngineComments({call,moved:(id)=>moved.push(id),view});
  assert.equal(comments.count('vllm'),null,'an engine never shown has no figure');
  wire.length=0;comments.show('vllm');comments.show('vllm');comments.show('');await flush();
  assert.deepEqual(wire.map((w)=>w[0]),['/api/comments?kind=engine&subject=vllm'],'read once while the card stays on it; nothing for no engine');
  assert.deepEqual(moved,['vllm'],'and the page hears it landed');
  assert.equal(comments.count('vllm'),0);
  comments.show('ollama');await flush();comments.show('vllm');await flush();
  assert.deepEqual(wire.map((w)=>subjectOf(w[0])),['vllm','ollama','vllm'],'coming back to an engine reads it again');
  assert.equal(comments.count('ollama'),1);
  assert.ok(comments.feedHtml('ollama').includes('data-comment-feed="ollama"')&&comments.pinnedHtml('ollama')==='');
  // A press finds its feed by the box it stands in.
  const pressed=(subject,attrs)=>({closest:(s)=>s==='[data-comment-feed]'?{dataset:{commentFeed:subject}}:target(attrs).closest(s)});
  moved.length=0;
  assert.equal(comments.clicked({closest:()=>null}),false,'negative: a press in no feed is none of the comments\'');
  assert.equal(comments.clicked(pressed('ollama',{})),false,'negative: nor one on no control of a feed');
  assert.equal(comments.clicked(pressed('ollama',{commentEdit:'cmt-0000000a'})),true);
  assert.deepEqual(moved,['ollama'],'an edit opened is drawn at once');
  assert.equal(comments.takeNext(),'comment:edit:cmt-0000000a:text','and the keyboard is owed to its words, under the page\'s key');
  assert.equal(comments.takeNext(),'','once');
  await flush();assert.deepEqual(moved,['ollama','ollama'],'and drawn again when it settled');
  assert.equal(comments.input({closest:()=>null}),false);
  assert.equal(comments.input({value:'w',dataset:{commentField:'text'},closest:(s)=>s==='[data-comment-feed]'?{dataset:{commentFeed:'vllm'}}:s==='[data-comment-form]'?{dataset:{commentForm:'add'}}:null}),true);
  assert.equal(view.drafts.get('engine:vllm').text,'w','typed words are kept by the engine\'s feed');
  answers['/api/comments/add']=(opts)=>A({subject:'vllm',comments:[C({text:opts.body.text})]});
  wire.length=0;moved.length=0;
  assert.equal(comments.submitted({dataset:{commentForm:'add'},closest:(s)=>s==='[data-comment-feed]'?{dataset:{commentFeed:'vllm'}}:null,
    querySelector:(s)=>({value:{text:'w',version:'',machine:''}[s.match(/name="(\w+)"/)[1]]})}),true);
  await flush();
  assert.deepEqual(wire[0],['/api/comments/add','POST',{kind:'engine',subject:'vllm',text:'w'}]);
  assert.deepEqual(moved,['vllm','vllm'],'a sent form is drawn held, then answered');
  assert.equal(comments.count('vllm'),1);
}
console.log('comment feed: the reading, the writes, the rights, the drawing and the engines\' feeds OK');
'''
        probe = ROOT / "scripts/.probe_comment_feed.tmp.mjs"
        probe.write_text(source)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs", "TZ": "UTC"},
                                    capture_output=True, text=True, timeout=60)
            print(result.stdout or result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == '__main__':
    raise SystemExit(CommentFeedPins().run())
