#!/usr/bin/env python3
"""The of a row of the list at the left of /engines (issue #343; the figure is the controller's, issue #339), on the real modules:
EngineCommentCount (what a row says of its engine's comments), EngineList (the facts line: the figure after the licence and the NAS, a
refusal first with its whole line for a tip), Row and EngineCatalogPage.rowHtml (the tip reaches the page), the six tables, and the
page's wiring read off its source.

The rows are the answers of `GET /api/engine-catalog` as #339 describes them (its merge request, and the frozen answer in
tests/frozen/admin.jsonl): `comments` a count in every row — 0 for an engine nobody wrote on, a named fact —, and
where the feed cannot be read no `comments` and `commentsUnreadable` with the controller's words.

The choice of the issue: an engine with 0 comments is a row WITHOUT the mark (not an empty 💬, not «0»).

Each rule with its negative: a count that is no count says so and is no 0; a refusal is the controller's words, no figure and no dash; a
row with neither key (a controller older than #339) is drawn as it was; one refusal does not take the figures of the other rows; the
page's own reading of a feed (a comment written) replaces the catalog's figure and moves the row.

Run: python3 scripts/test_js_engine_comment_count.py
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
const LANGS=['en','ru','es','de','zh','ar'];
const tables={};for(const lang of LANGS)tables[lang]=(await import(`../static/js/i18n/${lang}.js`)).default;
const en=tables.en;
const {translate}=await import('../static/js/i18n-data.js');
globalThis.__stubValues={'i18n.lang':'en'};
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>translate('en',key,vars),
 'i18n.errorWords':(error)=>error?.message||String(error),
 'dialogs.appConfirm':async()=>true,
};
const {EngineCommentCount}=await import('../static/js/engine-comment-count.js');
const {EngineList}=await import('../static/js/engine-list.js');
const {EngineCatalogPage}=await import('../static/js/engine-catalog-page.js');
const {Row}=await import('../static/js/ui-parts.js');
const {EngineGroups}=await import('../static/js/engine-groups.js');
const say=(key,vars={})=>translate('en',key,vars);
const pass=[];
const pin=(cond,why)=>{assert.ok(cond,why);pass.push(why);};
const t=(key,vars)=>say(key,vars);
// What a row says before its licence: its jobs, where the vocabulary names some for the engine.
const line=(row,...parts)=>[EngineGroups.jobsSaid(row),...parts].filter(Boolean).join(' · ');

// ── The rows, as the controller answers (the words of #339's merge request).
const WORDS='the comments kept on engine "my-engine" cannot be read: the feed is no list';
const base={registered:true,arguments:true,package:'catalog',version:'v1',added:false,labelKey:'runnerLlama',icon:'🦙'};
const ROWS={
  silent:{...base,id:'llama-server',license:'MIT',comments:0},
  two:{...base,id:'ollama',license:'MIT',comments:2},
  many:{...base,id:'vllm',license:'Apache-2.0',comments:12},
  refused:{...base,id:'my-engine',commentsUnreadable:WORDS},
  old:{...base,id:'old-engine',license:'MIT'},
};

// ── What a row says of its comments.
{
  const fact=(row,live=null)=>EngineCommentCount.of(row,live).fact(t);
  pin(fact(ROWS.two)==='2'&&fact(ROWS.many)==='12','a count: the mark and the number');
  pin(EngineCommentCount.of(ROWS.silent).kind==='silent'&&fact(ROWS.silent)==='','0 comments: the row says nothing of them — no mark, no «0»');
  pin(EngineCommentCount.of(ROWS.refused).kind==='unreadable'&&fact(ROWS.refused)===`${WORDS}`,'a refusal: the controller\'s words, as it said them');
  pin(!/\b0\b/.test(fact(ROWS.refused))&&fact(ROWS.refused)!=='💬'&&!fact(ROWS.refused).includes('—'),'negative: a refusal is no 0, no bare mark and no dash');
  pin(EngineCommentCount.of(ROWS.old).kind==='unknown'&&fact(ROWS.old)===''&&fact({id:'x'})==='','a row with neither key (a controller older than #339): nothing said');
  for(const [said,why] of [[-1,'a negative'],[1.5,'a fraction'],['3','a string'],[null,'null'],[true,'a boolean'],[NaN,'NaN']]){
    const one=EngineCommentCount.of({...base,id:'x',comments:said});
    pin(one.kind==='malformed'&&one.fact(t)!==''&&one.fact(t)!=='0'&&!one.fact(t).startsWith('0'),`negative: ${why} where a count stands is said in words, not read as 0`);
  }
  pin(EngineCommentCount.of({id:'x',commentsUnreadable:''}).kind==='malformed'&&EngineCommentCount.of({id:'x',commentsUnreadable:42}).kind==='malformed',
    'negative: a refusal without words is no refusal the page can say: it is named, not drawn as a silent engine');
  pin(fact({id:'x',comments:'3'}).includes('"3"'),'what the controller sent is in the words, so the owner can see it');
  pin(fact(ROWS.silent,3)==='3'&&fact(ROWS.two,0)===''&&fact(ROWS.refused,1)==='1',
    'the feed the page read stands in place of the catalog\'s figure: a comment written moves the count, one taken away to 0 takes the mark off, a read feed answers a refusal');
  pin(fact(ROWS.two,null)==='2'&&fact(ROWS.refused,null)===`${WORDS}`,'a feed not read yet leaves the catalog\'s answer standing');
  pin(fact(ROWS.two,-1)==='2'&&fact(ROWS.two,'3')==='2','negative: a live figure that is no count is not taken');
  let refused=false;try{new EngineCommentCount('weird');}catch{refused=true;}
  pin(refused,'negative: an answer the class does not know is refused, not drawn');
}

// ── The list's facts line.
{
  const catalog={rows:()=>Object.values(ROWS),admin:()=>false,current:()=>null,rowHtml:(row,opts)=>JSON.stringify({id:row.id,...opts})+'\n',messageHtml:()=>'',addHtml:()=>''};
  let live={};
  const list=new EngineList({catalog,runners:()=>[],anywhere:()=>true,kept:(row)=>row.id==='ollama',comments:(id)=>live[id]??null});
  const drawn=()=>Object.fromEntries([...list.rowsHtml().matchAll(/\{"id":[^\n]*\}(?=\n)/g)].map((m)=>JSON.parse(m[0])).map((o)=>[o.id,o]));
  let d=drawn();
  pin(Object.keys(d).length===5,'one refusal takes no row from the list: every row is drawn');
  pin(d.ollama.facts===line(ROWS.ollama,'MIT',en.enginesFactCopy,'2'),'the figure stands after the licence and the NAS, as the mockup has them');
  pin(d.vllm.facts===line(ROWS.many,'Apache-2.0','12'),'a row without a copy: the licence and the figure');
  pin(d['llama-server'].facts===line(ROWS.silent,'MIT')&&!d['llama-server'].facts.includes('💬'),'0 comments: the licence alone, no mark');
  pin(d['old-engine'].facts===line(ROWS.old,'MIT'),'a row of an older controller is drawn as it was');
  pin(d['my-engine'].facts===`${WORDS}`&&d['my-engine'].factsTip===`${WORDS}`,'a refusal leads the line and the controller\'s words are its tip');
  pin(!d.ollama.factsTip&&!d['llama-server'].factsTip&&!d['old-engine'].factsTip,'negative: a figure needs no tip');
  pin(!d['my-engine'].value&&!d['my-engine'].note,'negative: the refusal draws no figure of machines and no state of its own');
  // A refusal beside a licence: the refusal is first, the whole line is the tip.
  const withLicense=new EngineList({catalog:{...catalog,rows:()=>[{...ROWS.refused,license:'MIT'}]},runners:()=>[],anywhere:()=>true});
  pin(withLicense.facts({...ROWS.refused,license:'MIT'})===[`${WORDS}`,line({...ROWS.refused},'MIT')].join(' · ')&&withLicense.factsTip({...ROWS.refused,license:'MIT'})===withLicense.facts({...ROWS.refused,license:'MIT'}),
    'the line a refusal cuts short is held whole in its tip, the licence in it');
  const key=list.rowsKey();
  live={ollama:5};
  pin(list.rowsKey()!==key&&drawn().ollama.facts.endsWith('5'),'the feed the page read moves the row: its key changes, so the page draws the rows again');
  const key5=list.rowsKey();live={ollama:5};
  pin(list.rowsKey()===key5,'negative: the same figure moves nothing');
  live={'llama-server':1,ollama:0};
  d=drawn();
  pin(d['llama-server'].facts===line(ROWS.silent,'MIT','1')&&d.ollama.facts===line(ROWS.ollama,'MIT',en.enginesFactCopy),'a comment written on a silent engine puts the mark on; the last one taken away takes it off');
}

// ── The tip reaches the page, the words as the controller said them are escaped.
{
  const count=new Row({title:"E",facts:"MIT · 12",comments:"12"}).html();
  pin(count.includes('MIT · <svg class="caravan-icon" data-icon="comment"')&&count.includes('</svg> 12</span>'), "only the number carries the comment icon");
  const row=new Row({title:'My engine',comments:WORDS,facts:`${WORDS}`,factsTip:`${WORDS}`}).html();
  pin(row.includes('data-icon="comment"')&&row.includes(`<span class="ui-row-facts" title="the comments kept on engine &quot;my-engine&quot; cannot be read: the feed is no list">`),
    'a Row\'s facts carry the whole line for a tip, its quotes escaped');
  pin(!new Row({title:'x',facts:'MIT · 2'}).html().includes('ui-row-facts" title'),'negative: a line that fits has no tip');
  const catalog=new EngineCatalogPage({doc:{},rows:()=>[ROWS.refused],admin:()=>false,write:async()=>{},reload:async()=>{},paint:()=>{},parameters:()=>{}});
  const html=catalog.rowHtml(ROWS.refused,{comments:WORDS,facts:`${WORDS}`,factsTip:`${WORDS}`});
  pin(html.includes('class="ui-row-facts" title="the comments kept on engine &quot;my-engine&quot;')&&html.includes('data-t="engine-catalog-row"'),'the catalog\'s row hands the tip to the page');
}

// ── The six tables.
{
  for(const lang of LANGS){
    const table=tables[lang];
    pin(table.enginesFactComments==='{n}'&&translate(lang,'enginesFactComments',{n:7})==='7','the count in '+lang);
    pin(typeof table.enginesFactCommentsMalformed==='string'&&!table.enginesFactCommentsMalformed.includes('💬')&&table.enginesFactCommentsMalformed.includes('{said}'),'the words of a figure the page cannot read in '+lang);
  }
  pin(new Set(LANGS.map((lang)=>tables[lang].enginesFactCommentsMalformed)).size===6,'negative: each language says it in its own words');
}

// ── The page's wiring, read off its source.
{
  const page=fs.readFileSync(new URL('../static/js/engines-page.js',import.meta.url),'utf8');
  const list=fs.readFileSync(new URL('../static/js/engine-list.js',import.meta.url),'utf8');
  pin(page.includes('comments: (id) => this.comments.count(id) });'),'the list reads the count of the feed the page has read');
  pin(/paintComments\(id\) \{\n[^\n]*\n\s*if \(this\.state === "read" && this\.list\.rowsKey\(\) !== this\.drawn\.rows\) this\.paintRows\(\);/.test(page),
    'a feed that moved draws the rows again when their key changed');
  pin(list.includes('rowsKey()')&&list.includes('${this.facts(row)}'),'the rows\' key holds the facts line, so the figure moves it');
  // The answer of the controller itself, as its conformance sweep froze it (#339): read here, never written.
  const frozen=fs.readFileSync(new URL('../tests/frozen/admin.jsonl',import.meta.url),'utf8').split('\n').filter(Boolean).map((line)=>JSON.parse(line));
  const sweep=frozen.find((one)=>one.key==='sweep · GET /api/engine-catalog');
  const rows=sweep?.said?.json?.engines||[];
  pin(rows.length>0,'the controller\'s frozen answer to GET /api/engine-catalog is found, with its rows');
  pin(rows.every((row)=>Number.isInteger(row.comments)&&row.comments>=0&&!Object.hasOwn(row,'commentsUnreadable')),'the controller\'s own answer: every row says its count, as a number, and none says a refusal');
  const real=new EngineList({catalog:{rows:()=>rows,admin:()=>false,current:()=>null,rowHtml:(row,opts)=>JSON.stringify({id:row.id,...opts})+'\n',messageHtml:()=>'',addHtml:()=>''},runners:()=>[],anywhere:()=>true});
  pin(rows.every((row)=>EngineCommentCount.of(row).kind==='silent'&&!real.facts(row).includes('💬')&&!real.factsTip(row)),'a fleet with no comments, as the controller says it: every row silent, no mark, no tip');
  const said=rows.map((row)=>({...row,comments:row.id===rows[0].id?4:row.comments}));
  pin(new EngineList({catalog:{rows:()=>said},runners:()=>[],anywhere:()=>true}).facts(said[0]).endsWith('4'),'the controller\'s own row with 4 comments: the mark and 4 after the licence');
}
console.log(pass.map((why)=>`  ok  ${why}`).join('\n'));
console.log(`js engine comment count OK: ${pass.length} pins — the five answers, the facts line, the tip, the six tables, the page's wiring`);
'''


class EngineCommentCountPins:
    def run(self):
        probe = ROOT / "scripts/.probe_engine_comment_count.tmp.mjs"
        probe.write_text(PROBE)
        try:
            result = subprocess.run(probe_args(find_node(), ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"},
                                    capture_output=True, text=True, timeout=120)
            print(result.stdout or result.stderr)
            if result.returncode and result.stdout:
                print(result.stderr)
            return result.returncode
        finally:
            probe.unlink(missing_ok=True)


if __name__ == "__main__":
    raise SystemExit(EngineCommentCountPins().run())
