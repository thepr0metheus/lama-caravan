#!/usr/bin/env python3
"""The trial of an engine's version on a machine (issue #223) on the page, on the real modules: the gate a machine holds a new assembly
back by (engine-trial-gate.js TrialGate — the controller's `engineGate` read, never made up: a failed trial holds a catalog engine back,
an engine added by link waits for a pass, a version never tried is offered and says so, the runner a form is on stays its own); the
trial's cell of a version's row in the card (engine-trial-view.js EngineTrialView — running, passed, failed, refused, none, a scout that
runs none, a record that does not read, what it weighed with «not weighed» for what it did not, never 0); the act that runs one
(engine-version-acts.js: asked first, sent, followed by the trial's status, a refusal kept); the follower two install windows share
(engine-trial-follow.js TrialFollow: what comes after the install, a trial of another version told apart, a refusal before any machine,
a scout that runs none); and, read off the source by the shape of a call and never by a name a page gives its own local, that the form's
runner tabs and the machine's launch builder both ask TrialGate (issue #489: read by letters, that last check reddened a rename).

Each rule with its negative. i18n and dialogs are stubbed: the words are English as the table says them, the confirm window writes down
what it is asked and answers as told.

Run: python3 scripts/test_js_engine_trial.py
"""
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
const {translate}=await import('../static/js/i18n-data.js');
const asked=[];let answer=true;
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>translate('en',key,vars),
 'i18n.errorWords':(error)=>error?.message||String(error),
 'dialogs.appConfirm':async(message,opts)=>{asked.push({message,danger:opts?.danger,label:opts?.confirmLabel});return answer;},
};
const {TrialGate}=await import('../static/js/engine-trial-gate.js');
const {EngineTrialView}=await import('../static/js/engine-trial-view.js');
const {TrialFollow}=await import('../static/js/engine-trial-follow.js');
const {EngineVersionActs}=await import('../static/js/engine-version-acts.js');
const {InstallJob}=await import('../static/js/engine-install-job.js');
const say=(key,vars={})=>translate('en',key,vars);
const esc=(s)=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
const pass=[];
const pin=(cond,why)=>{assert.ok(cond,why);pass.push(why);};

// ── The gate of a new assembly, as the controller says it on each machine of the board.
const BASALT={id:'basalt',labelKey:'runnerBasalt'};
const LINKED={id:'linked'};
const host={id:'box',engineGate:{
  basalt:{offered:false,trial:'failed',version:'0.5.5',why:'the engine ended before it answered its health: exit code 3'},
  strata:{offered:true,trial:'untried',version:'v0.2.19'},
  moonshine:{offered:true,trial:'refused',version:'0.1.6',why:'no trial model for moonshine-lang in the library: a trial downloads none'},
  linked:{offered:false,trial:'untried',version:'v1'},
  whisper:{offered:true,trial:'passed',version:'1.0'}}};
{
  const held=TrialGate.takes(host,BASALT,{ok:true});
  pin(held.ok===false&&held.reason===say('trialGateFailed',{engine:'Basalt',version:'0.5.5',why:'the engine ended before it answered its health: exit code 3'}),
    'a failed trial holds the engine back from a new assembly, in the gate\'s words');
  pin(TrialGate.takes(host,BASALT,{ok:true},true).ok===true,'the runner the form is already on stays its own: nothing running or saved is touched');
  pin(TrialGate.takes(host,{id:'strata'},{ok:true}).ok===true&&TrialGate.words(host,{id:'strata',labelKey:'runnerStrata'})
    ===say('trialGateUntried',{engine:'Strata',version:'v0.2.19'}),'a version never tried is offered, and says it has no trial run yet');
  pin(TrialGate.takes(host,{id:'moonshine'},{ok:true}).ok===true&&TrialGate.words(host,{id:'moonshine'}).includes('no trial model for moonshine-lang'),
    'a refused trial offers the engine and says why it was refused');
  pin(TrialGate.takes(host,LINKED,{ok:true}).ok===false&&TrialGate.words(host,LINKED)===say('trialGateLinked',{engine:'linked',version:'v1',why:'—'}),
    'an engine added by link waits for a pass');
  pin(TrialGate.takes(host,{id:'whisper'},{ok:true}).ok===true&&TrialGate.words(host,{id:'whisper'})==='','a version that passed: offered, nothing to say');
  const own={ok:false,reasonKey:'runnerNeedsGguf'};
  pin(TrialGate.takes(host,BASALT,own)===own,'negative: a runner its own rule holds back keeps its own reason');
  pin(TrialGate.takes({id:'old'},BASALT,{ok:true}).ok===true&&TrialGate.words({id:'old'},BASALT)==='',
    'negative: a machine the controller names no gate on offers as before — nothing is held back by a guess');
  pin(TrialGate.takes(null,BASALT,{ok:true}).ok===true,'negative: a form that plans on no machine has no gate');
  const broken={id:'box',engineGateError:'the stored trials of the engines are unreadable: not a table of machines'};
  pin(TrialGate.takes(broken,BASALT,{ok:true}).ok===true&&TrialGate.words(broken,BASALT)
    ===say('trialGateUnread',{why:'the stored trials of the engines are unreadable: not a table of machines'}),
    'trials that do not read are said, and offer as before');
  pin(TrialGate.of({engineGate:{basalt:{trial:'failed'}}},'basalt')===null,'negative: a gate with no answer of offered or not is no gate');
}

// ── The trial's cell of a version's row.
const verdict=(state,extra={})=>({engine:'basalt',version:'0.5.5',tag:'basalt@0.5.5',job:'llm',model:'m/a/q.basalt',state,
  why:state==='passed'?'':'the engine did not answer its health on /health in 600 s',startedAt:1700000000,endedAt:1700000060,
  on:{card:0,name:'RTX 5090'},figures:{healthSeconds:9.5,askSeconds:0.7,vramMiB:[{card:0,mib:4100}],ramMiB:null},caches:[],answer:'Hello.',log:[],...extra});
const machine=(trials,extra={})=>({machine:'Box',hostId:'box',online:true,tries:true,trials,trial:null,...extra});
{
  const passed={verdict:verdict('passed'),memory:{rule:null,kept:'measured',vramMiB:4100,ramMiB:null},caravan:'2.1.60',keptAt:1700000060};
  let html=EngineTrialView.cellHtml(machine({'0.5.5':passed}),'basalt','0.5.5');
  pin(html.includes('data-t="engines-version-trial" data-t-id="box:0.5.5" data-t-state="passed"')&&html.includes(say('enginesTrialPassed')),'a pass, said');
  const figures=EngineTrialView.figures(passed);
  pin(figures===[say('enginesTrialHealth',{s:9.5}),say('enginesTrialAsk',{s:0.7}),say('enginesTrialCard',{card:0,mib:4100}),
    `${say('enginesTrialRam',{mib:'—'})} (${say('enginesTrialUnweighed')})`].join(' · '),
    'what it weighed, in words; the machine\'s memory it did not weigh said as not weighed — never 0');
  html=EngineTrialView.cellHtml(machine({'0.5.5':{verdict:verdict('failed')}}),'basalt','0.5.5');
  pin(html.includes('data-t-state="failed"')&&html.includes('the engine did not answer its health on /health in 600 s'),'a failure, with why');
  const refused={verdict:verdict('refused',{on:null,why:'no room on any card: card 0 (RTX 5090) has 900 MiB free; the trial needs 5000 MiB',
    figures:{healthSeconds:null,askSeconds:null,vramMiB:null,ramMiB:null}})};
  html=EngineTrialView.cellHtml(machine({'0.5.5':refused}),'basalt','0.5.5');
  pin(html.includes('data-t-state="refused"')&&html.includes('no room on any card')&&!html.includes('engines-version-trial-figures'),
    'a refusal, with why, and no figures: nothing ran, nothing was weighed');
  pin(EngineTrialView.cellHtml(machine({}),'basalt','0.5.5').includes(`data-t-state="none">${esc(say('enginesTrialNone'))}`),
    'a version never tried says it has no trial run yet — never drawn as passed');
  pin(EngineTrialView.cellHtml(machine({},{tries:false}),'basalt','0.5.5',null,'2.61.0').includes(esc(say('enginesTrialOldScout',{need:'2.61.0'}))),
    'a scout that runs no trial is named, with the version it needs');
  pin(EngineTrialView.cellHtml(machine({'0.5.5':{unreadable:'verdict.version: required'}}),'basalt','0.5.5')
    .includes(esc(say('enginesTrialUnreadable',{why:'verdict.version: required'}))),'a record that does not read says why');
  const running=machine({'0.5.5':passed},{trial:{running:true,tag:'basalt@0.5.5',lastLine:'healthy on /health after 9.5 s'}});
  html=EngineTrialView.cellHtml(running,'basalt','0.5.5');
  pin(html.includes('data-t-state="running"')&&html.includes('healthy on /health after 9.5 s'),'the trial the machine runs now stands before the last one kept');
  const other=machine({},{trial:{running:true,tag:'strata@0.5.5'}});
  pin(EngineTrialView.of(other,'basalt','0.5.5').state==='none','negative: the trial of another engine of the same version is not this one\'s');
  const cpu={verdict:verdict('passed',{on:{cpu:true},figures:{healthSeconds:2,askSeconds:0.1,vramMiB:null,ramMiB:300}})};
  pin(EngineTrialView.figures(cpu).includes(say('enginesTrialCpu'))&&EngineTrialView.figures(cpu).includes(say('enginesTrialRam',{mib:300})),
    'on the processor: said so, no card drawn');
  // Only a model the engine downloaded by itself fails a trial; a compiler's cache that grew is said beside the pass (#223, 2026-11-30).
  const compiled={verdict:verdict('passed',{caches:[{folder:'~/.cache/vllm',grewBytes:327155712,download:false,said:'compile cache, allowed'}]})};
  html=EngineTrialView.cellHtml(machine({'0.5.5':compiled}),'basalt','0.5.5');
  pin(html.includes('data-t-state="passed"')&&html.includes('data-t="engines-version-trial-caches">~/.cache/vllm +312 MiB: compile cache, allowed</span>'),
    'a growth that is allowed is said beside the pass, in the scout\'s words');
  const downloaded={verdict:verdict('failed',{why:'the engine downloaded a model by itself: ~/.cache/huggingface grew by 2.0 MiB: a cache of models',
    caches:[{folder:'~/.cache/huggingface',grewBytes:2097152,download:true,said:'a cache of models'},
      {folder:'~/.cache/torch',grewBytes:null,download:false,said:'not weighed: more than 500000 entries'}]})};
  pin(EngineTrialView.caches(downloaded)==='~/.cache/huggingface +2 MiB: a cache of models · ~/.cache/torch: not weighed: more than 500000 entries',
    'a download and a cache not weighed, each in its words — no size drawn for the one not weighed');
  pin(!EngineTrialView.cellHtml(machine({'0.5.5':passed}),'basalt','0.5.5').includes('engines-version-trial-caches'),
    'negative: a trial whose caches did not grow says nothing of them');
  const follow={state:()=>'passed',verdict:()=>compiled.verdict,line:()=>''};
  const hooks={line:'engine-update-trial',figures:'engine-update-trial-figures',caches:'engine-update-trial-caches'};
  const window=EngineTrialView.windowHtml(follow,'basalt@0.5.5','installed',{version:'0.5.5',machine:'Box'},hooks);
  pin(window.includes('data-t="engine-update-trial-caches">~/.cache/vllm +312 MiB: compile cache, allowed</p>'),
    'the window that installed the version says the same under its trial');
}

// ── The act that runs a trial.
const clock={timers:[],setInterval(fn){this.timers.push(fn);return this.timers.length;},clearInterval(id){this.timers[id-1]=null;}};
let sent=[],answers={},changed=0;
const call=async(path,opts={})=>{sent.push({path,method:opts.method||'GET',body:opts.body});const said=answers[path.split('?')[0]];
  if(said instanceof Error) throw said;return said?said(opts.body):{ok:true};};
const acts=new EngineVersionActs({call,changed:async()=>{changed++;},name:(id)=>id==='basalt'?'Basalt':id,
  machine:()=>({machine:'Box'}),clock});
{
  answers['/api/engines/trial']=()=>({ok:true,hostId:'box',engine:'basalt',version:'0.5.5',job:{running:true,tag:'basalt@0.5.5'}});
  answers['/api/engines/trial-status']=()=>({running:false,done:true,rc:0,tag:'basalt@0.5.5',lines:['passed'],next:1,verdict:verdict('passed')});
  await acts.press({enginesVersionAct:'trial',enginesVersionEngine:'basalt',enginesVersionHost:'box',enginesVersionId:'0.5.5'});
  pin(asked[0].message===say('enginesTrialConfirm',{engine:'Basalt',version:'0.5.5',machine:'Box'})&&asked[0].danger===false
    &&asked[0].label===say('enginesTrialRun'),'«Run the trial» asks first, in words of what it does and what it leaves alone');
  assert.deepEqual(sent[0],{path:'/api/engines/trial',method:'POST',body:{hostId:'box',engine:'basalt',version:'0.5.5'}});
  await new Promise((r)=>setImmediate(r));
  pin(sent.some((one)=>one.path==='/api/engines/trial-status?hostId=box&since=0'),'then its job followed by the trial\'s status, from its first line');
  pin(InstallJob.tried(acts.trialOn('box').job)==='passed'&&changed===1&&!acts.busy(),'its end read by its verdict, the machines read again, the hold let go');
  sent=[];asked.length=0;answer=false;
  await acts.press({enginesVersionAct:'trial',enginesVersionEngine:'basalt',enginesVersionHost:'box',enginesVersionId:'0.5.5'});
  pin(sent.length===0,'negative: «Cancel» sends nothing');
  answer=true;sent=[];changed=0;
  answers['/api/engines/trial']=()=>({ok:true,trial:{verdict:verdict('refused',{why:'no trial model for basalt in the library: a trial downloads none'})}});
  await acts.press({enginesVersionAct:'trial',enginesVersionEngine:'basalt',enginesVersionHost:'box',enginesVersionId:'0.5.5'});
  pin(changed===1&&!sent.some((one)=>one.path.startsWith('/api/engines/trial-status')),
    'a trial refused before the machine was asked is kept as it is: the machines read again, nothing followed');
  answers['/api/engines/trial']=new Error('box: an engine install is running: strata@v0.2.19 — the trial waits for its end');
  await acts.press({enginesVersionAct:'trial',enginesVersionEngine:'basalt',enginesVersionHost:'box',enginesVersionId:'0.5.5'});
  pin(acts.refusal('basalt').includes('the trial waits for its end')&&!acts.busy(),'the scout\'s refusal kept in its words, the hold let go');
}

// ── The follower the two install windows share.
{
  const follow=new TrialFollow({call,clock});
  pin(follow.state('basalt@0.6.0','')==='ahead','before the install: the trial comes after it');
  follow.installed('planned');
  pin(follow.state('basalt@0.6.0','running')==='ahead'&&!follow.going('basalt@0.6.0','running'),'while it installs, still ahead');
  answers['/api/engines/trial-status']=()=>({running:true,tag:'basalt@0.6.0',lastLine:'asking /v1/chat/completions of a llm engine',lines:[],next:0});
  sent=[];follow.begin('box');await new Promise((r)=>setImmediate(r));
  pin(sent[0].path==='/api/engines/trial-status?hostId=box&since=0'&&follow.state('basalt@0.6.0','installed')==='running'
    &&follow.going('basalt@0.6.0','installed')&&follow.line()==='asking /v1/chat/completions of a llm engine',
    'installed whole: the trial followed, running, its last line');
  answers['/api/engines/trial-status']=()=>({running:false,done:true,rc:1,tag:'basalt@0.6.0',lines:[],next:1,verdict:{...verdict('failed'),version:'0.6.0',tag:'basalt@0.6.0'}});
  await clock.timers.find(Boolean)();
  pin(follow.state('basalt@0.6.0','installed')==='failed'&&follow.verdict('basalt@0.6.0','installed').why.includes('600 s'),'its end by its verdict');
  follow.job.job={running:false,done:true,rc:0,tag:'basalt@0.5.5',verdict:verdict('passed')};
  pin(follow.state('basalt@0.6.0','installed')==='lost'&&follow.verdict('basalt@0.6.0','installed')===null,
    'negative: the job of another version is not this trial — never drawn as its pass');
  const none=new TrialFollow({call,clock});none.installed(null);
  pin(none.state('basalt@0.6.0','installed')==='none'&&!none.going('basalt@0.6.0','installed'),'a scout that runs no trial: said, and nothing held back');
  const refusedBefore=new TrialFollow({call,clock});refusedBefore.installed({verdict:verdict('refused')});
  pin(refusedBefore.state('basalt@0.6.0','installed')==='refused'&&refusedBefore.verdict('basalt@0.6.0','installed').state==='refused',
    'a trial refused before any machine was asked: its record is its end');
}

for (const why of pass) console.log("  ok  " + why);
console.log(`js engine trial OK: ${pass.length} pins — the gate, the version's cell, the act, the windows' follower`);
'''


NAME = r"[A-Za-z_$][A-Za-z0-9_$]*"
#: Where a card says why a runner is refused: only when it is refused, in the gate's own words, and a dictionary key only where the
#: gate left the reason unworded. The three reads are one name — one verdict answers all of them — and what that verdict is called
#: is not a fact (#489: this check counted the letters `takes.reason || t(takes.reasonKey`, so renaming the local `takes` reddened
#: the main pipeline over a page that did not change).
GATE_WORDS = re.compile(rf"\b({NAME})\s*\.\s*ok\s*\?\s*(?:\"\"|'')\s*:\s*\1\s*\.\s*reason\s*\|\|\s*t\(\s*\1\s*\.\s*reasonKey")
#: The card is told which version of the scout a trial needs, by the page that reads the machines: a name passed through, and what
#: the name is called is not a fact either.
SCOUT_NEED = re.compile(rf"\bneed\s*:\s*\(\s*({NAME})\s*\)\s*=>\s*this\s*\.\s*installed\s*\.\s*need\s*\(\s*\1\s*\)")
#: The rule the board hands the launch builder, which must be the one that asks the gate: a rule the builder was never given asks
#: nothing, however correctly it is written. Since issue #720 it is the gate alone, asked of an engine's row — no file is weighed: an
#: engine ID is refused by no file's name.
BUILDERS_RULE = re.compile(rf"gate\s*:\s*\(\s*({NAME})\s*\)\s*=>\s*$")


class Ask(NamedTuple):
    """One ask of the trial gate, read off a page: where it stands, and the arguments the page gives it."""

    at: int
    args: tuple

    def weighs(self, rule):
        """Whether the answer handed to the gate was weighed for the runner the gate is asked about, by `rule`. Ask the gate about
        one engine and hand it the answer weighed for another, and it holds back an engine nobody asked about."""
        row = self.args[1].strip() if len(self.args) > 1 else ""
        given = JsSource(self.args[2]).calls(rule) if len(self.args) > 2 else []
        return bool(re.fullmatch(NAME, row)) and len(given) == 1 and bool(given[0].args) and given[0].args[0].strip() == row

    def keeps_the_tab(self):
        """Whether the page tells the gate which runner the form is already on, by its id. Without it an engine the gate holds back
        strips the tab the operator is standing on, and the form cannot show the assembly they are editing."""
        row = self.args[1].strip() if len(self.args) > 1 else ""
        kept = self.args[3].strip() if len(self.args) > 3 else ""
        return bool(re.fullmatch(NAME, row)) and re.fullmatch(
            rf"{re.escape(row)}\s*\.\s*id\s*===\s*{NAME}|{NAME}\s*===\s*{re.escape(row)}\s*\.\s*id", kept) is not None


class JsSource:
    """A page of static/js, read as code: where its calls of a named function stand, and what arguments the page gives them.

    Written because issue #489 was a check that read the source as letters: an identifier was part of the pattern, so renaming a
    local of a page — the page unchanged in every way a reader would call a change — reddened the main pipeline. Here an identifier
    stands for any identifier and what must match is the shape of a call.

    A scanner, not a parser: it knows comments, strings, template literals (whose `${…}` is code) and regular expression literals,
    which is all that is needed to say where an argument begins and ends. A real JS parse would need node, and a guard that needs
    node says nothing about the wiring when node is missing; `_code_words.ScriptWords` knows the same JS text, but only which words
    it holds, not which call they belong to.

    Why a class and not functions: the blanked mask is state the same page is asked about twice, and a module-level mask of a page
    would be state that outlives the page it was read from."""

    #: After these words a `/` begins a regular expression; after a word that is not one of them, a number, a string or a closing
    #: bracket, the same slash divides. JS itself tells them no other way.
    AFTER_REGEX = {"return", "typeof", "case", "do", "else", "in", "of", "new", "delete", "void", "throw", "instanceof", "yield", "await"}
    WORD = re.compile(NAME)
    NUMBER = re.compile(r"[0-9][0-9_]*(?:\.[0-9_]+)?(?:e[+-]?[0-9_]+)?", re.I)

    @classmethod
    def of(cls, root, name):
        """The page `static/js/<name>`, read as code."""
        return cls((root / "static" / "js" / name).read_text(encoding="utf-8"))

    def __init__(self, text):
        self.text, self.at, self.last = text, 0, ""
        #: The page with everything that is not code blanked to spaces, the same length and the same places.
        self.mask = list(text)
        self.read(False)
        self.mask = "".join(self.mask)

    def read(self, inside_template):
        """Code up to the end of the page, or, inside a template's `${`, up to the `}` that closes it."""
        text, depth = self.text, 0
        while self.at < len(text):
            letter, pair = text[self.at], text[self.at:self.at + 2]
            if letter == "\n":
                self.at += 1
            elif pair == "//":
                self.hollow(self.at, text.find("\n", self.at))
            elif pair == "/*":
                #: The `*/` that ends a block comment goes with it: leave the pair standing, and the `/` of it begins a regular
                #: expression that hollows whatever the page says next.
                stop = text.find("*/", self.at + 2)
                self.hollow(self.at, len(text) if stop < 0 else stop + 2)
            elif letter in "\"'":
                #: The quotes stay, what they held goes: a check may ask that an empty string stands here (a card of a runner the
                #: gate does not hold back says nothing), and no check may name a page by a word it only quotes.
                stop = self.quoted(letter)
                self.hollow(self.at + 1, stop, keep=1 if self.text[stop - 1] == letter else 0, value=True)
            elif letter == "`":
                self.template()
            elif letter == "/" and self.regex_may_start():
                self.hollow(self.at, self.regex(), value=True)
            elif self.NUMBER.match(text, self.at):
                #: A number is a value too, and after one a slash divides: read `1 / 2` as a regular expression, and the scanner
                #: hollows everything up to the next slash it guesses at.
                self.last, self.at = "value", self.NUMBER.match(text, self.at).end()
            elif self.WORD.match(text, self.at):
                word = self.WORD.match(text, self.at)
                self.last, self.at = "word:" + word.group(), word.end()
            elif letter == "{":
                depth, self.at, self.last = depth + 1, self.at + 1, letter
            elif letter == "}":
                if inside_template and depth == 0:
                    #: The `}` that closes a template's `${` is not code either — its `${` was blanked on the way in, and a mask
                    #: with one brace left is a mask where an argument is cut in the middle.
                    self.mask[self.at], self.at = " ", self.at + 1
                    return
                depth, self.at, self.last = depth - 1, self.at + 1, "value"
            elif letter in " \t\r":
                #: A space is not the last thing: it leaves it. Overwrite the marker with the space, and `w / (pts.length − 1)`
                #: begins a regular expression that runs to the next slash the page happens to hold.
                self.at += 1
            else:
                self.last, self.at = ("value" if letter in ")]}" else letter), self.at + 1

    def hollow(self, start, stop, keep=0, value=False):
        """What stands between here and `stop` is not code: spaces in its place, its places kept, so the line a check names is the
        line the page has. `stop` short of zero is the end of the page: an unterminated comment ends with it, not with the file.
        `keep` leaves that many last places standing, which is how the quote marks of a string survive what they held."""
        stop = len(self.text) if stop is None or stop < 0 else stop
        for at in range(start, stop - keep):
            if self.text[at] != "\n":
                self.mask[at] = " "
        self.at = stop
        self.last = "value" if value else self.last

    def quoted(self, quote):
        """The end of a string that begins here; one cut short by the end of its line ends with that line."""
        stop = self.at + 1
        while stop < len(self.text) and self.text[stop] != quote:
            if self.text[stop] == "\\" and stop + 1 < len(self.text) and self.text[stop + 1] != "\n":
                stop += 2
            elif self.text[stop] == "\n":
                return stop
            else:
                stop += 1
        return min(stop + 1, len(self.text))

    def regex(self):
        """The end of a regular expression literal beginning here, its flags with it."""
        stop, in_class = self.at + 1, False
        while stop < len(self.text) and self.text[stop] != "\n":
            if self.text[stop] == "\\":
                stop += 2
            elif self.text[stop] == "[":
                in_class, stop = True, stop + 1
            elif self.text[stop] == "]":
                in_class, stop = False, stop + 1
            elif self.text[stop] == "/" and not in_class:
                break
            else:
                stop += 1
        stop += 1
        while stop < len(self.text) and self.text[stop].isalpha():
            stop += 1
        return stop

    def template(self):
        """A template literal beginning here: its text hollowed, what its `${…}` holds read as the code it is."""
        self.mask[self.at] = " "
        self.at += 1
        text = self.text
        while self.at < len(text):
            if text[self.at] == "\\":
                self.hollow(self.at, self.at + 2)
            elif text[self.at] == "`":
                self.mask[self.at], self.at, self.last = " ", self.at + 1, "value"
                return
            elif text.startswith("${", self.at):
                self.mask[self.at] = self.mask[self.at + 1] = " "
                self.at += 2
                self.last = "("
                self.read(inside_template=True)
            else:
                if text[self.at] != "\n":
                    self.mask[self.at] = " "
                self.at += 1
        self.last = "value"

    def regex_may_start(self):
        if self.last.startswith("word:"):
            return self.last[len("word:"):] in self.AFTER_REGEX
        return self.last != "value" and self.last not in ")]}"

    def calls(self, name):
        """Every call of `name` the code makes — a comment or a string that speaks of it is not a call — each one its arguments."""
        opener = re.compile(rf"(?<![\w$.]){re.escape(name)}\s*\(")
        found = []
        for hit in opener.finditer(self.mask):
            args = self.arguments(hit.end() - 1)
            if args is not None:
                found.append(Ask(hit.start(), tuple(args)))
        return found

    def arguments(self, opener):
        """The arguments of the call whose `(` stands at `opener`, split at the commas of that call alone: what a bracket or a brace
        opens, the call closes before its next comma. None when the page ends before the call does."""
        args, depth, start = [], 0, opener + 1
        for at in range(opener + 1, len(self.mask)):
            letter = self.mask[at]
            if letter in "([{":
                depth += 1
            elif letter in ")]}":
                if depth == 0:
                    args.append(self.text[start:at].strip())
                    return [a for a in args if a]
                depth -= 1
            elif letter == "," and depth == 0:
                args.append(self.text[start:at].strip())
                start = at + 1
        return None

    def meaning(self, expression):
        """What an expression of the page is: itself, or, when it is a name, what the page set that name to. One step, which is how
        the pages hold the machine — `const host = topologyHost(formMachine(pfx));` above the tabs that ask it — and no further."""
        name = expression.strip()
        if not re.fullmatch(NAME, name):
            return name
        bound = re.search(rf"\b(?:const|let|var)\s+{re.escape(name)}\s*=\s*", self.mask)
        if not bound:
            return name
        rest = self.mask[bound.end():]
        end = rest.find(";")
        return rest if end < 0 else rest[:end]

    def asks_by_the_machine(self, ask, through=None):
        """Whether the gate is asked by a machine record: `topologyHost(…)`, in the call or in the name the call uses for it.
        `through` names which machine, as `formMachine` names the one the form plans on. This is not a wider or narrower formality:
        the gate reads `engineGate` off the machine and offers every engine for anything that is not a machine, so a wiring that
        lost `topologyHost` keeps its call and stops holding anything back (#223 is what an engine offered without a trial costs)."""
        host = JsSource(self.meaning(ask.args[0]) if ask.args else "")
        asked = host.calls("topologyHost")
        if not asked or not asked[0].args:
            return False
        return not through or any(JsSource(machine).calls(through) for one in asked for machine in one.args)

    def handed_to_the_builder(self, ask):
        """Whether this ask is what the `gate(row)` rule returns, about the row it is handed: the rule the board hands the launch
        builder, so the machine's card holds back what the form's tabs hold back. An ask the builder was never given is a rule nobody
        runs; an ask about another row than the one the builder asks of holds back an engine nobody asked about."""
        rule = BUILDERS_RULE.search(self.mask[:ask.at])
        return rule is not None and len(ask.args) > 1 and ask.args[1].strip() == rule.group(1)


class Wiring:
    """The pages a trial of an engine's version reaches, read by what they do, not by how they spell it (issue #489).

    The check used to search the pages for the letters of one call, local names and all. Renaming `r` to `row` — the same page,
    behaviour unchanged to the byte — reddened the main pipeline, and the next reader learns to keep a name that says nothing
    because a test holds it. So every identifier here stands for any identifier, and what has to match is the shape of the call.

    Each fact says what it holds and what its negative is: the check reddens when the wiring stops doing the thing, and only then."""

    def __init__(self):
        self.edit = JsSource.of(ROOT, "llama-edit.js")
        self.nodes = JsSource.of(ROOT, "machine-lane.js")
        self.build = JsSource.of(ROOT, "machine-build.js")
        #: The build window's verdict on an engine ID's card, cut out of machine-build.js in #721 (`LaunchEngineVerdict`).
        self.verdict = JsSource.of(ROOT, "launch-engine-verdict.js")
        self.engines = JsSource.of(ROOT, "engines-page.js")
        #: The two windows are read for the hook each gives the trial's caches: the hook IS a string, so these pages are read as
        #: they are written, not through the mask that hides what a page quotes.
        self.update = (ROOT / "static" / "js" / "engine-update-view.js").read_text(encoding="utf-8")
        self.add = (ROOT / "static" / "js" / "engine-add-view.js").read_text(encoding="utf-8")

    def problems(self):
        """Every fact of the wiring the pages do not hold, in the words an operator reads on a red pipeline."""
        return [said for said in (self.form_asks_by_the_machine_it_plans_on(),
                                  self.builder_asks_by_the_machine_of_the_page(),
                                  self.card_says_the_gates_words(),
                                  self.card_is_told_the_scouts_version(),
                                  self.the_two_windows_hook_their_caches()) if said]

    def form_asks_by_the_machine_it_plans_on(self):
        """llama-edit.js: the runner tabs ask the gate by the machine the form plans on, weigh the engine they ask about, and tell
        the gate which tab the form is already on."""
        asked = self.edit.calls("TrialGate.takes")
        if not asked or not all(self.edit.asks_by_the_machine(one, through="formMachine") and one.weighs("runnerAvailability")
                                and one.keeps_the_tab() for one in asked):
            return ("llama-edit.js: the runner tabs must ask TrialGate by the machine the form plans on "
                    "(topologyHost of formMachine), weighing the same runner, the current tab kept")
        return ""

    def builder_asks_by_the_machine_of_the_page(self):
        """machine-lane.js (the machine's page, cut out of topology-nodes.js in #687): the rule the board hands the launch builder asks the
        gate by the machine of the page, about the engine's row the builder asks of (issue #720: no file is weighed beside it)."""
        asked = self.nodes.calls("TrialGate.takes")
        if not asked or not all(self.nodes.asks_by_the_machine(one) and self.nodes.handed_to_the_builder(one) for one in asked):
            return "machine-lane.js: the launch builder's engines must ask TrialGate by the machine of the page"
        return ""

    def card_says_the_gates_words(self):
        """launch-engine-verdict.js: when a card says why a runner is refused, it says the gate's words; the key of a reason the gate
        left unworded is the fallback. One card says it, the engine ID's: since issue #720 an engine ID the gate holds back is not picked,
        so no file's card stands under it to say it again, and a second way of saying it is not expected — in the verdict, nor back in
        the window it was cut out of (machine-build.js, #721): the two are counted together."""
        said = sum(len(GATE_WORDS.findall(page.mask)) for page in (self.build, self.verdict))
        if said != 1:
            return ("launch-engine-verdict.js: a card held back by the gate must say the gate's words, not a key's "
                    "(the verdict's own `reason` before its `reasonKey`, on the engine ID's card, once with machine-build.js)")
        return ""

    def card_is_told_the_scouts_version(self):
        """engines-page.js: the version's card, among the things it is built with, is told which version of the scout a trial needs,
        from the page's own reading of the machines. The card is looked for by what it is — `EngineCard`, the class the page draws it
        from — and not by a word of the sentence beside it: three other readers of the page are handed the same `need`, and a check
        that stopped at the first of them would stay green the day the card is the one left without it."""
        if not any(SCOUT_NEED.search(arg) for card in self.engines.calls("new EngineCard") for arg in card.args):
            return "engines-page.js: the card must be told the scout's version a trial takes"
        return ""

    def the_two_windows_hook_their_caches(self):
        """The two windows that install a version each give the trial's caches a hook of their own: one name for both windows would
        draw one window's caches under the other."""
        if not re.search(r'caches:\s*"engine-update-trial-caches"', self.update) \
                or not re.search(r'caches:\s*"engine-add-trial-caches"', self.add):
            return "engine-update-view.js, engine-add-view.js: both windows must give the trial's caches a hook of their own"
        return ""


def main():
    problems = Wiring().problems()
    if problems:
        print("js engine trial FAILED (wiring):")
        for line in problems:
            print("  - " + line)
        raise SystemExit(1)
    print("  ok  the form's runner tabs and the machine's launch builder both ask TrialGate; the builder says its words")
    node = find_node()
    if not node:
        raise SystemExit("node required")
    probe = ROOT / "scripts" / ".probe_engine_trial.tmp.mjs"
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
