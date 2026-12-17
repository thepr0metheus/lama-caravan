#!/usr/bin/env python3
"""The guide of an engine's update on /engines (issue #307, part of the epic #220), by value on the real modules: where it opens — «How it
works» in the head of «Update…», and in the card's tab of machines and versions, where both «Update…» and the llama.cpp panel stand —,
what it says — the window's three steps in its order with what to check on each, the ways back once the new version stands, the other way
an engine changes on a machine —, and that the step it stands over waits where the person left it (engine-update.js EngineUpdate.guideOpen,
engine-update-view.js, engine-update-guide.js EngineUpdateGuide, engine-card.js, engines-page.js). Then the guide's facts against their
sources: the example of the window in engines/<id>/engine.toml, the figure of kept builds in the scout's update-llama.sh, the pictures in
static/img, the words in the six tables, the stylesheet's rules the guide stands on.

Each claim has its negative: a viewer gets no guide in the card, a shut guide draws the step and not itself, a step with no picture draws
none, a step the guide has no words for is refused, Escape shuts the guide and not the window while an install is on its way; an example
that moved, a picture of another size, a keeper of builds the scout no longer keeps and a table that lost a hole turn this red.

Run: python3 scripts/test_js_engine_update_guide.py
"""
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

from _css_rules import CssRules
from _js_pins import emit
from _node import find_node, node_search_paths, probe_args

ROOT = Path(__file__).resolve().parent.parent
LANGS = ("en", "ru", "zh", "es", "de", "ar")

PROBE = r'''
import './_js_globals.mjs';
import assert from 'node:assert/strict';
const LANGS=['en','ru','zh','es','de','ar'];
const tables={};
for(const code of LANGS) tables[code]=(await import(`../static/js/i18n/${code}.js`)).default;
const en=tables.en;
let table=en;
const say=(words,key,vars={})=>String(words[key]||en[key]||key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??`{${k}}`);
globalThis.__stubReturns={
 'i18n.t':(key,vars={})=>say(table,key,vars),
 'i18n.errorWords':(error)=>String(error?.message??error),
 'dialogs.appConfirm':async()=>true
};
const {EngineUpdate}=await import('../static/js/engine-update.js');
const {EngineUpdateView}=await import('../static/js/engine-update-view.js');
const {EngineUpdateGuide}=await import('../static/js/engine-update-guide.js');
const {EngineCard}=await import('../static/js/engine-card.js');
const {EnginesPage}=await import('../static/js/engines-page.js');
const esc=(s)=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
const stepName=(step)=>en[EngineUpdateView.STEP_WORDS[step]];
const EX=EngineUpdateGuide.EXAMPLE;

// The catalog's Basalt, the package that names a version past its own, and one machine that follows it.
const BASALT={id:'basalt',registered:true,package:'catalog',license:EX.license,version:EX.from,
  added:{from:'catalog',by:'owner',at:1764000000,agreed:[{spdx:EX.license,version:EX.from,by:'owner',at:1764000000}]},
  versions:{from:'newer',newer:[{version:EX.to,released:'2026-11-28',notes:'Gemma 4',installs:true}]}};
const MACHINE={machine:'sierra',hostId:'sierra',said:true,online:true,installs:true,looks:true,scoutVersion:'2.60.0',
  versions:[{version:EX.from,state:'installed',error:''}],use:{state:'pin',version:EX.from,chosen:null}};
const update=()=>new EngineUpdate({call:async()=>({ok:true}),machine:()=>MACHINE,needs:()=>'2.58.0',name:(id)=>id,
  changed:async()=>{},paint:()=>{},clock:{setInterval:()=>0,clearInterval:()=>{}}});

// ── The card's tab of machines and versions: «How it works» where «Update…» and the panel stand, an admin's on a launched engine.
let role='admin';
const guide=new EngineUpdateGuide({stepWords:EngineUpdateView.STEP_WORDS});
const catalog={admin:()=>role==='admin',current:()=>BASALT,adding:false};
const comments={count:()=>null,feedHtml:()=>'',pinnedHtml:()=>'x'};
const card=(own=guide)=>new EngineCard({catalog,comments,fleet:()=>[MACHINE],fleetState:()=>'read',
  versionActs:{busy:()=>false,refusal:()=>''},need:()=>null,updateGuide:own});
let html=card().machinesHtml(BASALT);
assert.ok(html.includes('data-engines-update-guide')&&html.includes(esc(en.engineAddGuideOpen)),
  'the guide\'s button stands at the head of the tab that holds «Update…» and the llama.cpp panel');
assert.ok(html.includes('data-t="engines-update-guide-toggle" aria-expanded="false"')&&!html.includes('data-t="engine-update-guide"'),
  'shut at first, and says so');
assert.ok(html.indexOf('data-engines-update-guide')<html.indexOf('data-engines-pinned'),'before the table of versions');
guide.show();
html=card().machinesHtml(BASALT);
assert.ok(html.includes('data-t="engine-update-guide"')&&html.includes('data-t="engines-update-guide-toggle" aria-expanded="true"'),
  'asked: the block stands in the tab, and the button says it is open');
guide.hide();
role='viewer';
assert.ok(!card().machinesHtml(BASALT).includes('data-engines-update-guide'),
  'negative: a viewer, who installs nothing, has no guide to installing');
role='admin';
const group={id:'parameters',registered:false,package:'catalog'};
assert.ok(!card().machinesHtml(group).includes('data-engines-update-guide'),
  'negative: an engine the caravan does not launch has neither «Update…» nor a guide to it');
assert.ok(!new EngineCard({catalog,comments}).machinesHtml(BASALT).includes('data-engines-update-guide'),
  'negative: a card given no guide has nothing to ask with');

// ── The window: the guide in place of the step, which waits where the person left it.
let painted=0;
const up=update();up.paint=()=>{painted++;};
const view=new EngineUpdateView(up);
Object.assign(up,{open:true,row:BASALT,hostId:'sierra'});
up.showGuide();
assert.deepEqual([up.open,up.step,up.guideOpen],[true,'pick',true],'asked with the window open: the guide over its first step');
assert.ok(painted>0,'and is drawn');
html=view.html();
assert.ok(html.includes('data-t="engine-update-guide"')&&!html.includes('data-t="engine-update-body"')&&!html.includes('data-t="engine-update-steps"'),
  'the guide stands in place of the step');
assert.ok(html.includes('data-t="engine-update-guide-toggle" aria-expanded="true"'),'«How it works» in the head says it is open');
assert.ok(html.includes('data-t="engine-update-guide-close"')&&html.includes(esc(en.engineAddGuideClose)),'and the way back to the steps');
assert.ok(html.includes('data-t="engine-update-close"'),'the window closes from the guide too');
up.hideGuide();
html=view.html();
assert.ok(html.includes('data-t="engine-update-body" data-t-id="pick"')&&!html.includes('data-t="engine-update-guide"'),
  'negative: shut, the guide gives the step back');
assert.ok(html.includes('data-t="engine-update-guide-toggle" aria-expanded="false"')&&html.includes(esc(en.engineAddGuideOpen)),
  'and «How it works» stays in the head');
Object.assign(up,{step:'license',chosen:EX.to,agreed:true});
up.toggleGuide();assert.equal(up.guideOpen,true,'«How it works» pressed: the guide');
up.toggleGuide();
assert.deepEqual([up.guideOpen,up.step,up.chosen,up.agreed],[false,'license',EX.to,true],
  'pressed again: the step the person was at, with the version they chose and the consent they gave');
up.showGuide();up.close();assert.equal(up.guideOpen,false,'a closed window forgets its guide');
up.reset();assert.equal(up.guideOpen,false,'and so does a window begun again');
// The card's block and the window's guide are two answers: neither opens the other.
guide.show();up.showGuide();
assert.deepEqual([up.guideOpen,guide.open()],[true,true],'both asked, both shown');
up.hideGuide();guide.hide();
assert.deepEqual([up.guideOpen,guide.open()],[false,false],'and each goes away by its own asking');

// ── What the guide says: the window's three steps in its order, each with its number and name as the row of steps draws them.
Object.assign(up,{open:true,row:BASALT,hostId:'sierra'});
up.showGuide();
html=view.html();
assert.deepEqual([...html.matchAll(/data-t="engine-update-guide-step" data-t-id="(\w+)"/g)].map((m)=>m[1]),EngineUpdate.STEPS,
  'the window\'s three steps, in its order');
assert.deepEqual(Object.keys(EngineUpdateGuide.STEPS).sort(),[...EngineUpdate.STEPS].sort(),
  'words for each step, and for no step the window has not');
EngineUpdate.STEPS.forEach((step,at)=>assert.ok(html.includes(`<span class="engine-add-num" aria-hidden="true">${at+1}</span>${esc(stepName(step))}</h3>`),
  `${step}: its number and name as the row of steps says them`));
assert.throws(()=>view.guide.stepHtml('nope',0,(key)=>key),/no words for the step "nope"/,'negative: a step the guide has no words for is refused, not drawn blank');
assert.throws(()=>new EngineUpdateGuide(),/needs the words of the steps/);
// The controls named by the window's, the card's and the panel's own words, with the example the pictures show.
const words=new EngineUpdateGuide({stepWords:EngineUpdateView.STEP_WORDS}).words();
for(const [what,named] of [
  ['the window\'s act and the card\'s tab',[en.enginesVerUpdate,en.enginesTabMachines]],
  ['the version list and its marks',[words.newer,en.engineUpdateTags,words.pin,words.held,words.unpinned]],
  ['the consent and the install',[words.agree,words.install]],
  ['the ways on',[words.ids,words.del]],
  ['the llama.cpp panel and its acts',[words.llamaUpdate,words.go,words.now,words.archive,words.restore]],
]) assert.ok(named.every((one)=>html.includes(`«${esc(one)}»`)),`${what}: named as the window, the card and the panel name them`);
assert.ok(html.includes(esc(say(en,'engineUpdateGuidePickTag',{tags:en.engineUpdateTags,newer:say(en,'engineUpdateNewer',{version:EX.from})}))),
  'step 1 with the line the picture shows');
assert.ok(html.includes(`${EX.from}`)&&html.includes(`${EX.to}`)&&html.includes(EX.license),'the example is in its words');
assert.ok(html.includes(esc(say(en,'engineUpdateGuideLlamaRestore',{keeps:EngineUpdateGuide.KEEPS,...words}))),
  `the number of builds a scout keeps is the figure the scout keeps (${EngineUpdateGuide.KEEPS})`);
// The pictures: the window at the steps that have one and the panel at its own, said in words; none at the step still to be taken.
const shots=[...html.matchAll(/<img class="engine-add-guide-shot" src="\/img\/([\w.-]+)" width="(\d+)" height="(\d+)" alt="([^"]*)" loading="lazy" data-t="engine-update-guide-shot" data-t-id="(\w+)">/g)]
  .map((m)=>({file:m[1],width:+m[2],height:+m[3],alt:m[4],at:m[5]}));
assert.deepEqual(shots.map((shot)=>[shot.at,shot.file]),
  [['pick','engine-update-pick.webp'],['license','engine-update-license.webp'],['llama','engine-update-llama.webp']],
  'a picture of the window at its steps 1 and 2 and of the panel, from /img/');
shots.forEach((shot)=>{
  const plan=shot.at==='llama'?EngineUpdateGuide.LLAMA:EngineUpdateGuide.STEPS[shot.at];
  assert.deepEqual([shot.width,shot.height],[plan.shot.width,plan.shot.height],`${shot.at}: its place kept while it loads`);
  const alt=shot.at==='llama'?en.engineUpdateGuideLlamaShot:say(en,'engineAddGuideShot',{n:EngineUpdate.STEPS.indexOf(shot.at)+1,step:stepName(shot.at)});
  assert.equal(shot.alt,esc(alt),`${shot.at}: the picture said in words`);
});
const install=html.split('data-t="engine-update-guide-step" data-t-id="install"')[1].split('</li>')[0];
assert.ok(!install.includes('<img')&&install.includes(esc(say(en,EngineUpdateGuide.STEPS.install.does,words))),
  'negative: the install has no picture — its log is another every time — and is said in words alone');
// The ways back and the panel's own steps, in their order.
const back=html.split('data-t="engine-update-guide-back"')[1].split('</section>')[0];
assert.ok(back.includes(`>${esc(en.engineUpdateGuideBackTitle)}</h3>`)
  &&EngineUpdateGuide.BACK.every((key)=>back.includes(esc(say(en,key,new EngineUpdateGuide({stepWords:EngineUpdateView.STEP_WORDS}).words())))),
  'the ways back, each in the card\'s words');
assert.deepEqual([...html.matchAll(/data-t="engine-update-guide-llama-step" data-t-id="(\w+)"/g)].map((m)=>m[1]),EngineUpdateGuide.LLAMA.steps,
  'the panel\'s steps, in their order');

// ── Every language: every hole filled, the window's and the panel's controls in that language's words.
for(const code of LANGS){
  table=tables[code];
  const drawn=view.html();
  assert.ok(!/\{\w+\}/.test(drawn),`${code}: every hole of the guide filled`);
  const update=esc(tables[code].enginesVerUpdate);
  assert.ok(drawn.includes(`«${update}»`)||drawn.includes(`「${update}」`),`${code}: «Update…» named as the card names it in ${code}`);
  const own=[tables[code].engineUpdateGuideBackTitle,tables[code].engineUpdateGuideLlamaTitle,tables[code].engineUpdateGuideLlamaShot];
  assert.ok(own.every((one)=>drawn.includes(esc(one))),`${code}: the guide's own words`);
}
table=en;

// ── The page: the tab's «How it works», the window's, Escape.
{
  const listeners={};let focused=null;let drawn=0;
  const box={scrollTop:120,html:'',set innerHTML(v){this.html=v;},get innerHTML(){return this.html;},
    querySelector:(s)=>s==='[data-engine-update-act="guide"]'?{focus(){focused='how-it-works';}}:null};
  const overlay={hidden:true,querySelector:(s)=>s==='[data-engine-update-box]'?box:null};
  const doc={getElementById:(id)=>id==='engineUpdateOverlay'?overlay:null,querySelector:()=>null,querySelectorAll:()=>[],activeElement:null,
    defaultView:{location:{search:''}},addEventListener:(type,fn)=>{(listeners[type]||=[]).push(fn);}};
  const page=new EnginesPage(doc,async()=>({}));
  page.role='viewer';page.bind();page.paintCard=()=>{drawn++;};
  const fire=(type,event)=>listeners[type].forEach((fn)=>fn(event));
  const press=(attr,value)=>({dataset:{},matches:()=>false,closest:(s)=>s===`[${attr}]`?{dataset:value||{}}:null});
  const inBox=()=>({dataset:{},matches:()=>false,closest:(s)=>s==='[data-engine-update-box]'?{dataset:{}}:null});
  fire('click',{target:press('data-engines-update-guide')});
  assert.equal(page.updateGuide.open(),false,'negative: a viewer\'s press shows nothing');
  page.role='admin';
  fire('click',{target:press('data-engines-update-guide')});
  assert.deepEqual([page.updateGuide.open(),drawn],[true,1],'the tab\'s «How it works»: the block in the tab, the card drawn again');
  fire('click',{target:press('data-engines-update-guide')});
  assert.deepEqual([page.updateGuide.open(),drawn],[false,2],'pressed again: the block goes, the tab is whole again');
  Object.assign(page.update,{open:true,row:BASALT,hostId:'sierra'});
  const inWindow=(value)=>({dataset:{},matches:()=>false,closest:(s)=>{
    if(s==='[data-engine-update-box]')return {dataset:{}};
    if(s==='[data-engine-update-act]'||s==='[data-engine-update-act="guide"]')return {dataset:{engineUpdateAct:'guide'}};
    return null;
  }});
  box.scrollTop=300;focused=null;
  fire('click',{target:inWindow()});
  assert.deepEqual([page.update.guideOpen,box.scrollTop,focused],[true,0,'how-it-works'],
    'the window\'s «How it works»: the guide over the step, the window read from its top, the keyboard left on the button');
  assert.ok(box.html.includes('data-t="engine-update-guide"'),'drawn in the window\'s box');
  fire('click',{target:inWindow()});
  assert.deepEqual([page.update.guideOpen,box.scrollTop,focused],[false,0,'how-it-works'],
    '«Back to the steps» in its foot: the step again, from its top');
  assert.ok(box.html.includes('data-t="engine-update-body" data-t-id="pick"'));
  page.update.step='license';page.update.showGuide();
  fire('keydown',{key:'Escape'});
  assert.deepEqual([page.update.open,page.update.guideOpen,page.update.step],[true,false,'license'],
    'Escape shuts the guide, and the step the person left stands');
  page.update.busy='install';page.update.showGuide();
  fire('keydown',{key:'Escape'});
  assert.deepEqual([page.update.open,page.update.guideOpen],[true,false],
    'with an install on its way, Escape still shuts the guide: it writes nothing');
  fire('keydown',{key:'Escape'});
  assert.equal(page.update.open,true,'negative: and not the window, while the install is on its way');
  page.update.busy='';
  fire('keydown',{key:'Enter'});assert.equal(page.update.open,true,'negative: another key does nothing');
  fire('keydown',{key:'Escape'});assert.equal(page.update.open,false,'nothing on its way: the next Escape closes the window');
}
''' + emit("""{ example: EngineUpdateGuide.EXAMPLE, keeps: EngineUpdateGuide.KEEPS, steps: EngineUpdateGuide.STEPS,
  back: EngineUpdateGuide.BACK, llama: EngineUpdateGuide.LLAMA }""")


class WebP:
    """The canvas of a WebP, read from its header: (width, height), or None for a file that is no WebP. A lossy picture says its size in
    its key frame (VP8), a lossless one in its header's 14-bit fields (VP8L), an extended one in its canvas (VP8X)."""

    @staticmethod
    def size(data):
        if len(data) < 30 or data[:4] != b"RIFF" or data[8:12] != b"WEBP":
            return None
        kind = data[12:16]
        if kind == b"VP8 " and data[23:26] == b"\x9d\x01\x2a":
            return int.from_bytes(data[26:28], "little") & 0x3FFF, int.from_bytes(data[28:30], "little") & 0x3FFF
        if kind == b"VP8L" and data[20] == 0x2F:
            bits = int.from_bytes(data[21:25], "little")
            return (bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1
        if kind == b"VP8X":
            return int.from_bytes(data[24:27], "little") + 1, int.from_bytes(data[27:30], "little") + 1
        return None


class GuideFacts:
    """The guide's facts against their sources, as the probe hands its tables over."""

    LINE = re.compile(r'^\s*([A-Za-z0-9_]+):\s*("(?:[^"\\]|\\.)*")\s*,?\s*$', re.M)
    HOLE = re.compile(r"\{(\w+)\}")
    #: The modules that ask for the guide's words.
    ASKERS = ("engine-update-guide.js",)
    #: The heaviest a picture may be: each comes with the card and the window, on the NAS and in the public copy.
    MOST_BYTES = 200 * 1024

    def __init__(self, drawn):
        self.drawn = drawn
        self.problems = []

    def check(self, ok, what):
        print(("  ok  " if ok else " FAIL ") + what)
        if not ok:
            self.problems.append(what)

    def example(self):
        """The example the guide's sentences and its pictures show is the catalog's own package: a version that moves, a licence that
        changes or a package that stops naming a newer one turns this red, not the guide stale."""
        said = self.drawn["example"]
        where = f"engines/{said['engine']}/engine.toml"
        toml = tomllib.loads((ROOT / where).read_text(encoding="utf-8"))
        self.check(said["from"] == toml["source"]["archive"]["version"],
                   f"{said['engine']}: the version of the example is the pinned one ({where}, [source.archive].version)")
        named = [one["version"] for one in toml.get("newer", [])]
        self.check(said["to"] in named, f"{said['engine']}: the newer version of the example is one the package names ({where}, [[newer]]: {named})")
        self.check(said["license"] == toml["license"]["spdx"], f"{said['engine']}: the licence of the example is its license.spdx")
        self.check(said["from"] != said["to"], "negative: an update example that updates — the two versions of it are not one")

    def keeps(self):
        """The figure of kept builds is the scout's: the guide says a number the scout no longer keeps is a lie the operator believes."""
        script = (ROOT / "rust" / "crates" / "scout" / "scripts" / "update-llama.sh").read_text(encoding="utf-8")
        line = re.findall(r'^BUILDS_KEEP="\$\{LLAMA_BUILDS_KEEP:-(\d+)\}"$', script, re.M)
        self.check(len(line) == 1, f"update-llama.sh says once how many builds a scout keeps ({line})")
        self.check(len(line) == 1 and self.drawn["keeps"] == int(line[0]),
                   f"the guide's {self.drawn['keeps']} is the scout's {line[0] if line else '?'}")

    def pictures(self):
        """Each picture a part names is a WebP of the size the guide keeps for it, light enough; none of the guide's lies unnamed."""
        folder = ROOT / "static" / "img"
        shots = {step: plan["shot"] for step, plan in self.drawn["steps"].items() if plan["shot"]}
        shots["llama"] = self.drawn["llama"]["shot"]
        for part, shot in shots.items():
            path = folder / shot["file"]
            data = path.read_bytes() if path.is_file() else b""
            self.check(WebP.size(data) == (shot["width"], shot["height"]),
                       f"{part}: static/img/{shot['file']} is a WebP of {shot['width']}×{shot['height']}, the place the guide keeps for it")
            self.check(0 < len(data) <= self.MOST_BYTES,
                       f"{part}: static/img/{shot['file']} weighs {len(data) // 1024} KB, at most {self.MOST_BYTES // 1024}")
        lying = sorted(path.name for path in folder.glob("engine-update-*")) if folder.is_dir() else []
        self.check(lying == sorted(shot["file"] for shot in shots.values()),
                   f"every picture of the guide in static/img is a part's ({', '.join(lying) or 'none'}): one no part names is dead weight in every release")

    def table(self, lang):
        text = (ROOT / "static" / "js" / "i18n" / f"{lang}.js").read_text(encoding="utf-8")
        return {key: json.loads(raw) for key, raw in self.LINE.findall(text)}

    def words(self):
        """Every word the guide's module asks for is in the six tables, with the holes English has: a hole a language lost would show
        its name to the operator, one it added would never be filled."""
        keys = sorted({key for name in self.ASKERS
                       for key in re.findall(r'"(engineUpdateGuide\w+)"', (ROOT / "static" / "js" / name).read_text(encoding="utf-8"))})
        self.check(len(keys) >= 25, f"the guide's words are found where the module asks for them ({len(keys)})")
        tables = {lang: self.table(lang) for lang in LANGS}
        holes = {key: sorted(set(self.HOLE.findall(tables["en"].get(key, "")))) for key in keys}
        for lang, table in tables.items():
            missing = [key for key in keys if key not in table]
            self.check(not missing, f"{lang}: every word of the guide is in its table" + (f" — missing {', '.join(missing[:4])}" if missing else ""))
            odd = [key for key in keys if key in table and sorted(set(self.HOLE.findall(table[key]))) != holes[key]]
            self.check(not odd, f"{lang}: each word has the holes English has" + (f" — not {', '.join(odd[:4])}" if odd else ""))

    def steps(self):
        """The window's steps are one list: the guide's parts are named for the steps the window has, and the ways back are its acts."""
        source = (ROOT / "static" / "js" / "engine-update.js").read_text(encoding="utf-8")
        steps = re.findall(r'static STEPS = \[("[\w", ]+)\]', source)
        self.check(len(steps) == 1, f"engine-update.js says once which steps the window has ({steps})")
        self.check(sorted(json.loads(f"[{steps[0]}]")) == sorted(self.drawn["steps"]),
                   "the guide has a part for each of them, and for no step the window has not")
        self.check(all(plan["does"] and plan["checks"] for plan in self.drawn["steps"].values()),
                   "each step says what the person does there and what to check")
        self.check(len(self.drawn["llama"]["steps"]) >= 3 and self.drawn["back"],
                   f"the panel's steps ({len(self.drawn['llama']['steps'])}) and the ways back ({len(self.drawn['back'])}) are there to read")

    def stylesheet(self):
        """The rules the guide stands on: a picture as wide as the block and in its proportions, sentences the dialog does not mute."""
        rules = CssRules.rules((ROOT / "static" / "css" / "engines.css").read_text(encoding="utf-8"))
        form = CssRules.rules((ROOT / "static" / "css" / "form.css").read_text(encoding="utf-8"))
        shot = {k: v for selector, said in rules if selector == ".engine-add-guide-shot" for k, v in said.items()}
        self.check(shot.get("width") == "100%" and shot.get("height") == "auto", "a picture fits the block's width and keeps its proportions")
        block = ".engines-card-panel > .engine-add-guide"
        self.check(any(selector == block for selector, _ in rules), "the block in the card's tab has its frame of its own")
        text = ".engine-add-guide .engine-add-guide-text"
        muted = {k: v for selector, said in form if selector == ".modal p" for k, v in said.items()}
        self.check(muted.get("color") == "var(--muted)", "form.css still mutes a dialog's paragraph: the rule the guide's sentences stand against")
        self.check(any(selector == text for selector, _ in rules) and CssRules.specificity(text) > CssRules.specificity(".modal p"),
                   "the guide's sentences outweigh it, whatever the order of the sheets")


class EngineUpdateGuidePins:
    def run(self):
        node = find_node()
        if not node:
            print("engine update guide: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
            return 0
        probe = ROOT / "scripts/.probe_engine_update_guide.tmp.mjs"
        probe.write_text(PROBE, encoding="utf-8")
        try:
            result = subprocess.run(probe_args(node, ROOT / "scripts/_js_harness.mjs", probe), cwd=ROOT,
                                    env={**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs"},
                                    capture_output=True, text=True, timeout=60)
        finally:
            probe.unlink(missing_ok=True)
        if result.returncode != 0:
            print(result.stderr or result.stdout)
            return result.returncode
        print("  ok  the guide by value on the real modules: where it opens, what it says, the steps it leaves standing, six languages")
        facts = GuideFacts(json.loads(result.stdout))
        facts.example()
        facts.keeps()
        facts.pictures()
        facts.words()
        facts.steps()
        facts.stylesheet()
        if facts.problems:
            print(f"\n{len(facts.problems)} check(s) failed")
            return 1
        print("\nengine update guide: the steps, the ways back, the panel and its pictures, held to the catalog, the scout, the six tables OK")
        return 0


if __name__ == "__main__":
    sys.exit(EngineUpdateGuidePins().run())
